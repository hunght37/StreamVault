pub use crate::migrations::tables_ddl::*;

pub const RECENTLY_VIEWED_CHRONOLOGY: &str =
    "CASE WHEN viewed_at GLOB '[0-9][0-9][0-9][0-9]-*' THEN julianday(viewed_at) END";

pub const M3U_SEARCH_INDEX_STATE_READY: i64 = 0;
pub const M3U_SEARCH_INDEX_STATE_STALE: i64 = 1;
pub const M3U_SEARCH_INDEX_STATE_BUILDING: i64 = 2;

pub const PLAYLISTS_COLUMNS: &[(&str, &str)] = &[
    ("id", "TEXT PRIMARY KEY"),
    ("name", "TEXT NOT NULL"),
    ("serverUrl", "TEXT"),
    ("username", "TEXT"),
    ("password", "TEXT"),
    ("date_created", "TEXT DEFAULT (datetime('now'))"),
    ("last_updated", "TEXT"),
    (
        "type",
        "TEXT NOT NULL CHECK (type IN ('xtream', 'stalker', 'm3u-file', 'm3u-text', 'm3u-url'))",
    ),
    ("userAgent", "TEXT"),
    ("origin", "TEXT"),
    ("referrer", "TEXT"),
    ("filePath", "TEXT"),
    ("epg_urls", "TEXT"),
    ("detected_epg_urls", "TEXT"),
    ("manual_epg_urls", "TEXT"),
    ("disabled_epg_urls", "TEXT"),
    ("auto_import_epg", "INTEGER"),
    ("autoRefresh", "INTEGER DEFAULT 0"),
    ("macAddress", "TEXT"),
    ("url", "TEXT"),
    ("portal_url", "TEXT"),
    ("count", "INTEGER"),
    ("import_date", "TEXT"),
    ("update_date", "INTEGER"),
    ("position", "INTEGER"),
    ("favorites", "TEXT"),
    ("recently_viewed", "TEXT"),
    ("last_usage", "TEXT"),
    ("payload", "TEXT"),
];

pub fn playlists_table_sql(table_name: &str) -> String {
    let cols: Vec<String> = PLAYLISTS_COLUMNS
        .iter()
        .map(|(name, def)| format!("    {name} {def}"))
        .collect();
    format!("CREATE TABLE IF NOT EXISTS {table_name} (\n{}\n)", cols.join(",\n"))
}

pub fn favorites_table_sql(name: &str) -> String {
    format!(
        "CREATE TABLE IF NOT EXISTS {name} (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            content_id INTEGER,
            playlist_id TEXT NOT NULL,
            xtream_id INTEGER NOT NULL,
            type TEXT NOT NULL CHECK (type IN ('live', 'movie', 'series')),
            title TEXT NOT NULL,
            poster_url TEXT,
            backdrop_url TEXT,
            tmdb_id INTEGER,
            release_year INTEGER,
            original_title TEXT,
            identity_conflict INTEGER NOT NULL DEFAULT 0,
            added_at TEXT DEFAULT (datetime('now')),
            position INTEGER DEFAULT 0,
            FOREIGN KEY (content_id) REFERENCES content(id) ON DELETE SET NULL,
            FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE
        )"
    )
}

pub const PLAYLIST_PAYLOADS_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS playlist_payloads (
    playlist_id TEXT PRIMARY KEY REFERENCES playlists (id) ON DELETE CASCADE,
    payload TEXT NOT NULL
)";

pub const PLAYLIST_DOCUMENT_META_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS playlist_document_meta (
    playlist_id TEXT PRIMARY KEY REFERENCES playlists (id) ON DELETE CASCADE,
    meta TEXT NOT NULL
)";

pub const PLAYLIST_DOCUMENT_META_TRIGGERS_SQL: &[&str] = &[
    "CREATE TRIGGER IF NOT EXISTS playlist_document_meta_reset_on_insert
     AFTER INSERT ON playlist_payloads
     BEGIN
         DELETE FROM playlist_document_meta WHERE playlist_id = NEW.playlist_id;
     END",
    "CREATE TRIGGER IF NOT EXISTS playlist_document_meta_reset_on_update
     AFTER UPDATE OF payload ON playlist_payloads
     BEGIN
         DELETE FROM playlist_document_meta WHERE playlist_id = NEW.playlist_id;
     END",
];

pub const M3U_SEARCH_INDEX_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS m3u_search_index (
    playlist_id TEXT PRIMARY KEY,
    first_rowid INTEGER NOT NULL,
    last_rowid INTEGER NOT NULL,
    state INTEGER NOT NULL,
    hidden_groups TEXT
)";

pub const M3U_SEARCH_FTS_TABLE_SQL: &str = "CREATE VIRTUAL TABLE IF NOT EXISTS m3u_search_fts USING fts5(
    name,
    tvg_name,
    group_title,
    channel UNINDEXED,
    tokenize='trigram remove_diacritics 1'
)";

pub const M3U_SEARCH_INDEX_TRIGGERS_SQL: &[&str] = &[
    "CREATE TRIGGER IF NOT EXISTS m3u_search_index_stale_on_insert
     AFTER INSERT ON playlist_payloads
     BEGIN UPDATE m3u_search_index SET state = 1 WHERE playlist_id = NEW.playlist_id; END",
    "CREATE TRIGGER IF NOT EXISTS m3u_search_index_stale_on_update
     AFTER UPDATE OF payload ON playlist_payloads
     BEGIN UPDATE m3u_search_index SET state = 1 WHERE playlist_id = NEW.playlist_id; END",
    "CREATE TRIGGER IF NOT EXISTS m3u_search_index_stale_on_delete
     AFTER DELETE ON playlist_payloads
     BEGIN UPDATE m3u_search_index SET state = 1 WHERE playlist_id = OLD.playlist_id; END",
];

pub const FAVORITES_RECEIPT_CLEANUP_TRIGGER: &str = "CREATE TRIGGER IF NOT EXISTS favorites_receipts_playlist_delete
    AFTER DELETE ON playlists BEGIN
        DELETE FROM app_state WHERE substr(key, 1, length('xtream-favorites-restore:' || length(OLD.id) || ':' || OLD.id || ':')) =
            'xtream-favorites-restore:' || length(OLD.id) || ':' || OLD.id || ':'
            OR key IN ('xtream-import-status:' || OLD.id || ':live',
                'xtream-import-status:' || OLD.id || ':movie', 'xtream-import-status:' || OLD.id || ':series');
    END";

pub const CONTENT_TITLE_FTS_TRIGGER_STATEMENTS: &[&str] = &[
    "CREATE TRIGGER IF NOT EXISTS content_title_fts_ai AFTER INSERT ON content BEGIN
        INSERT INTO content_title_fts(rowid, title) VALUES (new.id, new.title);
     END",
    "CREATE TRIGGER IF NOT EXISTS content_title_fts_ad AFTER DELETE ON content BEGIN
        INSERT INTO content_title_fts(content_title_fts, rowid, title) VALUES ('delete', old.id, old.title);
     END",
    "CREATE TRIGGER IF NOT EXISTS content_title_fts_au AFTER UPDATE ON content BEGIN
        INSERT INTO content_title_fts(content_title_fts, rowid, title) VALUES ('delete', old.id, old.title);
        INSERT INTO content_title_fts(rowid, title) VALUES (new.id, new.title);
     END",
];

pub fn content_title_fts_statement(remove_diacritics: bool, table: &str) -> String {
    let tokenize = if remove_diacritics {
        "'trigram remove_diacritics 1'"
    } else {
        "'trigram'"
    };
    format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS {table} USING fts5(
            title,
            content='content',
            content_rowid='id',
            tokenize={tokenize}
        )"
    )
}

pub fn create_table_statements() -> Vec<String> {
    let mut stmts = vec![
        playlists_table_sql("playlists"),
        PLAYLIST_PAYLOADS_TABLE_SQL.to_string(),
        PLAYLIST_DOCUMENT_META_TABLE_SQL.to_string(),
    ];
    stmts.extend(PLAYLIST_DOCUMENT_META_TRIGGERS_SQL.iter().map(|s| (*s).to_string()));
    stmts.push(M3U_SEARCH_INDEX_TABLE_SQL.to_string());
    stmts.push(M3U_SEARCH_FTS_TABLE_SQL.to_string());
    stmts.extend(M3U_SEARCH_INDEX_TRIGGERS_SQL.iter().map(|s| (*s).to_string()));
    stmts.extend([
        "CREATE TABLE IF NOT EXISTS app_state (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL,
            updated_at TEXT DEFAULT (datetime('now'))
        )".to_string(),
        "CREATE TABLE IF NOT EXISTS categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            playlist_id TEXT NOT NULL,
            name TEXT NOT NULL,
            type TEXT NOT NULL CHECK (type IN ('live', 'movies', 'series')),
            xtream_id INTEGER NOT NULL,
            hidden INTEGER DEFAULT 0,
            locked INTEGER DEFAULT 0,
            provider_order INTEGER,
            UNIQUE(playlist_id, type, xtream_id),
            FOREIGN KEY (playlist_id) REFERENCES playlists (id) ON DELETE CASCADE
        )".to_string(),
        "CREATE TABLE IF NOT EXISTS content (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            category_id INTEGER NOT NULL,
            title TEXT NOT NULL,
            rating TEXT,
            added TEXT,
            catalog_added INTEGER,
            poster_url TEXT,
            backdrop_url TEXT,
            tmdb_id INTEGER,
            release_year INTEGER,
            original_title TEXT,
            epg_channel_id TEXT,
            tv_archive INTEGER,
            tv_archive_duration INTEGER,
            direct_source TEXT,
            xtream_id INTEGER NOT NULL,
            type TEXT NOT NULL CHECK (type IN ('live', 'movie', 'series')),
            UNIQUE(category_id, type, xtream_id),
            FOREIGN KEY (category_id) REFERENCES categories (id) ON DELETE CASCADE
        )".to_string(),
        "CREATE TABLE IF NOT EXISTS recently_viewed (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            content_id INTEGER NOT NULL,
            playlist_id TEXT NOT NULL,
            viewed_at TEXT DEFAULT (datetime('now')),
            FOREIGN KEY (content_id) REFERENCES content (id) ON DELETE CASCADE,
            FOREIGN KEY (playlist_id) REFERENCES playlists (id) ON DELETE CASCADE
        )".to_string(),
        favorites_table_sql("favorites"),
        FAVORITES_RECEIPT_CLEANUP_TRIGGER.to_string(),
        "CREATE INDEX IF NOT EXISTS idx_content_type ON content(type)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_content_category ON content(category_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_categories_playlist ON categories(playlist_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_content_title ON content(title)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_content_xtream ON content(xtream_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_content_type_added ON content(type, added)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_categories_type ON categories(type)".to_string(),
        content_title_fts_statement(true, "content_title_fts"),
    ]);
    stmts.extend(CONTENT_TITLE_FTS_TRIGGER_STATEMENTS.iter().map(|s| (*s).to_string()));
    stmts.extend([
        "CREATE UNIQUE INDEX IF NOT EXISTS favorites_content_playlist_unique ON favorites(content_id, playlist_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS favorites_playlist_idx ON favorites(playlist_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS favorites_content_idx ON favorites(content_id)".to_string(),
        "CREATE UNIQUE INDEX IF NOT EXISTS recently_viewed_content_playlist_unique ON recently_viewed(content_id, playlist_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS recently_viewed_playlist_idx ON recently_viewed(playlist_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS recently_viewed_viewed_at_idx ON recently_viewed(viewed_at)".to_string(),
        "CREATE INDEX IF NOT EXISTS recently_viewed_playlist_viewed_idx ON recently_viewed(playlist_id, viewed_at DESC)".to_string(),
        format!("CREATE INDEX IF NOT EXISTS recently_viewed_chronology_idx ON recently_viewed({RECENTLY_VIEWED_CHRONOLOGY})"),
        format!("CREATE INDEX IF NOT EXISTS recently_viewed_playlist_chronology_idx ON recently_viewed(playlist_id, {RECENTLY_VIEWED_CHRONOLOGY})"),
    ]);
    stmts.extend(epg_create_table_statements());
    stmts.extend([
        "CREATE TABLE IF NOT EXISTS vod_source_pins (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            match_key TEXT NOT NULL UNIQUE,
            playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
            content_id INTEGER NOT NULL,
            portal_type TEXT NOT NULL CHECK (portal_type IN ('xtream', 'stalker', 'm3u')),
            updated_at TEXT DEFAULT (datetime('now'))
        )".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_vod_source_pins_playlist ON vod_source_pins(playlist_id)".to_string(),
        "CREATE TABLE IF NOT EXISTS playback_positions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            playlist_id TEXT NOT NULL,
            content_xtream_id INTEGER NOT NULL,
            content_type TEXT NOT NULL CHECK (content_type IN ('vod', 'episode')),
            series_xtream_id INTEGER,
            season_number INTEGER,
            episode_number INTEGER,
            position_seconds INTEGER NOT NULL DEFAULT 0,
            duration_seconds INTEGER,
            updated_at TEXT DEFAULT (datetime('now')),
            FOREIGN KEY (playlist_id) REFERENCES playlists (id) ON DELETE CASCADE
        )".to_string(),
        "CREATE UNIQUE INDEX IF NOT EXISTS playback_positions_content_playlist_unique ON playback_positions(content_xtream_id, playlist_id, content_type)".to_string(),
        "CREATE INDEX IF NOT EXISTS playback_positions_playlist_idx ON playback_positions(playlist_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS playback_positions_series_idx ON playback_positions(series_xtream_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS playback_positions_updated_idx ON playback_positions(updated_at)".to_string(),
        "CREATE INDEX IF NOT EXISTS playback_positions_playlist_updated_idx ON playback_positions(playlist_id, updated_at DESC)".to_string(),
        DOWNLOADS_TABLE_SQL.to_string(),
    ]);
    stmts.extend(DOWNLOADS_INDEX_STATEMENTS.iter().map(|s| (*s).to_string()));
    stmts.push(DOWNLOAD_ARCHIVE_FINALIZATIONS_SQL.to_string());
    stmts.push(RECORDINGS_TABLE_SQL.to_string());
    stmts.extend(RECORDINGS_BASE_INDEX_STATEMENTS.iter().map(|s| (*s).to_string()));
    stmts.push(TMDB_METADATA_TABLE_SQL.to_string());
    stmts.push(TMDB_METADATA_INDEX_SQL.to_string());
    stmts
}
