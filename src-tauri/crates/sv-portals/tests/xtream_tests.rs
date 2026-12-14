use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::extract::RawQuery;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use sv_core::{
    DvrSource, DvrStreamFormat, DvrStreamResolver, HostConnectivityGuard, Playlist, PlaylistType,
    UrlSafetyPolicy, VodSourceResolver, XtreamCatalogItemType, XtreamContentType,
};
use sv_db::{categories::save_xtream_categories, content::save_xtream_content, playlists::upsert_playlist, DbHandle, XtreamCategoryInput, XtreamContentInput};
use sv_portals::{
    build_vod_source_match_key, build_vod_source_match_key_candidates,
    build_vod_source_match_key_write_keys, derive_xtream_server_utc_offset_minutes,
    format_xtream_catchup_start, normalize_title_keys, parse_xtream_server_local_datetime,
    release_tag_year, resolve_xtream_server_timezone, resolve_xtream_vod_playback_source,
    PortalCancelToken, PortalHttpClient, PortalStreamResolverImpl, VodMultisourceService,
    XtreamClient, XtreamConnection, XtreamServerClockInfo,
};
use tokio::net::TcpListener;

static TEST_DB_COUNTER: AtomicUsize = AtomicUsize::new(1);

struct TempDb {
    path: PathBuf,
    db: DbHandle,
}

impl TempDb {
    fn open() -> Self {
        let id = TEST_DB_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "sv_portals_xtream_test_{}_{}.db",
            std::process::id(),
            id
        ));
        let _ = std::fs::remove_file(&path);
        let db = DbHandle::open(&path).expect("open temp db");
        Self { path, db }
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn parse_raw_query(raw: Option<String>) -> BTreeMap<String, String> {
    raw.map(|s| {
        url::form_urlencoded::parse(s.as_bytes())
            .into_owned()
            .collect()
    })
    .unwrap_or_default()
}

async fn spawn_mock_xtream() -> String {
    async fn player_api(RawQuery(raw): RawQuery) -> Json<Value> {
        let q = parse_raw_query(raw);
        let action = q.get("action").map(String::as_str).unwrap_or("");
        match action {
            "get_account_info" | "" => Json(json!({
                "user_info": {
                    "username": "demo_user",
                    "status": "Active",
                    "auth": 1,
                    "exp_date": "1893456000",
                    "allowed_output_formats": ["m3u8", "ts"]
                },
                "server_info": {
                    "timezone": "UTC+3",
                    "time_now": "2026-03-15 15:00:08",
                    "timestamp_now": 1773576000i64
                }
            })),
            "get_live_categories" => Json(json!([
                { "category_id": "10", "category_name": "News" }
            ])),
            "get_vod_categories" => Json(json!([
                { "category_id": "20", "category_name": "Sci-Fi" }
            ])),
            "get_series_categories" => Json(json!([
                { "category_id": "30", "category_name": "Drama" }
            ])),
            "get_live_streams" => Json(json!([
                { "stream_id": 101, "name": "News HD", "category_id": "10" }
            ])),
            "get_vod_streams" => Json(json!([
                { "stream_id": 202, "name": "Dune (2021)", "category_id": "20", "container_extension": "mp4" }
            ])),
            "get_series" => Json(json!([
                { "series_id": 303, "name": "Signal Show", "category_id": "30" }
            ])),
            "get_vod_info" => Json(json!({
                "info": { "name": "Dune", "releasedate": "2021-10-22" },
                "movie_data": {
                    "stream_id": "202",
                    "container_extension": "mkv",
                    "direct_source": ""
                }
            })),
            "get_series_info" => Json(json!({
                "info": { "name": "Signal Show" },
                "episodes": { "1": [{ "id": "9001", "episode_num": 1, "title": "Pilot" }] }
            })),
            "get_short_epg" => Json(json!({
                "epg_listings": [
                    {
                        "id": "1",
                        "title": "TW9ybmluZyBOZXdz",
                        "description": "TGl2ZSB1cGRhdGU=",
                        "start": "2026-03-15 15:00:00",
                        "end": "2026-03-15 16:00:00"
                    }
                ]
            })),
            "get_simple_data_table" | "get_simple_date_table" => Json(json!({
                "epg_listings": [
                    {
                        "id": "2",
                        "title": "RXZlbmluZyBTaG93",
                        "description": "U3VtbWFyeQ==",
                        "start": "2026-03-15 20:00:00",
                        "stop": "2026-03-15 21:30:00",
                        "channel_id": "ch-101",
                        "has_archive": 1
                    }
                ]
            })),
            _ => Json(json!({})),
        }
    }

    async fn xmltv_epg() -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<tv>
  <channel id="ch-101"><display-name>News HD</display-name></channel>
  <programme start="20260315120000 +0000" stop="20260315130000 +0000" channel="ch-101">
    <title>Noon Briefing</title>
  </programme>
</tv>"#
            .to_string()
    }

    let app = Router::new()
        .route("/player_api.php", get(player_api))
        .route("/xmltv.php", get(xmltv_epg));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}")
}

#[test]
fn xtream_timezone_snapping_and_catchup_formatting() {
    let iana = resolve_xtream_server_timezone(&XtreamServerClockInfo {
        timezone: Some("Europe/Berlin".to_string()),
        time_now: Some("2026-03-15 13:00:00".to_string()),
        timestamp_now: Some(1773576000),
    });
    assert_eq!(iana.as_deref(), Some("Europe/Berlin"));

    // Unusable IANA name "UTC+3" falls back to snapped 15-minute offset (+180 min -> UTC+03:00).
    let snapped = resolve_xtream_server_timezone(&XtreamServerClockInfo {
        timezone: Some("UTC+3".to_string()),
        time_now: Some("2026-03-15 15:00:08".to_string()),
        timestamp_now: Some(1773576000),
    });
    assert_eq!(snapped.as_deref(), Some("UTC+03:00"));

    // Half-hour offset snapping (-03:30)
    let half_hour = derive_xtream_server_utc_offset_minutes(
        Some("2026-03-15 08:30:02"),
        Some(1773576000),
    );
    assert_eq!(half_hour, Some(-210));

    // Catch-up formatting and local datetime parsing in server timezone
    let formatted = format_xtream_catchup_start(1773576000, Some("UTC+03:00"));
    assert_eq!(formatted, "2026-03-15:15-00");

    let parsed = parse_xtream_server_local_datetime("2026-03-15 15:00:00", Some("UTC+03:00"));
    assert_eq!(parsed, Some(1773576000));
    assert_eq!(
        parse_xtream_server_local_datetime("2026-03-15 15:00:00", None),
        None
    );
}

#[test]
fn vod_multisource_title_normalization_and_match_keys() {
    let keys = normalize_title_keys(Some("|DE| 4K - The Matrix (1999) HEVC _eng"));
    assert_eq!(keys.exact, "the matrix");
    assert_eq!(keys.base, "the matrix");

    let odyssey = normalize_title_keys(Some("2001: A Space Odyssey (1968)"));
    assert_eq!(odyssey.base, "2001 a space odyssey");
    assert_eq!(release_tag_year(Some("2001: A Space Odyssey (1968)")), Some(1968));

    let tmdb_key = build_vod_source_match_key(Some(438631), Some("Dune"), Some(2021));
    assert_eq!(tmdb_key.as_deref(), Some("tmdb:438631"));

    let title_key = build_vod_source_match_key(None, Some("EN - Dune (2021) 4K"), Some(2021));
    assert_eq!(title_key.as_deref(), Some("title:dune:2021"));

    let candidates = build_vod_source_match_key_candidates(Some(438631), Some("Dune"), Some(2021));
    assert_eq!(candidates, vec!["tmdb:438631", "title:dune:2021", "title:dune:"]);

    let write_keys = build_vod_source_match_key_write_keys(Some(438631), Some("Dune"), None);
    assert_eq!(write_keys, vec!["tmdb:438631"]);
}

#[test]
fn vod_field_recovery_from_movie_data_or_top_level() {
    let from_movie_data = resolve_xtream_vod_playback_source(&json!({
        "movie_data": { "stream_id": "77", "container_extension": "mp4" }
    }))
    .expect("recover from movie_data");
    assert_eq!(from_movie_data.stream_id, 77);
    assert_eq!(from_movie_data.container_extension, "mp4");

    let from_direct = resolve_xtream_vod_playback_source(&json!({
        "stream_id": 88,
        "container_extension": "",
        "direct_source": "https://cdn.example.invalid/vod/88"
    }))
    .expect("recover direct source");
    assert_eq!(
        from_direct.direct_source.as_deref(),
        Some("https://cdn.example.invalid/vod/88")
    );
}

#[tokio::test]
async fn xtream_client_mock_integration_and_cancellation() {
    let base_url = spawn_mock_xtream().await;
    let guard = Arc::new(HostConnectivityGuard::new());
    let http = PortalHttpClient::new(guard, UrlSafetyPolicy::allow_private()).expect("http");

    let mut client = XtreamClient::new(
        XtreamConnection {
            server_url: format!("{base_url}/player_api.php"),
            username: "demo_user".to_string(),
            password: "demo_pass".to_string(),
            ..Default::default()
        },
        http.clone(),
    );

    let acc = client.get_account_info(None).await.expect("account info");
    assert!(acc.user_info.is_some());
    assert_eq!(client.server_timezone(), Some("UTC+03:00"));
    assert_eq!(client.allowed_output_formats(), &["m3u8", "ts"]);

    assert_eq!(client.get_live_categories(None).await.expect("live cats").len(), 1);
    assert_eq!(client.get_vod_categories(None).await.expect("vod cats").len(), 1);
    assert_eq!(client.get_series_categories(None).await.expect("series cats").len(), 1);
    assert_eq!(client.get_live_streams(Some("10"), None).await.expect("live").len(), 1);
    assert_eq!(client.get_vod_streams(None, None).await.expect("vod").len(), 1);
    assert_eq!(client.get_series(None, None).await.expect("series").len(), 1);
    assert!(client.get_series_info(303, None).await.expect("series info").get("episodes").is_some());

    let short_epg = client.get_short_epg(101, Some(5), None).await.expect("short epg");
    assert_eq!(short_epg[0].title, "Morning News");
    assert_eq!(short_epg[0].description, "Live update");
    assert_eq!(short_epg[0].start, "2026-03-15T12:00:00.000Z");

    let simple_epg = client.get_simple_data_table(101, true, None).await.expect("simple date table");
    assert_eq!(simple_epg[0].title, "Evening Show");
    assert!(simple_epg[0].has_archive);

    let timeshift = client.build_timeshift_url(101, 60, 1773576000).expect("timeshift url");
    assert!(timeshift.ends_with("/timeshift/demo_user/demo_pass/60/2026-03-15:15-00/101.ts"));

    let vod_url = client.resolve_vod_stream_url(202, None, None).await.expect("vod url");
    assert_eq!(vod_url, format!("{base_url}/movie/demo_user/demo_pass/202.mkv"));

    let temp = TempDb::open();
    let stats = client.fetch_full_epg(&temp.db, "xtream://demo", None).await.expect("full epg");
    assert_eq!(stats.total_channels, 1);
    assert_eq!(stats.total_programs, 1);

    let cancel = PortalCancelToken::with_operation_id("op-1");
    cancel.cancel();
    let cancelled = client.get_vod_streams(None, Some(&cancel)).await;
    assert!(matches!(cancelled, Err(sv_core::AppError::Cancelled { .. })));
}

#[tokio::test]
async fn vod_multisource_db_pins_and_portal_resolver() {
    let base_url = spawn_mock_xtream().await;
    let temp = TempDb::open();

    let playlist = Playlist {
        id: "pl-xtream-1".to_string(),
        title: "Demo Xtream".to_string(),
        playlist_type: Some(PlaylistType::Xtream),
        server_url: Some(base_url.clone()),
        username: Some("demo_user".to_string()),
        password: Some("demo_pass".to_string()),
        ..Default::default()
    };

    let content_id = temp
        .db
        .write("seed-catalog", move |conn, ctx| {
            upsert_playlist(conn, &playlist)?;
            save_xtream_categories(
                conn,
                "pl-xtream-1",
                XtreamContentType::Movies,
                &[XtreamCategoryInput {
                    category_id: 20,
                    category_name: "Sci-Fi".to_string(),
                }],
                &[],
                &[],
            )?;
            save_xtream_content(
                conn,
                ctx,
                "pl-xtream-1",
                XtreamCatalogItemType::Movie,
                &[XtreamContentInput {
                    category_xtream_id: 20,
                    xtream_id: 202,
                    title: "Dune (2021)".to_string(),
                    rating: None,
                    added: None,
                    catalog_added: None,
                    poster_url: None,
                    backdrop_url: None,
                    tmdb_id: Some(438631),
                    release_year: Some(2021),
                    original_title: None,
                    epg_channel_id: None,
                    tv_archive: None,
                    tv_archive_duration: None,
                    direct_source: None,
                    content_type: XtreamCatalogItemType::Movie,
                }],
            )?;
            let cid: i64 = conn.query_row("SELECT id FROM content WHERE xtream_id = 202", [], |r| r.get(0)).unwrap();
            Ok(cid)
        })
        .await
        .expect("seed");

    let multisource = VodMultisourceService::new(temp.db.clone());
    let alts = multisource.find_alternatives("Dune (2021)", Some(438631), None).await.expect("alts");
    assert_eq!(alts.len(), 1);
    assert_eq!(alts[0].content_id, content_id);

    multisource
        .pin_source(Some(438631), Some("Dune"), Some(2021), "pl-xtream-1".to_string(), content_id, "xtream".to_string())
        .await
        .expect("pin");
    let pin = multisource
        .get_pinned_source(Some(438631), Some("Dune"), Some(2021))
        .await
        .expect("get pin")
        .expect("pin exists");
    assert_eq!(pin.match_key, "tmdb:438631");

    let guard = Arc::new(HostConnectivityGuard::new());
    let http = PortalHttpClient::new(guard, UrlSafetyPolicy::allow_private()).expect("http");
    let resolver = PortalStreamResolverImpl::new(temp.db.clone(), http);

    let dvr_res = resolver
        .resolve_dvr_stream(&DvrSource::Xtream {
            playlist_id: "pl-xtream-1".to_string(),
            xtream_id: 101,
            stream_format: DvrStreamFormat::Ts,
        })
        .await
        .expect("dvr resolve");
    assert_eq!(dvr_res.stream_url, format!("{base_url}/live/demo_user/demo_pass/101.ts"));

    let vod_res = resolver.resolve_vod_stream("pl-xtream-1", content_id).await.expect("vod resolve");
    assert_eq!(vod_res.stream_url, format!("{base_url}/movie/demo_user/demo_pass/202.mkv"));

    // SSRF strict policy blocks local/private and non-HTTP URLs
    let strict_http = PortalHttpClient::new(Arc::new(HostConnectivityGuard::new()), UrlSafetyPolicy::strict()).expect("strict");
    let mut strict_client = XtreamClient::new(
        XtreamConnection {
            server_url: base_url.clone(),
            username: "secret_u".to_string(),
            password: "secret_p".to_string(),
            ..Default::default()
        },
        strict_http,
    );
    assert!(matches!(strict_client.get_account_info(None).await, Err(sv_core::AppError::UnsafeUrl { .. })));

    // HostConnectivityGuard trips after 2 pre-connect failures and redacts credentials in error
    let unused_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead_port = unused_listener.local_addr().unwrap().port();
    drop(unused_listener);
    let trip_guard = Arc::new(HostConnectivityGuard::new());
    let trip_http = PortalHttpClient::new(trip_guard, UrlSafetyPolicy::allow_private()).unwrap();
    let trip_client = XtreamClient::new(
        XtreamConnection {
            server_url: format!("http://127.0.0.1:{dead_port}"),
            username: "secret_u".to_string(),
            password: "secret_p".to_string(),
            ..Default::default()
        },
        trip_http,
    );
    let err1 = trip_client.get_live_categories(None).await.unwrap_err().to_string();
    assert!(!err1.contains("secret_u") && !err1.contains("secret_p"));
    let _ = trip_client.get_live_categories(None).await;
    let err3 = trip_client.get_live_categories(None).await.unwrap_err();
    assert!(matches!(err3, sv_core::AppError::HostUnavailable { .. }));
}
