pub mod epg_index;
pub mod fts;
pub mod tables;
pub mod tables_ddl;
pub mod upgrades_data;
pub mod upgrades_schema;
pub mod upgrades_tables;

use rusqlite::Connection;

use crate::error::{is_duplicate_column_error, map_sqlite_err, DbResult};

use self::epg_index::prepare_small_epg_start_search_index;
use self::fts::prepare_content_title_fts;
use self::tables::{
    create_table_statements, COLUMN_MIGRATION_STATEMENTS, INDEX_MIGRATION_STATEMENTS,
};
use self::upgrades_data::{
    backfill_epg_program_source_urls, deduplicate_xtream_cache,
    normalize_xtream_content_added_epochs, reconcile_playlist_payload_table,
};
use self::upgrades_schema::{ensure_durable_favorites, ensure_playlists_payload_last};
use self::upgrades_tables::{
    cleanup_legacy_tmdb_search_cache, drop_epg_programme_fts,
    ensure_download_archive_finalizations_schema, ensure_downloads_catchup_schema,
    ensure_downloads_pause_resume_schema, ensure_recordings_dvr_schema,
    widen_tmdb_metadata_media_type_check,
};

pub fn create_tables(conn: &Connection) -> DbResult<()> {
    for stmt in create_table_statements() {
        conn.execute_batch(&stmt).map_err(map_sqlite_err)?;
    }
    Ok(())
}

fn run_migration_statements(conn: &Connection, statements: &[&str]) -> DbResult<()> {
    for stmt in statements {
        if let Err(err) = conn.execute_batch(stmt) {
            if is_duplicate_column_error(&err) {
                continue;
            }
            return Err(map_sqlite_err(err));
        }
    }
    Ok(())
}

pub fn run_migrations(conn: &mut Connection) -> DbResult<()> {
    create_tables(conn)?;
    drop_epg_programme_fts(conn)?;
    widen_tmdb_metadata_media_type_check(conn)?;
    cleanup_legacy_tmdb_search_cache(conn)?;
    ensure_downloads_pause_resume_schema(conn)?;
    run_migration_statements(conn, COLUMN_MIGRATION_STATEMENTS)?;
    ensure_playlists_payload_last(conn)?;
    ensure_downloads_catchup_schema(conn)?;
    ensure_download_archive_finalizations_schema(conn)?;
    ensure_recordings_dvr_schema(conn)?;
    prepare_content_title_fts(conn, None)?;
    ensure_durable_favorites(conn)?;
    deduplicate_xtream_cache(conn)?;
    normalize_xtream_content_added_epochs(conn)?;
    run_migration_statements(conn, INDEX_MIGRATION_STATEMENTS)?;
    backfill_epg_program_source_urls(conn)?;
    reconcile_playlist_payload_table(conn)?;
    prepare_small_epg_start_search_index(conn)?;
    Ok(())
}
