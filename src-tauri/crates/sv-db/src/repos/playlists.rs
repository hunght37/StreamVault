use rusqlite::{params, Connection, OptionalExtension};
use sv_core::{AppError, Playlist, PlaylistType};

use crate::error::{map_sqlite_err, DbResult};
use crate::repos::playlist_codec::{
    build_playlist_payload_json, is_external_m3u_type, merge_external_payload_metadata,
    opt_json_string, playlist_type_str, row_to_playlist,
};
use crate::writer::{OperationContext, BATCH_SIZE};

pub fn upsert_playlist(conn: &mut Connection, playlist: &Playlist) -> DbResult<()> {
    if playlist.id.trim().is_empty() {
        return Err(AppError::validation("Playlist id must not be empty"));
    }
    let pt = playlist.playlist_type.unwrap_or(PlaylistType::M3uText);
    let pt_str = playlist_type_str(pt);
    let is_external = is_external_m3u_type(pt);
    let is_metadata_only_external =
        is_external && playlist.items.is_none() && playlist.source_raw_m3u.is_none();
    let payload_json = build_playlist_payload_json(playlist)?;
    let inline_payload = if is_external { None } else { payload_json.clone() };

    let epg_urls = opt_json_string(&playlist.epg_urls)?;
    let detected_epg = opt_json_string(&playlist.detected_epg_urls)?;
    let manual_epg = opt_json_string(&playlist.manual_epg_urls)?;
    let disabled_epg = opt_json_string(&playlist.disabled_epg_urls)?;
    let favorites = opt_json_string(&playlist.favorites)?;
    let recently_viewed = opt_json_string(&playlist.recently_viewed)?;

    let tx = conn.transaction().map_err(map_sqlite_err)?;
    tx.execute(
        "INSERT INTO playlists (
            id, name, serverUrl, username, password, date_created, last_updated,
            type, userAgent, origin, referrer, filePath,
            epg_urls, detected_epg_urls, manual_epg_urls, disabled_epg_urls,
            auto_import_epg, autoRefresh, macAddress, url, portal_url,
            count, import_date, update_date, position, favorites, recently_viewed, last_usage, payload
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, COALESCE(NULLIF(?6, ''), datetime('now')), ?7,
            ?8, ?9, ?10, ?11, ?12,
            ?13, ?14, ?15, ?16,
            ?17, ?18, ?19, ?20, ?21,
            ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29
        )
        ON CONFLICT(id) DO UPDATE SET
            name = excluded.name,
            serverUrl = excluded.serverUrl,
            username = excluded.username,
            password = excluded.password,
            last_updated = excluded.last_updated,
            type = excluded.type,
            userAgent = excluded.userAgent,
            origin = excluded.origin,
            referrer = excluded.referrer,
            filePath = excluded.filePath,
            epg_urls = excluded.epg_urls,
            detected_epg_urls = excluded.detected_epg_urls,
            manual_epg_urls = excluded.manual_epg_urls,
            disabled_epg_urls = excluded.disabled_epg_urls,
            auto_import_epg = excluded.auto_import_epg,
            autoRefresh = excluded.autoRefresh,
            macAddress = excluded.macAddress,
            url = excluded.url,
            portal_url = excluded.portal_url,
            count = excluded.count,
            import_date = excluded.import_date,
            update_date = excluded.update_date,
            position = excluded.position,
            favorites = excluded.favorites,
            recently_viewed = excluded.recently_viewed,
            last_usage = excluded.last_usage,
            payload = excluded.payload",
        params![
            playlist.id,
            playlist.title,
            playlist.server_url,
            playlist.username,
            playlist.password,
            playlist.import_date,
            playlist.last_usage,
            pt_str,
            playlist.user_agent,
            playlist.origin,
            playlist.referrer,
            playlist.file_path.as_ref().or(playlist.filename.as_ref()),
            epg_urls,
            detected_epg,
            manual_epg,
            disabled_epg,
            playlist.auto_import_epg.map(i64::from),
            i64::from(playlist.auto_refresh),
            playlist.mac_address,
            playlist.url,
            playlist.portal_url,
            playlist.count,
            if playlist.import_date.is_empty() { None } else { Some(&playlist.import_date) },
            playlist.update_date,
            playlist.position,
            favorites,
            recently_viewed,
            if playlist.last_usage.is_empty() { None } else { Some(&playlist.last_usage) },
            inline_payload,
        ],
    )
    .map_err(map_sqlite_err)?;

    if !is_external {
        tx.execute(
            "DELETE FROM playlist_payloads WHERE playlist_id = ?1",
            [&playlist.id],
        )
        .map_err(map_sqlite_err)?;
    } else if is_metadata_only_external {
        let existing_payload: Option<String> = tx
            .query_row(
                "SELECT payload FROM playlist_payloads WHERE playlist_id = ?1",
                [&playlist.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sqlite_err)?;
        if let Some(raw_existing) = existing_payload {
            if let Some(merged) = merge_external_payload_metadata(&raw_existing, playlist)? {
                tx.execute(
                    "UPDATE playlist_payloads SET payload = ?2 WHERE playlist_id = ?1",
                    params![playlist.id, merged],
                )
                .map_err(map_sqlite_err)?;
            }
        } else if let Some(ext_payload) = payload_json {
            tx.execute(
                "INSERT INTO playlist_payloads (playlist_id, payload)
                 VALUES (?1, ?2)
                 ON CONFLICT(playlist_id) DO UPDATE SET payload = excluded.payload",
                params![playlist.id, ext_payload],
            )
            .map_err(map_sqlite_err)?;
        }
    } else if let Some(ext_payload) = payload_json {
        tx.execute(
            "INSERT INTO playlist_payloads (playlist_id, payload)
             VALUES (?1, ?2)
             ON CONFLICT(playlist_id) DO UPDATE SET payload = excluded.payload",
            params![playlist.id, ext_payload],
        )
        .map_err(map_sqlite_err)?;
    }

    tx.commit().map_err(map_sqlite_err)
}

pub fn get_playlist(conn: &Connection, playlist_id: &str) -> DbResult<Option<Playlist>> {
    conn.query_row(
        "SELECT pl.*,
                COALESCE(pl.payload, pp.payload) AS effective_payload,
                m.meta AS document_meta
         FROM playlists pl
         LEFT JOIN playlist_payloads pp ON pp.playlist_id = pl.id
         LEFT JOIN playlist_document_meta m ON m.playlist_id = pl.id
         WHERE pl.id = ?1",
        [playlist_id],
        row_to_playlist,
    )
    .optional()
    .map_err(map_sqlite_err)
}

pub fn list_playlists(conn: &Connection) -> DbResult<Vec<Playlist>> {
    let mut stmt = conn
        .prepare(
            "SELECT pl.*,
                    pl.payload AS effective_payload,
                    m.meta AS document_meta
             FROM playlists pl
             LEFT JOIN playlist_document_meta m ON m.playlist_id = pl.id
             ORDER BY COALESCE(pl.position, 9223372036854775807), pl.date_created, pl.id",
        )
        .map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map([], row_to_playlist)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub fn save_m3u_document_meta(
    conn: &Connection,
    playlist_id: &str,
    meta_json: &str,
) -> DbResult<()> {
    conn.execute(
        "INSERT INTO playlist_document_meta (playlist_id, meta)
         VALUES (?1, ?2)
         ON CONFLICT(playlist_id) DO UPDATE SET meta = excluded.meta",
        [playlist_id, meta_json],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

/// Deletes a playlist and its catalog/user state in 5,000-row cancellable batches.
/// Intentionally preserves `downloads` and `recordings`.
pub fn delete_playlist(
    conn: &mut Connection,
    ctx: &mut OperationContext,
    playlist_id: &str,
) -> DbResult<()> {
    let total_content: u64 = conn
        .query_row(
            "SELECT COUNT(*) FROM content c
             INNER JOIN categories cat ON cat.id = c.category_id
             WHERE cat.playlist_id = ?1",
            [playlist_id],
            |r| r.get::<_, i64>(0),
        )
        .map_err(map_sqlite_err)?
        .max(0) as u64;

    let mut deleted_content: u64 = 0;
    loop {
        ctx.check_cancelled()?;
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        let changed = tx
            .execute(
                &format!(
                    "DELETE FROM content
                     WHERE id IN (
                         SELECT c.id FROM content c
                         INNER JOIN categories cat ON cat.id = c.category_id
                         WHERE cat.playlist_id = ?1
                         LIMIT {BATCH_SIZE}
                     )"
                ),
                [playlist_id],
            )
            .map_err(map_sqlite_err)?;
        tx.commit().map_err(map_sqlite_err)?;
        if changed == 0 {
            break;
        }
        deleted_content += changed as u64;
        ctx.report_progress("deleting-content", deleted_content, Some(total_content));
    }

    ctx.check_cancelled()?;
    let tx = conn.transaction().map_err(map_sqlite_err)?;
    let idx_range: Option<(i64, i64)> = tx
        .query_row(
            "SELECT first_rowid, last_rowid FROM m3u_search_index WHERE playlist_id = ?1",
            [playlist_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(map_sqlite_err)?;
    if let Some((first, last)) = idx_range {
        if first <= last {
            tx.execute(
                "DELETE FROM m3u_search_fts WHERE rowid BETWEEN ?1 AND ?2",
                [first, last],
            )
            .map_err(map_sqlite_err)?;
        }
        tx.execute(
            "DELETE FROM m3u_search_index WHERE playlist_id = ?1",
            [playlist_id],
        )
        .map_err(map_sqlite_err)?;
    }

    tx.execute("DELETE FROM categories WHERE playlist_id = ?1", [playlist_id])
        .map_err(map_sqlite_err)?;
    tx.execute("DELETE FROM favorites WHERE playlist_id = ?1", [playlist_id])
        .map_err(map_sqlite_err)?;
    tx.execute("DELETE FROM recently_viewed WHERE playlist_id = ?1", [playlist_id])
        .map_err(map_sqlite_err)?;
    tx.execute("DELETE FROM playback_positions WHERE playlist_id = ?1", [playlist_id])
        .map_err(map_sqlite_err)?;
    tx.execute("DELETE FROM vod_source_pins WHERE playlist_id = ?1", [playlist_id])
        .map_err(map_sqlite_err)?;
    tx.execute(
        "DELETE FROM playlist_document_meta WHERE playlist_id = ?1",
        [playlist_id],
    )
    .map_err(map_sqlite_err)?;
    tx.execute(
        "DELETE FROM playlist_payloads WHERE playlist_id = ?1",
        [playlist_id],
    )
    .map_err(map_sqlite_err)?;
    tx.execute("DELETE FROM playlists WHERE id = ?1", [playlist_id])
        .map_err(map_sqlite_err)?;
    tx.commit().map_err(map_sqlite_err)?;
    ctx.report_progress("deleting-playlist", 1, Some(1));
    Ok(())
}
