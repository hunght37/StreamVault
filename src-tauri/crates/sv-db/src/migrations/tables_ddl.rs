pub const DOWNLOADS_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS downloads (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    playlist_id TEXT NOT NULL,
    xtream_id INTEGER NOT NULL,
    content_type TEXT NOT NULL CHECK (content_type IN ('vod', 'episode', 'catchup')),
    programme_start INTEGER NOT NULL DEFAULT 0,
    catchup TEXT,
    series_xtream_id INTEGER,
    season_number INTEGER,
    episode_number INTEGER,
    episode_identity_scope TEXT,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    file_name TEXT,
    file_path TEXT,
    poster_url TEXT,
    request_headers TEXT,
    resume_validator TEXT,
    metadata_snapshot TEXT,
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'downloading', 'paused', 'completed', 'failed', 'canceled')),
    bytes_downloaded INTEGER DEFAULT 0,
    total_bytes INTEGER,
    error_message TEXT,
    created_at TEXT DEFAULT (datetime('now')),
    updated_at TEXT DEFAULT (datetime('now'))
)";

pub const DOWNLOADS_INDEX_STATEMENTS: &[&str] = &[
    "CREATE UNIQUE INDEX IF NOT EXISTS downloads_xtream_playlist_unique ON downloads(xtream_id, playlist_id, content_type) WHERE content_type != 'catchup'",
    "CREATE INDEX IF NOT EXISTS downloads_playlist_idx ON downloads(playlist_id)",
    "CREATE INDEX IF NOT EXISTS downloads_status_idx ON downloads(status)",
];

pub const DOWNLOAD_ARCHIVE_FINALIZATIONS_SQL: &str = "CREATE TABLE IF NOT EXISTS download_archive_finalizations (
    download_id INTEGER PRIMARY KEY REFERENCES downloads(id) ON DELETE CASCADE,
    proof TEXT NOT NULL
)";

pub fn download_archive_finalizations_table_sql(table_name: &str) -> String {
    format!(
        "CREATE TABLE IF NOT EXISTS {table_name} (
    download_id INTEGER PRIMARY KEY REFERENCES downloads(id) ON DELETE CASCADE,
    proof TEXT NOT NULL
)"
    )
}

pub const DOWNLOADS_CATCHUP_INDEX_SQL: &str = "CREATE UNIQUE INDEX IF NOT EXISTS downloads_catchup_unique
    ON downloads(xtream_id, playlist_id, programme_start) WHERE content_type = 'catchup'";

pub const RECORDINGS_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS recordings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id TEXT,
    owner_pid INTEGER,
    status TEXT NOT NULL DEFAULT 'recording' CHECK (status IN ('scheduled', 'recording', 'completed', 'interrupted', 'failed')),
    recorder_kind TEXT NOT NULL DEFAULT 'mpv' CHECK (recorder_kind IN ('mpv', 'dvr-manual', 'dvr-scheduled')),
    file_path TEXT NOT NULL,
    file_size_bytes INTEGER,
    channel_name TEXT NOT NULL,
    channel_logo_url TEXT,
    playlist_id TEXT,
    playlist_name TEXT,
    source_type TEXT CHECK (source_type IN ('m3u', 'xtream', 'stalker')),
    epg_channel_id TEXT,
    program_title TEXT,
    program_description TEXT,
    program_start TEXT,
    program_stop TEXT,
    programs_json TEXT,
    error_message TEXT,
    started_at TEXT NOT NULL,
    ended_at TEXT,
    stream_url TEXT,
    request_headers TEXT,
    dvr_source_json TEXT,
    scheduled_start TEXT,
    scheduled_stop TEXT,
    recording_directory TEXT,
    source_item_key TEXT,
    created_at TEXT DEFAULT (datetime('now')),
    updated_at TEXT DEFAULT (datetime('now'))
)";

pub const RECORDINGS_BASE_INDEX_STATEMENTS: &[&str] = &[
    "CREATE INDEX IF NOT EXISTS recordings_status_idx ON recordings(status)",
    "CREATE INDEX IF NOT EXISTS recordings_file_path_idx ON recordings(file_path)",
    "CREATE INDEX IF NOT EXISTS recordings_playlist_idx ON recordings(playlist_id)",
];

pub const RECORDINGS_INDEX_STATEMENTS: &[&str] = &[
    "CREATE INDEX IF NOT EXISTS recordings_status_idx ON recordings(status)",
    "CREATE INDEX IF NOT EXISTS recordings_file_path_idx ON recordings(file_path)",
    "CREATE INDEX IF NOT EXISTS recordings_playlist_idx ON recordings(playlist_id)",
    "CREATE INDEX IF NOT EXISTS recordings_scheduled_start_idx ON recordings(status, scheduled_start)",
];

pub const TMDB_METADATA_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS tmdb_metadata (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    media_type TEXT NOT NULL CHECK (media_type IN ('movie', 'tv', 'person')),
    lookup_key TEXT NOT NULL,
    language TEXT NOT NULL,
    tmdb_id INTEGER,
    payload TEXT,
    fetched_at TEXT DEFAULT (datetime('now'))
)";

pub const TMDB_METADATA_INDEX_SQL: &str =
    "CREATE UNIQUE INDEX IF NOT EXISTS tmdb_metadata_lookup_unique ON tmdb_metadata(media_type, lookup_key, language)";

pub const COLUMN_MIGRATION_STATEMENTS: &[&str] = &[
    "ALTER TABLE categories ADD COLUMN hidden INTEGER DEFAULT 0",
    "ALTER TABLE categories ADD COLUMN locked INTEGER DEFAULT 0",
    "ALTER TABLE categories ADD COLUMN provider_order INTEGER",
    "ALTER TABLE playlists ADD COLUMN portal_url TEXT",
    "ALTER TABLE playlists ADD COLUMN count INTEGER",
    "ALTER TABLE playlists ADD COLUMN import_date TEXT",
    "ALTER TABLE playlists ADD COLUMN update_date INTEGER",
    "ALTER TABLE playlists ADD COLUMN position INTEGER",
    "ALTER TABLE playlists ADD COLUMN favorites TEXT",
    "ALTER TABLE playlists ADD COLUMN recently_viewed TEXT",
    "ALTER TABLE playlists ADD COLUMN payload TEXT",
    "ALTER TABLE playlists ADD COLUMN epg_urls TEXT",
    "ALTER TABLE playlists ADD COLUMN detected_epg_urls TEXT",
    "ALTER TABLE playlists ADD COLUMN manual_epg_urls TEXT",
    "ALTER TABLE playlists ADD COLUMN disabled_epg_urls TEXT",
    "ALTER TABLE playlists ADD COLUMN auto_import_epg INTEGER",
    "ALTER TABLE favorites ADD COLUMN position INTEGER DEFAULT 0",
    "ALTER TABLE favorites ADD COLUMN identity_conflict INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE content ADD COLUMN epg_channel_id TEXT",
    "ALTER TABLE content ADD COLUMN tv_archive INTEGER",
    "ALTER TABLE content ADD COLUMN tv_archive_duration INTEGER",
    "ALTER TABLE content ADD COLUMN direct_source TEXT",
    "ALTER TABLE content ADD COLUMN backdrop_url TEXT",
    "ALTER TABLE content ADD COLUMN tmdb_id INTEGER",
    "ALTER TABLE content ADD COLUMN release_year INTEGER",
    "ALTER TABLE content ADD COLUMN original_title TEXT",
    "ALTER TABLE content ADD COLUMN catalog_added INTEGER",
    "ALTER TABLE epg_programs ADD COLUMN source_url TEXT",
    "ALTER TABLE epg_channel_sources ADD COLUMN write_order INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE downloads ADD COLUMN resume_validator TEXT",
    "ALTER TABLE downloads ADD COLUMN metadata_snapshot TEXT",
    "ALTER TABLE downloads ADD COLUMN episode_identity_scope TEXT",
];

pub const INDEX_MIGRATION_STATEMENTS: &[&str] = &[
    "CREATE INDEX IF NOT EXISTS idx_content_epg_channel ON content(epg_channel_id)",
    "CREATE INDEX IF NOT EXISTS idx_categories_visible ON categories(id, playlist_id, type) WHERE hidden = 0",
    "CREATE UNIQUE INDEX IF NOT EXISTS categories_playlist_type_xtream_unique ON categories(playlist_id, type, xtream_id)",
    "CREATE UNIQUE INDEX IF NOT EXISTS content_category_type_xtream_unique ON content(category_id, type, xtream_id)",
    "CREATE UNIQUE INDEX IF NOT EXISTS favorites_playlist_type_xtream_unique ON favorites(playlist_id, type, xtream_id)",
    "CREATE INDEX IF NOT EXISTS favorites_playlist_position_idx ON favorites(playlist_id, position, added_at DESC)",
    "CREATE INDEX IF NOT EXISTS idx_epg_programs_source ON epg_programs(source_url)",
    "CREATE INDEX IF NOT EXISTS idx_epg_programs_source_time_range ON epg_programs(source_url, channel_id, start, stop)",
];

pub fn epg_create_table_statements() -> Vec<String> {
    vec![
        "CREATE TABLE IF NOT EXISTS epg_channels (
            id TEXT PRIMARY KEY,
            display_name TEXT NOT NULL,
            icon_url TEXT,
            url TEXT,
            source_url TEXT NOT NULL,
            updated_at TEXT DEFAULT (datetime('now'))
        )".to_string(),
        "CREATE TABLE IF NOT EXISTS epg_channel_sources (
            channel_id TEXT NOT NULL,
            source_url TEXT NOT NULL,
            display_name TEXT NOT NULL,
            icon_url TEXT,
            url TEXT,
            updated_at TEXT DEFAULT (datetime('now')),
            write_order INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (channel_id, source_url),
            FOREIGN KEY (channel_id) REFERENCES epg_channels(id) ON DELETE CASCADE
        )".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_channel_sources_source ON epg_channel_sources(source_url)".to_string(),
        "CREATE TABLE IF NOT EXISTS epg_channel_names (
            channel_id TEXT NOT NULL,
            source_url TEXT NOT NULL,
            display_name TEXT NOT NULL,
            PRIMARY KEY (channel_id, source_url, display_name),
            FOREIGN KEY (channel_id, source_url)
                REFERENCES epg_channel_sources(channel_id, source_url) ON DELETE CASCADE
        )".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_channel_names_source ON epg_channel_names(source_url)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_channel_names_display_name ON epg_channel_names(display_name)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_channel_sources_name ON epg_channel_sources(display_name, source_url)".to_string(),
        "CREATE TABLE IF NOT EXISTS epg_programs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            channel_id TEXT NOT NULL,
            start TEXT NOT NULL,
            stop TEXT NOT NULL,
            title TEXT NOT NULL,
            description TEXT,
            category TEXT,
            icon_url TEXT,
            rating TEXT,
            episode_num TEXT,
            source_url TEXT,
            FOREIGN KEY (channel_id) REFERENCES epg_channels(id) ON DELETE CASCADE
        )".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_channels_source ON epg_channels(source_url)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_channels_name ON epg_channels(display_name)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_programs_channel ON epg_programs(channel_id)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_programs_start ON epg_programs(start)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_programs_stop ON epg_programs(stop)".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_programs_time_range ON epg_programs(channel_id, start, stop)".to_string(),
        "CREATE TABLE IF NOT EXISTS epg_channel_mappings (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            channel_key TEXT NOT NULL UNIQUE,
            epg_channel_id TEXT NOT NULL,
            playlist_id TEXT,
            updated_at TEXT DEFAULT (datetime('now'))
        )".to_string(),
        "CREATE INDEX IF NOT EXISTS idx_epg_channel_mappings_playlist ON epg_channel_mappings(playlist_id)".to_string(),
    ]
}
