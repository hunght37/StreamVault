use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;
use sv_core::{
    DownloadContentType, DownloadItem, DownloadStatus, DvrRecorderKind, Playlist, PlaylistType,
    RecordingItem, RecordingSourceType, RecordingStatus, XtreamCatalogItemType, XtreamContentType,
};
use sv_db::{
    ContentPageQuery, DbHandle, GlobalSearchOptions, PlaybackPositionInput, SearchSource,
    XtreamCategoryInput, XtreamContentInput,
};

fn temp_db_path(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("sv_db_repo_{name}_{nanos}_{}.db", std::process::id()))
}

struct TempDb(PathBuf);
impl TempDb {
    fn new(name: &str) -> Self {
        Self(temp_db_path(name))
    }
}
impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
        let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
    }
}

fn xtream_item(cat: i64, xid: i64, title: &str, ctype: XtreamCatalogItemType) -> XtreamContentInput {
    XtreamContentInput {
        category_xtream_id: cat,
        xtream_id: xid,
        title: title.to_string(),
        rating: Some("8.0".into()),
        added: Some("1700000100".into()),
        catalog_added: Some(1700000100),
        poster_url: None,
        backdrop_url: None,
        tmdb_id: None,
        release_year: Some(2025),
        original_title: None,
        epg_channel_id: None,
        tv_archive: None,
        tv_archive_duration: None,
        direct_source: None,
        content_type: ctype,
    }
}

#[tokio::test]
async fn global_search_handles_turkish_i_diacritics_compound_prefix_m3u_and_stalker() {
    let tmp = TempDb::new("search_variants");
    let db = DbHandle::open(&tmp.0).expect("open db");

    // 1. Xtream playlist + items
    db.upsert_playlist(Playlist {
        id: "xt1".into(),
        title: "Xtream Synth".into(),
        playlist_type: Some(PlaylistType::Xtream),
        ..Playlist::default()
    })
    .await
    .unwrap();
    db.save_xtream_categories(
        "xt1".into(),
        XtreamContentType::Live,
        vec![XtreamCategoryInput {
            category_id: 1,
            category_name: "General".into(),
        }],
        vec![],
        vec![],
    )
    .await
    .unwrap();
    db.save_xtream_categories(
        "xt1".into(),
        XtreamContentType::Movies,
        vec![XtreamCategoryInput {
            category_id: 2,
            category_name: "Cinema".into(),
        }],
        vec![],
        vec![],
    )
    .await
    .unwrap();

    db.save_xtream_content(
        "seed-xt-live",
        "xt1".into(),
        XtreamCatalogItemType::Live,
        vec![
            xtream_item(1, 10, "İnşaat Belgesel", XtreamCatalogItemType::Live),
            xtream_item(1, 11, "inşaat kanal", XtreamCatalogItemType::Live),
            xtream_item(1, 12, "US: A&E", XtreamCatalogItemType::Live),
            xtream_item(1, 13, "TV News", XtreamCatalogItemType::Live),
            xtream_item(1, 14, "Showtv", XtreamCatalogItemType::Live),
        ],
    )
    .await
    .unwrap();
    db.save_xtream_content(
        "seed-xt-movies",
        "xt1".into(),
        XtreamCatalogItemType::Movie,
        vec![
            xtream_item(2, 20, "Amélie", XtreamCatalogItemType::Movie),
            xtream_item(2, 21, "X-Men: First Class", XtreamCatalogItemType::Movie),
        ],
    )
    .await
    .unwrap();

    // 2. M3U playlist (first searched via fallback when unindexed, then indexed into m3u_search_fts)
    db.upsert_playlist(Playlist {
        id: "m3u1".into(),
        title: "M3U Synth".into(),
        playlist_type: Some(PlaylistType::M3uText),
        items: Some(vec![
            json!({
                "id": "m1",
                "name": "İnşaat M3U",
                "url": "https://example.invalid/m1.m3u8",
                "group": { "title": "Docs" },
                "tvg": { "name": "İnşaat M3U" }
            }),
            json!({
                "id": "m2",
                "name": "Amélie Live",
                "url": "https://example.invalid/m2.m3u8",
                "group": { "title": "Cinema" },
                "tvg": { "name": "Amélie Live" }
            }),
            json!({
                "id": "m3",
                "name": "UK: A&E",
                "url": "https://example.invalid/m3.m3u8",
                "group": { "title": "Ent" },
                "tvg": { "name": "UK: A&E" }
            }),
        ]),
        ..Playlist::default()
    })
    .await
    .unwrap();

    // 3. Stalker playlist
    db.upsert_playlist(Playlist {
        id: "stk1".into(),
        title: "Stalker Synth".into(),
        playlist_type: Some(PlaylistType::Stalker),
        items: Some(vec![json!({
            "id": "s1",
            "name": "İnşaat Stalker",
            "type": "live",
            "cmd": "ffmpeg http://example.invalid/s1"
        })]),
        ..Playlist::default()
    })
    .await
    .unwrap();

    let search = |term: &str, types: Vec<&str>| {
        let opts = GlobalSearchOptions {
            search_term: term.to_string(),
            types: types.into_iter().map(str::to_string).collect(),
            exclude_hidden: true,
            sources: None,
            limit: 50,
            offset: 0,
        };
        db.global_search(opts)
    };

    // Turkish İ <-> i across Xtream, M3U (document fallback), and Stalker
    let r_insaat_upper = search("İnşaat", vec!["live"]).await.unwrap();
    let titles_upper: Vec<&str> = r_insaat_upper.iter().map(|r| r.title.as_str()).collect();
    assert!(titles_upper.contains(&"İnşaat Belgesel"), "got {titles_upper:?}");
    assert!(titles_upper.contains(&"inşaat kanal"), "got {titles_upper:?}");
    assert!(titles_upper.contains(&"İnşaat M3U"), "got {titles_upper:?}");
    assert!(titles_upper.contains(&"İnşaat Stalker"), "got {titles_upper:?}");

    let r_insaat_lower = search("inşaat", vec!["live"]).await.unwrap();
    assert!(r_insaat_lower.iter().any(|r| r.title == "İnşaat Belgesel"));

    // Build M3U FTS index and verify identical results via m3u_search_fts
    let indexed = db.rebuild_m3u_search_indexes().await.unwrap();
    assert_eq!(indexed, 3);

    let r_amelie = search("amelie", vec!["live", "movie"]).await.unwrap();
    let amelie_titles: Vec<&str> = r_amelie.iter().map(|r| r.title.as_str()).collect();
    assert!(amelie_titles.contains(&"Amélie"), "got {amelie_titles:?}");
    assert!(amelie_titles.contains(&"Amélie Live"), "got {amelie_titles:?}");

    let r_amelie_acc = search("Amélie", vec!["live", "movie"]).await.unwrap();
    assert!(r_amelie_acc.iter().any(|r| r.title == "Amélie"));
    assert!(r_amelie_acc.iter().any(|r| r.title == "Amélie Live"));

    // Compound token "A&E" and "X-Men"
    let r_ae = search("A&E", vec!["live"]).await.unwrap();
    let ae_titles: Vec<&str> = r_ae.iter().map(|r| r.title.as_str()).collect();
    assert!(ae_titles.contains(&"US: A&E"), "got {ae_titles:?}");
    assert!(ae_titles.contains(&"UK: A&E"), "got {ae_titles:?}");

    let r_xmen = search("X-Men", vec!["movie"]).await.unwrap();
    assert!(r_xmen.iter().any(|r| r.title == "X-Men: First Class"));

    // Short <= 2 char prefix fallback ("tv")
    let r_tv = search("tv", vec!["live"]).await.unwrap();
    let tv_titles: Vec<&str> = r_tv.iter().map(|r| r.title.as_str()).collect();
    assert!(tv_titles.contains(&"TV News"), "got {tv_titles:?}");
    assert!(!tv_titles.contains(&"Showtv"), "prefix-only <=2 char must exclude Showtv");

    // Source filter check
    let r_m3u_only = db
        .global_search(GlobalSearchOptions {
            search_term: "Amélie".into(),
            types: vec!["live".into(), "movie".into()],
            exclude_hidden: true,
            sources: Some(vec![SearchSource::M3u]),
            limit: 50,
            offset: 0,
        })
        .await
        .unwrap();
    assert_eq!(r_m3u_only.len(), 1);
    assert_eq!(r_m3u_only[0].title, "Amélie Live");

    db.drain_and_shutdown(Duration::from_secs(2))
        .await
        .unwrap();
}

#[tokio::test]
async fn parental_lock_filters_catalog_collections_dashboard_and_search() {
    let tmp = TempDb::new("parental_lock");
    let db = DbHandle::open(&tmp.0).expect("open db");

    db.upsert_playlist(Playlist {
        id: "xt-lock".into(),
        title: "Lock Test".into(),
        playlist_type: Some(PlaylistType::Xtream),
        ..Playlist::default()
    })
    .await
    .unwrap();

    db.save_xtream_categories(
        "xt-lock".into(),
        XtreamContentType::Movies,
        vec![
            XtreamCategoryInput {
                category_id: 1,
                category_name: "Public Movies".into(),
            },
            XtreamCategoryInput {
                category_id: 2,
                category_name: "Restricted Movies".into(),
            },
        ],
        vec![],
        vec![2],
    )
    .await
    .unwrap();

    db.save_xtream_content(
        "seed-lock",
        "xt-lock".into(),
        XtreamCatalogItemType::Movie,
        vec![
            xtream_item(1, 101, "Open Horizon", XtreamCatalogItemType::Movie),
            xtream_item(2, 102, "Locked Secret", XtreamCatalogItemType::Movie),
        ],
    )
    .await
    .unwrap();

    // Find content IDs
    let all_page = db
        .get_content_page(ContentPageQuery {
            playlist_id: "xt-lock".into(),
            content_type: XtreamCatalogItemType::Movie,
            category_id: None,
            offset: 0,
            limit: 50,
            sort_by: None,
        })
        .await
        .unwrap();
    assert_eq!(all_page.items.len(), 2);

    let open_id = all_page.items.iter().find(|i| i.xtream_id == 101).unwrap().id;
    let locked_id = all_page.items.iter().find(|i| i.xtream_id == 102).unwrap().id;

    // Favorite, recently viewed, and continue-watching on both items
    db.toggle_favorite(open_id, "xt-lock".into()).await.unwrap();
    db.toggle_favorite(locked_id, "xt-lock".into()).await.unwrap();
    db.record_recently_viewed(open_id, "xt-lock".into()).await.unwrap();
    db.record_recently_viewed(locked_id, "xt-lock".into()).await.unwrap();
    db.save_playback_position(
        "xt-lock".into(),
        PlaybackPositionInput {
            content_xtream_id: 101,
            content_type: "vod".into(),
            series_xtream_id: None,
            season_number: None,
            episode_number: None,
            position_seconds: 120,
            duration_seconds: Some(3600),
        },
    )
    .await
    .unwrap();
    db.save_playback_position(
        "xt-lock".into(),
        PlaybackPositionInput {
            content_xtream_id: 102,
            content_type: "vod".into(),
            series_xtream_id: None,
            season_number: None,
            episode_number: None,
            position_seconds: 240,
            duration_seconds: Some(3600),
        },
    )
    .await
    .unwrap();

    // Enable parental lock!
    db.set_parental_lock_active(true);

    // 1. Categories
    let cats = db
        .get_categories("xt-lock".into(), XtreamContentType::Movies)
        .await
        .unwrap();
    assert_eq!(cats.len(), 1);
    assert_eq!(cats[0].name, "Public Movies");

    // 2. Content page
    let page = db
        .get_content_page(ContentPageQuery {
            playlist_id: "xt-lock".into(),
            content_type: XtreamCatalogItemType::Movie,
            category_id: None,
            offset: 0,
            limit: 50,
            sort_by: None,
        })
        .await
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].title, "Open Horizon");

    // 3. Xtream recently added
    let recent_added = db
        .get_xtream_recently_added(Some(XtreamCatalogItemType::Movie), 50, None)
        .await
        .unwrap();
    assert_eq!(recent_added.len(), 1);
    assert_eq!(recent_added[0].content.title, "Open Horizon");

    // 4. Favorites
    let favs = db
        .list_favorites(Some("xt-lock".into()), None, false, 50)
        .await
        .unwrap();
    assert_eq!(favs.len(), 1);
    assert_eq!(favs[0].title, "Open Horizon");

    // 5. Recently viewed
    let rv = db
        .list_recently_viewed(Some("xt-lock".into()), 50)
        .await
        .unwrap();
    assert_eq!(rv.len(), 1);
    assert_eq!(rv[0].title, "Open Horizon");

    // 6. Continue watching
    let cw = db
        .list_continue_watching(Some("xt-lock".into()), 50)
        .await
        .unwrap();
    assert_eq!(cw.len(), 1);
    assert_eq!(cw[0].title.as_deref(), Some("Open Horizon"));

    // 7. Global search
    let hits = db
        .global_search(GlobalSearchOptions {
            search_term: "Locked Secret".into(),
            types: vec!["movie".into()],
            exclude_hidden: true,
            sources: None,
            limit: 50,
            offset: 0,
        })
        .await
        .unwrap();
    assert!(hits.is_empty(), "locked item must not appear in search");

    // Unlocking restores visibility
    db.set_parental_lock_active(false);
    let unlocked_hits = db
        .global_search(GlobalSearchOptions {
            search_term: "Locked Secret".into(),
            types: vec!["movie".into()],
            exclude_hidden: true,
            sources: None,
            limit: 50,
            offset: 0,
        })
        .await
        .unwrap();
    assert_eq!(unlocked_hits.len(), 1);

    db.drain_and_shutdown(Duration::from_secs(2))
        .await
        .unwrap();
}

#[tokio::test]
async fn delete_playlist_preserves_downloads_and_recordings() {
    let tmp = TempDb::new("delete_preserves");
    let db = DbHandle::open(&tmp.0).expect("open db");

    db.upsert_playlist(Playlist {
        id: "pl-del".into(),
        title: "Deletable Source".into(),
        playlist_type: Some(PlaylistType::Xtream),
        ..Playlist::default()
    })
    .await
    .unwrap();
    db.save_xtream_categories(
        "pl-del".into(),
        XtreamContentType::Movies,
        vec![XtreamCategoryInput {
            category_id: 1,
            category_name: "Movies".into(),
        }],
        vec![],
        vec![],
    )
    .await
    .unwrap();
    db.save_xtream_content(
        "seed-del",
        "pl-del".into(),
        XtreamCatalogItemType::Movie,
        vec![xtream_item(1, 500, "Saved Movie", XtreamCatalogItemType::Movie)],
    )
    .await
    .unwrap();

    // Enqueue a download & create a DVR recording tied to playlist_id "pl-del"
    let dl_id = db
        .enqueue_download(DownloadItem {
            id: 0,
            playlist_id: "pl-del".into(),
            xtream_id: 500,
            content_type: DownloadContentType::Vod,
            programme_start: 0,
            catchup: None,
            series_xtream_id: None,
            season_number: None,
            episode_number: None,
            episode_identity_scope: None,
            title: "Saved Movie".into(),
            url: "https://example.invalid/movie.mp4".into(),
            file_name: Some("movie.mp4".into()),
            file_path: Some("C:\\Downloads\\movie.mp4".into()),
            poster_url: None,
            request_headers: None,
            resume_validator: None,
            metadata_snapshot: None,
            status: DownloadStatus::Completed,
            bytes_downloaded: 1024,
            total_bytes: Some(1024),
            error_message: None,
            created_at: String::new(),
            updated_at: String::new(),
            drm: None,
        })
        .await
        .unwrap();
    assert!(dl_id > 0);

    let rec_id = db
        .create_recording(RecordingItem {
            id: 0,
            session_id: None,
            owner_pid: Some(9999),
            status: RecordingStatus::Completed,
            recorder_kind: DvrRecorderKind::DvrManual,
            file_path: Some("C:\\Recordings\\show.ts".into()),
            file_size_bytes: 2048,
            channel_name: "News 1".into(),
            channel_logo_url: None,
            playlist_id: Some("pl-del".into()),
            playlist_name: Some("Deletable Source".into()),
            source_type: Some(RecordingSourceType::Xtream),
            epg_channel_id: None,
            program_title: Some("Evening Show".into()),
            program_description: None,
            program_start: None,
            program_stop: None,
            programs_json: None,
            error_message: None,
            started_at: Some("2026-06-01T18:00:00Z".into()),
            ended_at: Some("2026-06-01T19:00:00Z".into()),
            stream_url: None,
            request_headers: None,
            dvr_source_json: None,
            scheduled_start: None,
            scheduled_stop: None,
            recording_directory: None,
            source_item_key: None,
            created_at: String::new(),
            updated_at: String::new(),
        })
        .await
        .unwrap();
    assert!(rec_id > 0);

    db.delete_playlist("del-pl", "pl-del".into())
        .await
        .expect("delete playlist");

    assert!(db.get_playlist("pl-del".into()).await.unwrap().is_none());
    let downloads = db.list_downloads().await.unwrap();
    assert_eq!(downloads.len(), 1);
    assert_eq!(downloads[0].title, "Saved Movie");

    let recordings = db.list_recordings().await.unwrap();
    assert_eq!(recordings.len(), 1);
    assert_eq!(recordings[0].channel_name, "News 1");

    let usage = db.get_storage_usage().await.unwrap();
    assert!(usage.database_bytes > 0);

    db.drain_and_shutdown(Duration::from_secs(2))
        .await
        .unwrap();
}
