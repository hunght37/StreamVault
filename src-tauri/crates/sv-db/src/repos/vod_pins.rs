use rusqlite::{params, Connection, OptionalExtension};
use sv_core::VodAlternativeSource;

use crate::error::{map_sqlite_err, DbResult};
use crate::repos::types::VodSourcePin;

pub fn get_vod_alternatives(
    conn: &Connection,
    title: &str,
    tmdb_id: Option<i64>,
    exclude_playlist_id: Option<&str>,
    parental_lock_active: bool,
) -> DbResult<Vec<VodAlternativeSource>> {
    let lock_clause = if parental_lock_active {
        "AND COALESCE(cat.locked, 0) = 0"
    } else {
        ""
    };
    let excl_with_tmdb = if exclude_playlist_id.is_some() {
        "AND p.id <> ?3"
    } else {
        ""
    };
    let excl_no_tmdb = if exclude_playlist_id.is_some() {
        "AND p.id <> ?2"
    } else {
        ""
    };
    let sql = if tmdb_id.is_some() {
        format!(
            "SELECT p.id AS playlist_id, p.name AS playlist_title, c.id AS content_id,
                    c.xtream_id, c.title, c.direct_source
             FROM content c
             INNER JOIN categories cat ON cat.id = c.category_id
             INNER JOIN playlists p ON p.id = cat.playlist_id
             WHERE c.type = 'movie'
               AND COALESCE(cat.hidden, 0) = 0
               {lock_clause}
               AND (c.tmdb_id = ?1 OR LOWER(c.title) = LOWER(?2))
               {excl_with_tmdb}
             LIMIT 50"
        )
    } else {
        format!(
            "SELECT p.id AS playlist_id, p.name AS playlist_title, c.id AS content_id,
                    c.xtream_id, c.title, c.direct_source
             FROM content c
             INNER JOIN categories cat ON cat.id = c.category_id
             INNER JOIN playlists p ON p.id = cat.playlist_id
             WHERE c.type = 'movie'
               AND COALESCE(cat.hidden, 0) = 0
               {lock_clause}
               AND LOWER(c.title) = LOWER(?1)
               {excl_no_tmdb}
             LIMIT 50"
        )
    };

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let map_row = |r: &rusqlite::Row<'_>| {
        Ok(VodAlternativeSource {
            playlist_id: r.get("playlist_id")?,
            playlist_title: r.get("playlist_title")?,
            content_id: r.get("content_id")?,
            xtream_id: r.get("xtream_id")?,
            title: r.get("title")?,
            stream_url: r.get("direct_source")?,
        })
    };

    let rows = match (tmdb_id, exclude_playlist_id) {
        (Some(tid), Some(ex)) => stmt
            .query_map(params![tid, title, ex], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?,
        (Some(tid), None) => stmt
            .query_map(params![tid, title], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?,
        (None, Some(ex)) => stmt
            .query_map(params![title, ex], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?,
        (None, None) => stmt
            .query_map(params![title], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?,
    };
    Ok(rows)
}

pub fn get_vod_source_pin(
    conn: &Connection,
    match_keys: &[&str],
) -> DbResult<Option<VodSourcePin>> {
    for &key in match_keys.iter().take(8) {
        if key.is_empty() {
            continue;
        }
        let pin = conn
            .query_row(
                "SELECT match_key, playlist_id, content_id, portal_type, updated_at
                 FROM vod_source_pins WHERE match_key = ?1",
                [key],
                |r| {
                    Ok(VodSourcePin {
                        match_key: r.get(0)?,
                        playlist_id: r.get(1)?,
                        content_id: r.get(2)?,
                        portal_type: r.get(3)?,
                        updated_at: r.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(map_sqlite_err)?;
        if pin.is_some() {
            return Ok(pin);
        }
    }
    Ok(None)
}

pub fn pin_vod_source(conn: &mut Connection, pin: &VodSourcePin) -> DbResult<()> {
    conn.execute(
        "INSERT INTO vod_source_pins (match_key, playlist_id, content_id, portal_type, updated_at)
         VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         ON CONFLICT(match_key) DO UPDATE SET
            playlist_id = excluded.playlist_id,
            content_id = excluded.content_id,
            portal_type = excluded.portal_type,
            updated_at = excluded.updated_at",
        params![pin.match_key, pin.playlist_id, pin.content_id, pin.portal_type],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn clear_vod_source_pin(conn: &mut Connection, match_keys: &[&str]) -> DbResult<()> {
    for &key in match_keys.iter().take(8) {
        if !key.is_empty() {
            conn.execute("DELETE FROM vod_source_pins WHERE match_key = ?1", [key])
                .map_err(map_sqlite_err)?;
        }
    }
    Ok(())
}
