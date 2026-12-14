use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::extract::RawQuery;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use sv_core::{AppError, HostConnectivityGuard, UrlSafetyPolicy};
use sv_portals::{
    classify_stalker_auth_failure_body, derive_device_ids_from_mac,
    derive_serial_number_from_mac, has_infomir_mac_oui, is_stalker_auth_failure_body_or_json,
    load_stalker_series_catalog, normalize_mac, resolve_stalker_episode_command,
    stalker_session_fingerprint, PortalHttpClient, StalkerClient, StalkerConfig, StalkerIdentity,
    StalkerSeriesMode,
};
use tokio::net::TcpListener;

async fn spawn_mock_stalker() -> (String, Arc<AtomicUsize>) {
    let auth_failures = Arc::new(AtomicUsize::new(0));
    let auth_failures_clone = Arc::clone(&auth_failures);

    async fn landing_html() -> Response {
        (
            StatusCode::OK,
            "<!doctype html><html><head><title>Portal</title></head><body></body></html>",
        )
            .into_response()
    }

    async fn root_redirect() -> Response {
        Redirect::temporary("/stalker_portal/c/").into_response()
    }

    let handler = move |headers: HeaderMap, RawQuery(raw): RawQuery| {
        let auth_failures = Arc::clone(&auth_failures_clone);
        async move {
            let q: BTreeMap<String, String> = raw
                .map(|s| url::form_urlencoded::parse(s.as_bytes()).into_owned().collect())
                .unwrap_or_default();
            let typ = q.get("type").map(String::as_str).unwrap_or("");
            let action = q.get("action").map(String::as_str).unwrap_or("");
            let auth = headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");

            match (typ, action) {
                ("stb", "handshake") => Json(json!({
                    "js": {
                        "token": "tok_demo_123",
                        "random": "abcd1234",
                        "not_valid": 0
                    }
                }))
                .into_response(),
                ("stb", "get_profile") => {
                    let step2 = q.get("auth_second_step").map(String::as_str) == Some("1");
                    if !step2 {
                        Json(json!({ "js": { "status": 2, "msg": "Login required" } })).into_response()
                    } else {
                        Json(json!({
                            "js": {
                                "status": 0,
                                "watchdog_timeout": 120,
                                "timeslot": 15,
                                "account_info": { "login": "demo_stb", "status": 1 }
                            }
                        }))
                        .into_response()
                    }
                }
                ("stb", "do_auth") => {
                    let ok = q.get("login").map(String::as_str) == Some("stb_user")
                        && q.get("password").map(String::as_str) == Some("stb_pass");
                    Json(json!({ "js": ok })).into_response()
                }
                ("watchdog", "get_events") => Json(json!({ "js": { "msgs": 0 } })).into_response(),
                ("itv", "get_genres") => {
                    if auth != "Bearer tok_demo_123" {
                        (StatusCode::OK, "Authorization failed. 7").into_response()
                    } else {
                        Json(json!({ "js": [{ "id": "1", "title": "Sports" }] })).into_response()
                    }
                }
                ("itv", "get_short_epg") => Json(json!({
                    "js": [{ "id": "ep1", "name": "Match Live", "time": "2026-03-15 12:00:00", "time_to": "2026-03-15 14:00:00" }]
                }))
                .into_response(),
                ("itv", "get_epg_info") => Json(json!({
                    "js": { "100": [{ "id": "ep1", "name": "Match Live" }] }
                }))
                .into_response(),
                ("itv", "create_link") => {
                    if auth_failures.fetch_add(1, Ordering::SeqCst) == 0 {
                        (StatusCode::OK, "Authorization failed.").into_response()
                    } else {
                        Json(json!({ "js": { "cmd": "ffmpeg http://media.example.invalid/live/100.ts" } })).into_response()
                    }
                }
                ("vod", "create_link") => Json(json!({
                    "js": { "cmd": "/media/stream_99.mpg" }
                }))
                .into_response(),
                _ => Json(json!({ "js": [] })).into_response(),
            }
        }
    };

    let app = Router::new()
        .route("/portal.php", get(root_redirect))
        .route("/stalker_portal/c/", get(landing_html))
        .route("/stalker_portal/server/load.php", get(handler));

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), auth_failures)
}

#[test]
fn stalker_mac_normalization_oui_and_fingerprint() {
    assert_eq!(normalize_mac("00-1a-79-aa-bb-cc").as_deref(), Some("00:1A:79:AA:BB:CC"));
    assert_eq!(normalize_mac("001a.79aa.bbcc").as_deref(), Some("00:1A:79:AA:BB:CC"));
    assert_eq!(normalize_mac("not-a-mac"), None);

    assert!(has_infomir_mac_oui("00:1a:79:11:22:33"));
    assert!(!has_infomir_mac_oui("AA:BB:CC:11:22:33"));

    let (d1, d2) = derive_device_ids_from_mac("00:1A:79:11:22:33").expect("derive ids");
    assert_eq!(d1.len(), 64);
    assert_eq!(d2.len(), 64);
    assert_ne!(d1, d2);
    assert_eq!(derive_serial_number_from_mac("00:1A:79:11:22:33").expect("serial").len(), 13);

    let id_a = StalkerIdentity {
        serial_number: Some("SN111".to_string()),
        ..Default::default()
    };
    let id_b = StalkerIdentity {
        serial_number: Some("SN222".to_string()),
        ..Default::default()
    };
    let fp1 = stalker_session_fingerprint(
        Some("http://portal.example.invalid/stalker_portal/server/load.php"),
        Some("00:1A:79:11:22:33"),
        &id_a,
        Some("u1"),
        Some("p1"),
    );
    let fp2 = stalker_session_fingerprint(
        Some("http://portal.example.invalid/stalker_portal/server/load.php"),
        Some("00:1A:79:11:22:33"),
        &id_b,
        Some("u1"),
        Some("p1"),
    );
    assert_ne!(fp1, fp2);
}

#[test]
fn stalker_http200_auth_failure_classification() {
    assert!(classify_stalker_auth_failure_body("Authorization failed.").is_some());
    assert!(classify_stalker_auth_failure_body("Authorization failed. 42").is_some());
    assert!(classify_stalker_auth_failure_body("Access denied.").is_some());
    assert!(classify_stalker_auth_failure_body("Unauthorized request.").is_some());
    assert!(classify_stalker_auth_failure_body("<html><body>Access denied</body></html>").is_none());

    assert!(is_stalker_auth_failure_body_or_json(r#"{"js":{"error":"Invalid token"}}"#));
    assert!(is_stalker_auth_failure_body_or_json(r#"{"js":{"msg":"Auth failed"}}"#));
}

#[tokio::test]
async fn stalker_discovery_auth_fingerprint_reset_and_watchdog() {
    let (base_url, _failures) = spawn_mock_stalker().await;
    let guard = Arc::new(HostConnectivityGuard::new());
    let http = PortalHttpClient::new(guard, UrlSafetyPolicy::allow_private()).expect("http");

    let config = StalkerConfig {
        portal_url: base_url.clone(),
        mac_address: "00:1A:79:11:22:33".to_string(),
        username: Some("stb_user".to_string()),
        password: Some("stb_pass".to_string()),
        identity: StalkerIdentity::default(),
        is_full_portal: None,
        token: Some("stale_foreign_token".to_string()),
        session_identity: Some("mismatched_fingerprint".to_string()),
        watchdog_timeout: None,
        timeslot: None,
        user_agent: None,
        origin: None,
        referrer: None,
    };

    let client = StalkerClient::new(config, http.clone());
    // Discovery follows /portal.php -> /stalker_portal/c/ -> /stalker_portal/server/load.php
    let disc = client.discover(None).await.expect("discover");
    assert_eq!(disc.portal_url, format!("{base_url}/stalker_portal/server/load.php"));
    assert!(disc.is_full_portal);

    let snap = client.snapshot_config().await;
    assert_eq!(snap.token.as_deref(), Some("tok_demo_123"));
    assert_eq!(snap.watchdog_timeout, Some(120));

    // Re-authenticating with matching fingerprint reuses token
    let reused = client.authenticate(None).await.expect("reauth");
    assert!(reused.reused_stored_token);

    // Changing fingerprint refuses token reuse and re-authenticates
    let mut changed_cfg = snap.clone();
    changed_cfg.identity.serial_number = Some("NEW_SERIAL".to_string());
    let client2 = StalkerClient::new(changed_cfg, http);
    let fresh = client2.authenticate(None).await.expect("fresh auth");
    assert!(!fresh.reused_stored_token);

    // Watchdog ping & EPG & create_link auto-repair on mid-session "Authorization failed."
    client.watchdog_ping(true, None).await.expect("watchdog");
    assert_eq!(client.get_short_epg("100", 12, None).await.expect("short epg").len(), 1);
    assert!(client.get_epg_info(168, None).await.expect("bulk epg").get("100").is_some());

    let live = client.create_link("itv", "ffrt http://ch/100", None, None).await.expect("create_link");
    assert_eq!(live.stream_url, "http://media.example.invalid/live/100.ts");
}

#[tokio::test]
async fn stalker_all_three_series_modes_season_zero_and_protocol_custom() {
    // Mode 1: Regular Series
    let mode1 = load_stalker_series_catalog(
        "ser-1",
        "Regular Show",
        &json!({ "origin": "series" }),
        None,
        |_params| async {
            Ok(json!({
                "js": {
                    "total_items": 2,
                    "data": [
                        { "id": "s2", "name": "Season 2", "cmd": "/media/s2.mpg", "series": [1, 2] },
                        { "id": "s1", "name": "Season 1", "cmd": "/media/s1.mpg", "series": [1] }
                    ]
                }
            }))
        },
    )
    .await
    .expect("mode 1");
    assert_eq!(mode1.mode, StalkerSeriesMode::RegularSeries);
    assert_eq!(mode1.seasons[0].name, "Season 1");
    assert_eq!(mode1.seasons[1].episodes.len(), 2);

    // Mode 2: VOD with embedded series[] + (1-9 season) -> season_unknown
    let mode2 = load_stalker_series_catalog(
        "vod-2",
        "Classic Anthology (1-9 season)",
        &json!({ "origin": "vod", "cmd": "/media/anthology.mpg", "series": [1, 2, 3] }),
        None,
        |_params| async { Err(AppError::portal("should not query")) },
    )
    .await
    .expect("mode 2");
    assert_eq!(mode2.mode, StalkerSeriesMode::VodEmbeddedSeries);
    assert_eq!(mode2.seasons[0].episodes.len(), 3);
    assert!(mode2.seasons[0].episodes[0].season_unknown);

    // Mode 3: Lazy VOD is_series=1 including season 0 ("Extras") and protocol: custom
    let mode3 = load_stalker_series_catalog(
        "555",
        "Sci-Fi Series",
        &json!({ "origin": "vod", "is_series": 1 }),
        None,
        |params| async move {
            if !params.contains_key("season_id") {
                Ok(json!({
                    "js": {
                        "total_items": 2,
                        "data": [
                            { "id": "sec1", "video_id": "555", "name": "Season 1", "season_number": "1", "is_season": true },
                            { "id": "sec0", "video_id": "555", "name": "Extras", "season_number": "0", "is_season": true }
                        ]
                    }
                }))
            } else if params.get("season_id").map(String::as_str) == Some("sec0") {
                Ok(json!({
                    "js": {
                        "total_items": 1,
                        "data": [
                            { "id": "ep0", "name": "Behind the Scenes", "series_number": 1, "is_episode": true }
                        ]
                    }
                }))
            } else {
                Ok(json!({
                    "js": {
                        "total_items": 1,
                        "data": [
                            { "id": "ep1", "name": "Pilot", "series_number": 1, "is_episode": true }
                        ]
                    }
                }))
            }
        },
    )
    .await
    .expect("mode 3");
    assert_eq!(mode3.mode, StalkerSeriesMode::VodLazySeries);
    assert_eq!(mode3.seasons[0].season_number, 0);
    assert_eq!(mode3.seasons[0].name, "Extras");

    let ep = &mode3.seasons[1].episodes[0];
    let cmd = resolve_stalker_episode_command(ep, |_params| async {
        Ok(json!({
            "js": {
                "data": [{
                    "id": 9876,
                    "is_file": true,
                    "file_type": "video",
                    "video_id": "555",
                    "series_id": "ep1",
                    "protocol": "custom",
                    "cmd": "https://cdn.example.invalid/raw.mp4"
                }]
            }
        }))
    })
    .await
    .expect("resolve custom protocol");
    assert_eq!(cmd, "/media/file_9876.mpg");
}
