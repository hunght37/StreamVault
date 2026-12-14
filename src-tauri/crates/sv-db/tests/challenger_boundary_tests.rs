use std::path::PathBuf;
use std::time::Duration;

use rusqlite::Connection;
use serde_json::json;
use sv_core::{Playlist, PlaylistType, XtreamCatalogItemType, XtreamContentType};
use sv_db::migrations::run_migrations;
use sv_db::repos::downloads::{get_archive_finalization, record_archive_finalization};
use sv_db::udfs::configure_connection;
use sv_db::{
    ContentPageQuery, DbHandle, GlobalSearchOptions, SearchSource, XtreamCategoryInput,
    XtreamContentInput,
};

struct TempDb(PathBuf);
impl TempDb {
    fn new(name: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Self(std::env::temp_dir().join(format!(
            "sv_db_challenger_{name}_{nanos}_{}.db",
            std::process::id()
        )))
    }
}
impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
        let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
    }
}

fn mk_movie(cat: i64, xid: i64, title: &str) -> XtreamContentInput {
    XtreamContentInput {
        category_xtream_id: cat,
        xtream_id: xid,
        title: title.to_string(),
        rating: None,
        added: Some("1700000000".into()),
        catalog_added: Some(1700000000),
        poster_url: None,
        backdrop_url: None,
        tmdb_id: None,
        release_year: None,
        original_title: None,
        epg_channel_id: None,
        tv_archive: None,
        tv_archive_duration: None,
        direct_source: None,
        content_type: XtreamCatalogItemType::Movie,
    }
}

#[tokio::test]
async fn parental_lock_blocks_direct_category_query_sqli_and_list_favorites_include_locked() {
    let tmp = TempDb::new("lock_boundary");
    let db = DbHandle::open(&tmp.0).expect("open db");

    db.upsert_playlist(Playlist {
        id: "pl1".into(),
        title: "Lock Boundary".into(),
        playlist_type: Some(PlaylistType::Xtream),
        ..Default::default()
    })
    .await
    .unwrap();

    db.save_xtream_categories(
        "pl1".into(),
        XtreamContentType::Movies,
        vec![
            XtreamCategoryInput {
                category_id: 1,
                category_name: "Public".into(),
            },
            XtreamCategoryInput {
                category_id: 2,
                category_name: "Locked".into(),
            },
        ],
        vec![],
        vec![2],
    )
    .await
    .unwrap();

    db.save_xtream_content(
        "seed",
        "pl1".into(),
        XtreamCatalogItemType::Movie,
        vec![
            mk_movie(1, 101, "Open Movie"),
            mk_movie(2, 202, "Restricted Movie"),
        ],
    )
    .await
    .unwrap();

    let (locked_cid, locked_cat_id): (i64, i64) = db
        .read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT id, category_id FROM content WHERE xtream_id = 202",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap())
        })
        .await
        .unwrap();

    db.toggle_favorite(locked_cid, "pl1".into()).await.unwrap();
    db.set_parental_lock_active(true);

    // Direct category_id targeting locked category must return empty
    let page = db
        .get_content_page(ContentPageQuery {
            playlist_id: "pl1".into(),
            content_type: XtreamCatalogItemType::Movie,
            category_id: Some(locked_cat_id),
            sort_by: None,
            offset: 0,
            limit: 50,
        })
        .await
        .unwrap();
    assert!(page.items.is_empty(), "direct category_id leaked locked items");

    // SQLi attempts must not bypass filters or error
    let sqli_search = db
        .global_search(GlobalSearchOptions {
            search_term: "Restricted%' OR 1=1 --".into(),
            types: vec!["movie".into()],
            sources: None,
            exclude_hidden: true,
            limit: 50,
            offset: 0,
        })
        .await
        .unwrap();
    assert!(sqli_search.is_empty());

    // DbHandle::list_favorites takes 3 args and always enforces active parental lock
    let favs = db.list_favorites(None, None, 50).await.unwrap();
    assert!(
        !favs.iter().any(|f| f.xtream_id == 202),
        "list_favorites must enforce active parental lock"
    );

    // Stalker payload search must enforce locked categories & censored flag when parental lock is active
    db.upsert_playlist(Playlist {
        id: "st-lock".into(),
        title: "Stalker Lock".into(),
        playlist_type: Some(PlaylistType::Stalker),
        items: Some(vec![
            json!({"id": "1", "name": "Stalker Open", "category_id": "10", "type": "movie"}),
            json!({"id": "2", "name": "Stalker Censored", "category_id": "10", "type": "movie", "censored": 1}),
            json!({"id": "3", "name": "Stalker Locked Cat", "category_id": "20", "type": "movie"}),
        ]),
        ..Default::default()
    })
    .await
    .unwrap();
    db.save_xtream_categories(
        "st-lock".into(),
        XtreamContentType::Movies,
        vec![
            XtreamCategoryInput { category_id: 10, category_name: "Open".into() },
            XtreamCategoryInput { category_id: 20, category_name: "Adult".into() },
        ],
        vec![],
        vec![20],
    )
    .await
    .unwrap();

    let stalker_hits = db
        .global_search(GlobalSearchOptions {
            search_term: "Stalker".into(),
            types: vec!["movie".into()],
            sources: Some(vec![SearchSource::Stalker]),
            exclude_hidden: true,
            limit: 50,
            offset: 0,
        })
        .await
        .unwrap();
    let stalker_titles: Vec<&str> = stalker_hits.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(stalker_titles, vec!["Stalker Open"]);

    db.drain_and_shutdown(Duration::from_secs(2))
        .await
        .unwrap();
}

#[tokio::test]
async fn external_m3u_rename_via_list_then_upsert_preserves_playlist_payloads() {
    let tmp = TempDb::new("m3u_rename_preserves_payload");
    let db = DbHandle::open(&tmp.0).expect("open db");

    db.upsert_playlist(Playlist {
        id: "m3u-ext-1".into(),
        title: "Original M3U".into(),
        playlist_type: Some(PlaylistType::M3uUrl),
        url: Some("https://example.invalid/list.m3u8".into()),
        source_raw_m3u: Some("#EXTM3U\n#EXTINF:-1,Chan A\nhttps://example.invalid/a.ts\n".into()),
        items: Some(vec![
            json!({"id": "a", "name": "Chan A", "url": "https://example.invalid/a.ts"}),
            json!({"id": "b", "name": "Chan B", "url": "https://example.invalid/b.ts"}),
        ]),
        count: 2,
        ..Default::default()
    })
    .await
    .unwrap();

    // list_playlists omits out-of-row payload items/source_raw_m3u for external M3U
    let mut listed = db.list_playlists().await.unwrap();
    assert_eq!(listed.len(), 1);
    let mut renamed = listed.remove(0);
    assert!(renamed.items.is_none());
    renamed.title = "Renamed M3U".into();

    db.upsert_playlist(renamed).await.unwrap();

    let fetched = db.get_playlist("m3u-ext-1".into()).await.unwrap().expect("playlist exists");
    assert_eq!(fetched.title, "Renamed M3U");
    let items = fetched.items.expect("playlist_payloads items must be preserved");
    assert_eq!(items.len(), 2);

    db.drain_and_shutdown(Duration::from_secs(2))
        .await
        .unwrap();
}

#[test]
fn legacy_downloads_migration_allows_record_archive_finalization_without_dangling_fk() {
    let tmp = TempDb::new("legacy_downloads_fk");
    let mut conn = Connection::open(&tmp.0).expect("open raw");
    configure_connection(&conn, false).expect("configure");

    conn.execute_batch(
        "CREATE TABLE playlists (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            type TEXT NOT NULL,
            last_usage TEXT
        );
        INSERT INTO playlists (id, name, type) VALUES ('pl1', 'Src', 'xtream');
        CREATE TABLE downloads (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
            xtream_id INTEGER NOT NULL,
            content_type TEXT NOT NULL CHECK (content_type IN ('vod', 'episode')),
            series_xtream_id INTEGER,
            season_number INTEGER,
            episode_number INTEGER,
            title TEXT NOT NULL,
            url TEXT NOT NULL,
            file_name TEXT,
            file_path TEXT,
            poster_url TEXT,
            status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'downloading', 'completed', 'failed', 'canceled')),
            bytes_downloaded INTEGER DEFAULT 0,
            total_bytes INTEGER,
            error_message TEXT,
            created_at TEXT DEFAULT (datetime('now')),
            updated_at TEXT DEFAULT (datetime('now'))
        );
        INSERT INTO downloads (id, playlist_id, xtream_id, content_type, title, url, status)
        VALUES (7, 'pl1', 100, 'vod', 'Test Clip', 'https://example.invalid/clip.ts', 'downloading');",
    )
    .expect("seed legacy downloads");

    run_migrations(&mut conn).expect("run migrations");

    // Verify foreign_keys is ON and record_archive_finalization succeeds without dangling FK error
    let fk_on: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
    assert_eq!(fk_on, 1);

    record_archive_finalization(&mut conn, 7, "proof-sha256-ok")
        .expect("record_archive_finalization must succeed after legacy downloads migration");
    let proof = get_archive_finalization(&conn, 7).expect("read proof");
    assert_eq!(proof.as_deref(), Some("proof-sha256-ok"));
}

#[tokio::test]
async fn concurrent_25k_writer_and_16_readers_succeed_under_wal() {
    let tmp = TempDb::new("wal_pool_stress");
    let db = DbHandle::open(&tmp.0).expect("open db");

    db.upsert_playlist(Playlist {
        id: "conc".into(),
        title: "Conc".into(),
        playlist_type: Some(PlaylistType::Xtream),
        ..Default::default()
    })
    .await
    .unwrap();
    db.save_xtream_categories(
        "conc".into(),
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

    let items: Vec<XtreamContentInput> = (1..=25_000)
        .map(|i| mk_movie(1, i, &format!("Film {i}")))
        .collect();
    let db_w = db.clone();
    let writer = tokio::spawn(async move {
        db_w.save_xtream_content("bulk", "conc".into(), XtreamCatalogItemType::Movie, items)
            .await
    });

    let mut readers = Vec::new();
    for r in 0..16 {
        let db_r = db.clone();
        readers.push(tokio::spawn(async move {
            for i in 0..15 {
                db_r.get_content_page(ContentPageQuery {
                    playlist_id: "conc".into(),
                    content_type: XtreamCatalogItemType::Movie,
                    category_id: None,
                    sort_by: None,
                    offset: (r * 10 + i) % 100,
                    limit: 50,
                })
                .await?;
            }
            Ok::<_, sv_core::AppError>(())
        }));
    }

    assert_eq!(writer.await.unwrap().unwrap(), 25_000);
    for r in readers {
        r.await.unwrap().expect("reader must succeed under WAL");
    }

    db.drain_and_shutdown(Duration::from_secs(2))
        .await
        .unwrap();
}
