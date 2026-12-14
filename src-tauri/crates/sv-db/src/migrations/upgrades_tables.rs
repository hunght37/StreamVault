use rusqlite::{Connection, OptionalExtension};

use crate::error::{map_sqlite_err, DbResult};
use crate::migrations::tables::{
    download_archive_finalizations_table_sql, DOWNLOADS_CATCHUP_INDEX_SQL,
    DOWNLOADS_INDEX_STATEMENTS, DOWNLOADS_TABLE_SQL, DOWNLOAD_ARCHIVE_FINALIZATIONS_SQL,
    RECORDINGS_INDEX_STATEMENTS, RECORDINGS_TABLE_SQL, TMDB_METADATA_INDEX_SQL,
    TMDB_METADATA_TABLE_SQL,
};
use crate::migrations::upgrades_schema::table_sql_opt;

pub fn drop_epg_programme_fts(conn: &mut Connection) -> DbResult<()> {
    let mut stmt = conn
        .prepare(
            "SELECT type, name FROM sqlite_master
             WHERE (type = 'table' AND name = 'epg_programs_fts')
                OR (type = 'trigger' AND name IN ('epg_programs_ai', 'epg_programs_ad', 'epg_programs_au'))",
        )
        .map_err(map_sqlite_err)?;
    let rows: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(map_sqlite_err)?
        .collect::<Result<_, _>>()
        .map_err(map_sqlite_err)?;
    drop(stmt);
    if rows.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction().map_err(map_sqlite_err)?;
    for (kind, name) in &rows {
        if kind == "trigger" {
            tx.execute_batch(&format!("DROP TRIGGER IF EXISTS {name};"))
                .map_err(map_sqlite_err)?;
        }
    }
    tx.execute_batch("DROP TABLE IF EXISTS epg_programs_fts;")
        .map_err(map_sqlite_err)?;
    tx.commit().map_err(map_sqlite_err)
}

pub fn widen_tmdb_metadata_media_type_check(conn: &mut Connection) -> DbResult<()> {
    let Some(sql) = table_sql_opt(conn, "tmdb_metadata")? else {
        return Ok(());
    };
    if sql.contains("'person'") {
        return Ok(());
    }
    let tx = conn.transaction().map_err(map_sqlite_err)?;
    tx.execute_batch(&format!(
        "DROP TABLE IF EXISTS tmdb_metadata;
         {TMDB_METADATA_TABLE_SQL};
         {TMDB_METADATA_INDEX_SQL};"
    ))
    .map_err(map_sqlite_err)?;
    tx.commit().map_err(map_sqlite_err)
}

const LEGACY_TMDB_CLEANUPS: &[(&str, &str)] = &[
    (
        "migration:tmdb-search-lookup-v2-cache-cleanup:v1",
        "lookup_key LIKE 'title:%|year:%' AND lookup_key NOT LIKE 'title:%|year:%|v%'",
    ),
    (
        "migration:tmdb-search-lookup-v3-cache-cleanup:v1",
        "lookup_key LIKE 'title:%|year:%|v2'",
    ),
    (
        "migration:tmdb-search-lookup-v4-cache-cleanup:v1",
        "lookup_key LIKE 'title:%|year:%|v3'",
    ),
];

pub fn cleanup_legacy_tmdb_search_cache(conn: &mut Connection) -> DbResult<()> {
    for &(key, predicate) in LEGACY_TMDB_CLEANUPS {
        let done: Option<String> = conn
            .query_row("SELECT value FROM app_state WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .map_err(map_sqlite_err)?;
        if done.as_deref() == Some("done") {
            continue;
        }
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        tx.execute(&format!("DELETE FROM tmdb_metadata WHERE {predicate}"), [])
            .map_err(map_sqlite_err)?;
        tx.execute(
            "INSERT INTO app_state (key, value, updated_at)
             VALUES (?1, 'done', datetime('now'))
             ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at = excluded.updated_at",
            [key],
        )
        .map_err(map_sqlite_err)?;
        tx.commit().map_err(map_sqlite_err)?;
    }
    Ok(())
}

pub fn ensure_downloads_pause_resume_schema(conn: &mut Connection) -> DbResult<()> {
    let Some(sql) = table_sql_opt(conn, "downloads")? else {
        return Ok(());
    };
    let has_paused = sql.contains("'paused'");
    let has_headers = sql.contains("request_headers");
    let has_playlist_fk = sql.to_ascii_uppercase().contains("REFERENCES PLAYLISTS")
        || sql.to_ascii_uppercase().contains("REFERENCES \"PLAYLISTS\"")
        || sql.to_ascii_uppercase().contains("REFERENCES `PLAYLISTS`");
    if has_paused && has_headers && !has_playlist_fk {
        return Ok(());
    }

    let sel_headers = if has_headers { "request_headers" } else { "NULL AS request_headers" };
    let sel_meta = if sql.contains("metadata_snapshot") {
        "metadata_snapshot"
    } else {
        "NULL AS metadata_snapshot"
    };
    let sel_val = if sql.contains("resume_validator") {
        "resume_validator"
    } else {
        "NULL AS resume_validator"
    };
    let sel_scope = if sql.contains("episode_identity_scope") {
        "episode_identity_scope"
    } else {
        "NULL AS episode_identity_scope"
    };

    let fk_on: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap_or(1);
    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(map_sqlite_err)?;

    let res = (|| -> DbResult<()> {
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        tx.execute_batch(
            "DROP INDEX IF EXISTS downloads_xtream_playlist_unique;
             DROP INDEX IF EXISTS downloads_playlist_idx;
             DROP INDEX IF EXISTS downloads_status_idx;
             ALTER TABLE downloads RENAME TO downloads_pause_resume_legacy;",
        )
        .map_err(map_sqlite_err)?;
        tx.execute_batch(DOWNLOADS_TABLE_SQL).map_err(map_sqlite_err)?;
        tx.execute_batch(&format!(
            "INSERT INTO downloads (
                id, playlist_id, xtream_id, content_type, series_xtream_id,
                season_number, episode_number, episode_identity_scope, title, url,
                file_name, file_path, poster_url, request_headers, resume_validator,
                metadata_snapshot, status, bytes_downloaded, total_bytes, error_message,
                created_at, updated_at
            )
            SELECT
                id, playlist_id, xtream_id, content_type, series_xtream_id,
                season_number, episode_number, {sel_scope}, title, url,
                file_name, file_path, poster_url, {sel_headers}, {sel_val},
                {sel_meta}, status, bytes_downloaded, total_bytes, error_message,
                created_at, updated_at
            FROM downloads_pause_resume_legacy;
            DROP TABLE downloads_pause_resume_legacy;"
        ))
        .map_err(map_sqlite_err)?;
        for idx in DOWNLOADS_INDEX_STATEMENTS {
            tx.execute_batch(idx).map_err(map_sqlite_err)?;
        }
        tx.commit().map_err(map_sqlite_err)
    })();

    let _ = conn.execute_batch(&format!(
        "PRAGMA foreign_keys = {};",
        if fk_on != 0 { "ON" } else { "OFF" }
    ));
    res
}

pub fn ensure_downloads_catchup_schema(conn: &mut Connection) -> DbResult<()> {
    let Some(sql) = table_sql_opt(conn, "downloads")? else {
        return Ok(());
    };
    if sql.contains("'catchup'") {
        conn.execute_batch(DOWNLOADS_CATCHUP_INDEX_SQL)
            .map_err(map_sqlite_err)?;
        return ensure_download_archive_finalizations_schema(conn);
    }

    let cols = "id, playlist_id, xtream_id, content_type, series_xtream_id, season_number, \
        episode_number, episode_identity_scope, title, url, file_name, file_path, poster_url, \
        request_headers, resume_validator, metadata_snapshot, status, bytes_downloaded, \
        total_bytes, error_message, created_at, updated_at";

    let fk_on: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap_or(1);
    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(map_sqlite_err)?;

    let res = (|| -> DbResult<()> {
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        tx.execute_batch(
            "DROP INDEX IF EXISTS downloads_xtream_playlist_unique;
             DROP INDEX IF EXISTS downloads_playlist_idx;
             DROP INDEX IF EXISTS downloads_status_idx;
             ALTER TABLE downloads RENAME TO downloads_catchup_legacy;",
        )
        .map_err(map_sqlite_err)?;
        tx.execute_batch(DOWNLOADS_TABLE_SQL).map_err(map_sqlite_err)?;
        tx.execute_batch(&format!(
            "INSERT INTO downloads ({cols}) SELECT {cols} FROM downloads_catchup_legacy;
             DROP TABLE downloads_catchup_legacy;"
        ))
        .map_err(map_sqlite_err)?;
        for idx in DOWNLOADS_INDEX_STATEMENTS {
            tx.execute_batch(idx).map_err(map_sqlite_err)?;
        }
        tx.execute_batch(DOWNLOADS_CATCHUP_INDEX_SQL)
            .map_err(map_sqlite_err)?;
        tx.commit().map_err(map_sqlite_err)
    })();

    let _ = conn.execute_batch(&format!(
        "PRAGMA foreign_keys = {};",
        if fk_on != 0 { "ON" } else { "OFF" }
    ));
    res?;
    ensure_download_archive_finalizations_schema(conn)
}

pub fn ensure_download_archive_finalizations_schema(conn: &mut Connection) -> DbResult<()> {
    if table_sql_opt(conn, "downloads")?.is_none() {
        return Ok(());
    }
    let Some(existing_sql) = table_sql_opt(conn, "download_archive_finalizations")? else {
        conn.execute_batch(DOWNLOAD_ARCHIVE_FINALIZATIONS_SQL)
            .map_err(map_sqlite_err)?;
        return Ok(());
    };

    let mut fk_stmt = conn
        .prepare("PRAGMA foreign_key_list('download_archive_finalizations')")
        .map_err(map_sqlite_err)?;
    let fk_tables: Vec<String> = fk_stmt
        .query_map([], |r| r.get::<_, String>(2))
        .map_err(map_sqlite_err)?
        .collect::<Result<_, _>>()
        .map_err(map_sqlite_err)?;
    drop(fk_stmt);

    let fk_ok = fk_tables.len() == 1
        && fk_tables[0] == "downloads"
        && !existing_sql.contains("_legacy");
    if fk_ok {
        return Ok(());
    }

    let fk_on: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap_or(1);
    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(map_sqlite_err)?;

    let res = (|| -> DbResult<()> {
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        tx.execute_batch(&format!(
            "DROP TABLE IF EXISTS download_archive_finalizations_rebuild;
             {};
             INSERT INTO download_archive_finalizations_rebuild (download_id, proof)
             SELECT f.download_id, f.proof
             FROM download_archive_finalizations f
             INNER JOIN downloads d ON d.id = f.download_id;
             DROP TABLE download_archive_finalizations;
             ALTER TABLE download_archive_finalizations_rebuild RENAME TO download_archive_finalizations;",
            download_archive_finalizations_table_sql("download_archive_finalizations_rebuild")
        ))
        .map_err(map_sqlite_err)?;
        tx.commit().map_err(map_sqlite_err)
    })();

    let _ = conn.execute_batch(&format!(
        "PRAGMA foreign_keys = {};",
        if fk_on != 0 { "ON" } else { "OFF" }
    ));
    res
}

pub fn ensure_recordings_dvr_schema(conn: &mut Connection) -> DbResult<()> {
    let Some(sql) = table_sql_opt(conn, "recordings")? else {
        return Ok(());
    };
    let required = [
        "'scheduled'",
        "recorder_kind",
        "stream_url",
        "request_headers",
        "dvr_source_json",
        "scheduled_start",
        "scheduled_stop",
        "recording_directory",
        "source_item_key",
    ];
    if required.iter().all(|tok| sql.contains(tok)) {
        for idx in RECORDINGS_INDEX_STATEMENTS {
            conn.execute_batch(idx).map_err(map_sqlite_err)?;
        }
        return Ok(());
    }

    let cols = "id, session_id, owner_pid, status, file_path, file_size_bytes, channel_name, \
        channel_logo_url, playlist_id, playlist_name, source_type, epg_channel_id, \
        program_title, program_description, program_start, program_stop, programs_json, \
        error_message, started_at, ended_at, created_at, updated_at";

    let tx = conn.transaction().map_err(map_sqlite_err)?;
    tx.execute_batch(
        "DROP INDEX IF EXISTS recordings_status_idx;
         DROP INDEX IF EXISTS recordings_file_path_idx;
         DROP INDEX IF EXISTS recordings_playlist_idx;
         DROP INDEX IF EXISTS recordings_scheduled_start_idx;
         ALTER TABLE recordings RENAME TO recordings_dvr_legacy;",
    )
    .map_err(map_sqlite_err)?;
    tx.execute_batch(RECORDINGS_TABLE_SQL).map_err(map_sqlite_err)?;
    tx.execute_batch(&format!(
        "INSERT INTO recordings ({cols}, recorder_kind)
         SELECT {cols}, 'mpv' FROM recordings_dvr_legacy;
         DROP TABLE recordings_dvr_legacy;"
    ))
    .map_err(map_sqlite_err)?;
    for idx in RECORDINGS_INDEX_STATEMENTS {
        tx.execute_batch(idx).map_err(map_sqlite_err)?;
    }
    tx.commit().map_err(map_sqlite_err)
}
