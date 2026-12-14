use std::path::PathBuf;

use rusqlite::Connection;
use sv_db::migrations::epg_index::EPG_START_INSTANT_INDEX;
use sv_db::migrations::fts::{
    build_content_title_fts_batch, prepare_content_title_fts, ContentTitleFtsBatch,
    ContentTitleFtsStartup,
};
use sv_db::migrations::run_migrations;
use sv_db::udfs::configure_connection;
use sv_db::DbHandle;

fn temp_db_path(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("sv_db_test_{name}_{nanos}_{}.db", std::process::id()))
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

#[tokio::test]
async fn fresh_schema_creation_and_idempotency() {
    let tmp = TempDb::new("fresh_idempotent");
    let db1 = DbHandle::open(&tmp.0).expect("open first");

    let tables: Vec<String> = db1
        .read(|conn| {
            let map_e = |e: rusqlite::Error| sv_core::AppError::database(e.to_string());
            let mut stmt = conn
                .prepare(
                    "SELECT name FROM sqlite_master
                     WHERE type IN ('table', 'view')
                     ORDER BY name",
                )
                .map_err(map_e)?;
            let rows = stmt
                .query_map([], |r| r.get(0))
                .map_err(map_e)?
                .collect::<Result<Vec<String>, _>>()
                .map_err(map_e)?;
            Ok(rows)
        })
        .await
        .expect("list tables");

    for required in [
        "playlists",
        "playlist_payloads",
        "playlist_document_meta",
        "app_state",
        "categories",
        "content",
        "content_title_fts",
        "m3u_search_index",
        "m3u_search_fts",
        "recently_viewed",
        "favorites",
        "epg_channels",
        "epg_channel_sources",
        "epg_channel_names",
        "epg_programs",
        "epg_channel_mappings",
        "playback_positions",
        "downloads",
        "download_archive_finalizations",
        "recordings",
        "tmdb_metadata",
        "vod_source_pins",
    ] {
        assert!(
            tables.iter().any(|t| t == required),
            "missing table {required} in {tables:?}"
        );
    }

    let (fts_sql, idx_sql, fk, timeout): (String, String, i64, i64) = db1
        .read(|conn| {
            let map_e = |e: rusqlite::Error| sv_core::AppError::database(e.to_string());
            let fts_sql: String = conn
                .query_row(
                    "SELECT sql FROM sqlite_master WHERE name = 'content_title_fts'",
                    [],
                    |r| r.get(0),
                )
                .map_err(map_e)?;
            let idx_sql: String = conn
                .query_row(
                    "SELECT sql FROM sqlite_master WHERE type = 'index' AND name = ?1",
                    [EPG_START_INSTANT_INDEX],
                    |r| r.get(0),
                )
                .map_err(map_e)?;
            let fk: i64 = conn
                .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
                .map_err(map_e)?;
            let timeout: i64 = conn
                .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
                .map_err(map_e)?;
            Ok((fts_sql, idx_sql, fk, timeout))
        })
        .await
        .expect("read pragmas and ddl");

    assert!(fts_sql.contains("remove_diacritics 1"), "fts sql: {fts_sql}");
    assert!(
        !idx_sql.contains("xmltv_legacy_epoch"),
        "start instant index must not use UDF: {idx_sql}"
    );
    assert_eq!(fk, 1);
    assert_eq!(timeout, 5000);

    db1.drain_and_shutdown(std::time::Duration::from_secs(2))
        .await
        .expect("shutdown 1");

    // Second open must be completely idempotent.
    let db2 = DbHandle::open(&tmp.0).expect("open second");
    let count = db2.list_playlists().await.expect("list playlists").len();
    assert_eq!(count, 0);
    db2.drain_and_shutdown(std::time::Duration::from_secs(2))
        .await
        .expect("shutdown 2");
}

#[test]
fn upgrade_migrations_from_legacy_schemas_succeed_idempotently() {
    let tmp = TempDb::new("legacy_upgrades");
    let mut conn = Connection::open(&tmp.0).expect("open raw");
    configure_connection(&conn, false).expect("configure");

    // Build pre-upgrade tables:
    // 1. playlists with payload NOT last
    // 2. categories + content with duplicates & ms epoch added
    // 3. legacy favorites without xtream_id (including orphan row)
    // 4. legacy downloads without catchup / paused / with playlists FK
    // 5. legacy recordings without scheduled / dvr columns
    // 6. legacy tmdb_metadata without 'person'
    // 7. legacy epg_programs_fts + epg_programs missing source_url
    // 8. legacy content_title_fts with plain trigram
    conn.execute_batch(
        "CREATE TABLE playlists (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            serverUrl TEXT,
            username TEXT,
            password TEXT,
            date_created TEXT DEFAULT (datetime('now')),
            last_updated TEXT,
            type TEXT NOT NULL,
            userAgent TEXT,
            origin TEXT,
            referrer TEXT,
            filePath TEXT,
            autoRefresh INTEGER DEFAULT 0,
            macAddress TEXT,
            url TEXT,
            payload TEXT,
            last_usage TEXT
        );
        INSERT INTO playlists (id, name, type, last_usage) VALUES ('pl1', 'Src 1', 'xtream', '2026-01-01');

        CREATE TABLE categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            playlist_id TEXT NOT NULL,
            name TEXT NOT NULL,
            type TEXT NOT NULL,
            xtream_id INTEGER NOT NULL
        );
        INSERT INTO categories (playlist_id, name, type, xtream_id) VALUES
            ('pl1', 'Movies', 'movies', 10),
            ('pl1', 'Movies Dup', 'movies', 10);

        CREATE TABLE content (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            category_id INTEGER NOT NULL,
            title TEXT NOT NULL,
            added TEXT,
            xtream_id INTEGER NOT NULL,
            type TEXT NOT NULL
        );
        INSERT INTO content (category_id, title, added, xtream_id, type) VALUES
            (1, 'Amélie', '1700000000000', 55, 'movie'),
            (1, 'Amélie', '1700000000000', 55, 'movie'),
            (2, 'Second Film', '1700000005000', 56, 'movie');

        CREATE VIRTUAL TABLE content_title_fts USING fts5(
            title, content='content', content_rowid='id', tokenize='trigram'
        );

        CREATE TABLE favorites (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            content_id INTEGER,
            playlist_id TEXT NOT NULL,
            added_at TEXT DEFAULT (datetime('now')),
            position INTEGER DEFAULT 0
        );
        INSERT INTO favorites (content_id, playlist_id) VALUES (1, 'pl1'), (1, 'missing_pl');

        CREATE TABLE recently_viewed (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            content_id INTEGER NOT NULL,
            playlist_id TEXT NOT NULL,
            viewed_at TEXT DEFAULT (datetime('now'))
        );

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
        INSERT INTO downloads (playlist_id, xtream_id, content_type, title, url, status)
        VALUES ('pl1', 55, 'vod', 'Amélie', 'https://example.invalid/a.mp4', 'completed');

        CREATE TABLE recordings (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            session_id TEXT,
            owner_pid INTEGER,
            status TEXT NOT NULL DEFAULT 'recording' CHECK (status IN ('recording', 'completed', 'interrupted', 'failed')),
            file_path TEXT NOT NULL,
            file_size_bytes INTEGER,
            channel_name TEXT NOT NULL,
            channel_logo_url TEXT,
            playlist_id TEXT,
            playlist_name TEXT,
            source_type TEXT,
            epg_channel_id TEXT,
            program_title TEXT,
            program_description TEXT,
            program_start TEXT,
            program_stop TEXT,
            programs_json TEXT,
            error_message TEXT,
            started_at TEXT NOT NULL,
            ended_at TEXT,
            created_at TEXT DEFAULT (datetime('now')),
            updated_at TEXT DEFAULT (datetime('now'))
        );
        INSERT INTO recordings (status, file_path, channel_name, started_at)
        VALUES ('completed', 'C:\\rec\\a.ts', 'Ch 1', '2026-01-01T00:00:00Z');

        CREATE TABLE tmdb_metadata (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            media_type TEXT NOT NULL CHECK (media_type IN ('movie', 'tv')),
            lookup_key TEXT NOT NULL,
            language TEXT NOT NULL,
            tmdb_id INTEGER,
            payload TEXT,
            fetched_at TEXT DEFAULT (datetime('now'))
        );
        INSERT INTO tmdb_metadata (media_type, lookup_key, language, tmdb_id)
        VALUES ('movie', 'title:old|year:2020', 'en', NULL),
               ('movie', 'title:v2|year:2020|v2', 'en', NULL),
               ('movie', 'title:v3|year:2020|v3', 'en', NULL),
               ('movie', 'id:99', 'en', 99);

        CREATE TABLE epg_channels (
            id TEXT PRIMARY KEY,
            display_name TEXT NOT NULL,
            icon_url TEXT,
            url TEXT,
            source_url TEXT NOT NULL,
            updated_at TEXT
        );
        INSERT INTO epg_channels (id, display_name, source_url) VALUES ('ch1', 'Ch 1', 'https://example.invalid/epg.xml');
        CREATE TABLE epg_programs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            channel_id TEXT NOT NULL,
            start TEXT NOT NULL,
            stop TEXT NOT NULL,
            title TEXT NOT NULL,
            description TEXT,
            category TEXT,
            icon_url TEXT,
            rating TEXT,
            episode_num TEXT
        );
        INSERT INTO epg_programs (channel_id, start, stop, title)
        VALUES ('ch1', '2026-01-01T10:00:00Z', '2026-01-01T11:00:00Z', 'News');
        CREATE VIRTUAL TABLE epg_programs_fts USING fts5(title, content='epg_programs', content_rowid='id');",
    )
    .expect("seed legacy schema");

    run_migrations(&mut conn).expect("run migrations 1");
    run_migrations(&mut conn).expect("run migrations 2 idempotent");

    // 1. playlists.payload is last
    let mut col_stmt = conn
        .prepare("SELECT name FROM pragma_table_info('playlists')")
        .unwrap();
    let cols: Vec<String> = col_stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(cols.last().map(String::as_str), Some("payload"));

    // 2. duplicates removed & added normalized to seconds
    let content_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM content", [], |r| r.get(0))
        .unwrap();
    assert_eq!(content_count, 2);
    let added: String = conn
        .query_row("SELECT added FROM content WHERE xtream_id = 55", [], |r| r.get(0))
        .unwrap();
    assert_eq!(added, "1700000000");

    // 3. durable favorites retained both rows (including orphan) and gained xtream_id
    let fav_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM favorites", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fav_count, 2);

    // 4. downloads widened to allow catchup and paused and dropped playlist FK
    let dl_sql: String = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='downloads'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(dl_sql.contains("'catchup'"));
    assert!(dl_sql.contains("'paused'"));
    assert!(!dl_sql.contains("REFERENCES playlists"));

    // 5. recordings widened to DVR schema preserving legacy row as recorder_kind='mpv'
    let rec_kind: String = conn
        .query_row("SELECT recorder_kind FROM recordings WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(rec_kind, "mpv");

    // 6. tmdb_metadata widened to include 'person' and legacy search caches cleaned up
    let tmdb_sql: String = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='tmdb_metadata'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(tmdb_sql.contains("'person'"));

    // 7. epg_programs_fts dropped & source_url backfilled
    let fts_gone: Option<String> = conn
        .query_row(
            "SELECT name FROM sqlite_master WHERE name = 'epg_programs_fts'",
            [],
            |r| r.get(0),
        )
        .ok();
    assert!(fts_gone.is_none());
    let backfilled_src: Option<String> = conn
        .query_row("SELECT source_url FROM epg_programs WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(backfilled_src.as_deref(), Some("https://example.invalid/epg.xml"));

    // 8. content_title_fts upgraded to remove_diacritics 1 and finds "Amélie" via "amelie"
    let matched_title: String = conn
        .query_row(
            "SELECT c.title FROM content_title_fts
             JOIN content c ON c.id = content_title_fts.rowid
             WHERE content_title_fts MATCH '\"amelie\"'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(matched_title, "Amélie");
}

#[test]
fn deferred_content_title_fts_cursor_build_completes() {
    let tmp = TempDb::new("deferred_fts");
    let mut conn = Connection::open(&tmp.0).expect("open raw");
    configure_connection(&conn, false).expect("configure");
    run_migrations(&mut conn).expect("init");

    // Insert playlist, category, and 5 content rows
    conn.execute(
        "INSERT INTO playlists (id, name, type) VALUES ('p1', 'Test', 'xtream')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO categories (playlist_id, name, type, xtream_id) VALUES ('p1', 'Cat', 'movies', 1)",
        [],
    )
    .unwrap();
    for i in 1..=5 {
        conn.execute(
            "INSERT INTO content (category_id, title, xtream_id, type) VALUES (1, ?1, ?2, 'movie')",
            rusqlite::params![format!("Movie Alpha {i}"), i],
        )
        .unwrap();
    }

    // Force plain trigram + reset markers so prepare_content_title_fts triggers deferred build with limit = 2
    conn.execute_batch(
        "DELETE FROM app_state WHERE key LIKE 'migration:content-title-fts%';
         DROP TABLE content_title_fts;
         CREATE VIRTUAL TABLE content_title_fts USING fts5(title, content='content', content_rowid='id', tokenize='trigram');",
    )
    .unwrap();

    let status = prepare_content_title_fts(&mut conn, Some(2)).expect("deferred");
    assert_eq!(status, ContentTitleFtsStartup::Deferred);

    assert_eq!(
        build_content_title_fts_batch(&mut conn, 2).unwrap(),
        ContentTitleFtsBatch::Pending
    );
    assert_eq!(
        build_content_title_fts_batch(&mut conn, 2).unwrap(),
        ContentTitleFtsBatch::Pending
    );
    assert_eq!(
        build_content_title_fts_batch(&mut conn, 2).unwrap(),
        ContentTitleFtsBatch::Pending
    );
    assert_eq!(
        build_content_title_fts_batch(&mut conn, 2).unwrap(),
        ContentTitleFtsBatch::Done
    );
    assert_eq!(
        build_content_title_fts_batch(&mut conn, 2).unwrap(),
        ContentTitleFtsBatch::Idle
    );

    let hits: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM content_title_fts WHERE content_title_fts MATCH '\"alpha\"'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(hits, 5);
}
