use rusqlite::{params, Connection, OptionalExtension};
use sv_core::AppError;

use crate::error::{map_sqlite_err, DbResult};
use crate::repos::types::{FavoriteReorderItem, FavoriteRow};

pub fn add_favorite(
    conn: &mut Connection,
    content_id: i64,
    playlist_id: &str,
) -> DbResult<bool> {
    let row = conn
        .query_row(
            "SELECT c.xtream_id, c.type, c.title, c.poster_url, c.backdrop_url,
                    c.tmdb_id, c.release_year, c.original_title
             FROM content c
             INNER JOIN categories cat ON cat.id = c.category_id
             WHERE c.id = ?1 AND cat.playlist_id = ?2",
            params![content_id, playlist_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                    r.get::<_, Option<i32>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                ))
            },
        )
        .optional()
        .map_err(map_sqlite_err)?;

    let Some((xtream_id, ctype, title, poster, backdrop, tmdb_id, year, orig_title)) = row else {
        return Err(AppError::not_found(
            "Favorite content does not belong to the playlist",
        ));
    };

    let inserted = conn
        .execute(
            "INSERT INTO favorites (
                content_id, playlist_id, xtream_id, type, title,
                poster_url, backdrop_url, tmdb_id, release_year, original_title
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(playlist_id, type, xtream_id) DO NOTHING",
            params![
                content_id,
                playlist_id,
                xtream_id,
                ctype,
                title,
                poster,
                backdrop,
                tmdb_id,
                year,
                orig_title,
            ],
        )
        .map_err(map_sqlite_err)?;
    Ok(inserted > 0)
}

pub fn remove_favorite(
    conn: &mut Connection,
    content_id: i64,
    playlist_id: &str,
) -> DbResult<bool> {
    let changed = conn
        .execute(
            "DELETE FROM favorites
             WHERE playlist_id = ?1
               AND (content_id = ?2 OR EXISTS (
                   SELECT 1 FROM content c
                   INNER JOIN categories cat ON cat.id = c.category_id
                   WHERE c.id = ?2 AND cat.playlist_id = favorites.playlist_id
                     AND c.type = favorites.type AND c.xtream_id = favorites.xtream_id
               ))",
            params![playlist_id, content_id],
        )
        .map_err(map_sqlite_err)?;
    Ok(changed > 0)
}

pub fn toggle_favorite(
    conn: &mut Connection,
    content_id: i64,
    playlist_id: &str,
) -> DbResult<bool> {
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM favorites
             WHERE playlist_id = ?1
               AND (content_id = ?2 OR EXISTS (
                   SELECT 1 FROM content c
                   INNER JOIN categories cat ON cat.id = c.category_id
                   WHERE c.id = ?2 AND cat.playlist_id = favorites.playlist_id
                     AND c.type = favorites.type AND c.xtream_id = favorites.xtream_id
               ))",
            params![playlist_id, content_id],
            |r| r.get(0),
        )
        .map_err(map_sqlite_err)?;

    if exists > 0 {
        remove_favorite(conn, content_id, playlist_id)?;
        Ok(false)
    } else {
        add_favorite(conn, content_id, playlist_id)?;
        Ok(true)
    }
}

pub fn list_favorites(
    conn: &Connection,
    playlist_id: Option<&str>,
    content_type: Option<&str>,
    include_locked: bool,
    parental_lock_active: bool,
    limit: usize,
) -> DbResult<Vec<FavoriteRow>> {
    let enforce_lock = !include_locked && parental_lock_active;
    let join_lock = if enforce_lock {
        "AND COALESCE(owner.locked, 0) = 0"
    } else {
        ""
    };
    let where_lock = if enforce_lock {
        "AND COALESCE(cat.locked, 1) = 0"
    } else {
        ""
    };
    let pl_filter = if playlist_id.is_some() {
        "AND f.playlist_id = ?1"
    } else {
        ""
    };
    let type_filter = match (playlist_id.is_some(), content_type.is_some()) {
        (true, true) => "AND f.type = ?2",
        (false, true) => "AND f.type = ?1",
        _ => "",
    };
    let limit_idx = match (playlist_id.is_some(), content_type.is_some()) {
        (true, true) => 3,
        (true, false) | (false, true) => 2,
        (false, false) => 1,
    };

    let sql = format!(
        "SELECT f.id AS favorite_id, c.id AS id, c.category_id, f.playlist_id,
                p.name AS playlist_name, f.xtream_id, f.type,
                COALESCE(NULLIF(TRIM(c.title), ''), f.title) AS title,
                COALESCE(NULLIF(TRIM(c.poster_url), ''), f.poster_url) AS poster_url,
                COALESCE(NULLIF(TRIM(c.backdrop_url), ''), f.backdrop_url) AS backdrop_url,
                COALESCE(c.tmdb_id, f.tmdb_id) AS tmdb_id,
                COALESCE(c.release_year, f.release_year) AS release_year,
                COALESCE(NULLIF(TRIM(c.original_title), ''), f.original_title) AS original_title,
                f.identity_conflict, f.added_at, COALESCE(f.position, 0) AS position,
                c.tv_archive, c.tv_archive_duration
         FROM favorites f
         INNER JOIN playlists p ON p.id = f.playlist_id
         LEFT JOIN content c ON c.id = (
             SELECT candidate.id FROM content candidate
             INNER JOIN categories owner ON owner.id = candidate.category_id
             WHERE candidate.xtream_id = f.xtream_id
               AND candidate.type = f.type
               AND owner.playlist_id = f.playlist_id
               {join_lock}
             ORDER BY candidate.id LIMIT 1
         )
         LEFT JOIN categories cat ON cat.id = c.category_id
         WHERE 1 = 1
           {pl_filter}
           {type_filter}
           {where_lock}
         ORDER BY COALESCE(f.position, 0) ASC, f.added_at DESC
         LIMIT ?{limit_idx}"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let map_row = |r: &rusqlite::Row<'_>| {
        Ok(FavoriteRow {
            favorite_id: r.get("favorite_id")?,
            id: r.get("id")?,
            category_id: r.get("category_id")?,
            playlist_id: r.get("playlist_id")?,
            playlist_name: r.get("playlist_name")?,
            xtream_id: r.get("xtream_id")?,
            content_type: r.get("type")?,
            title: r.get("title")?,
            poster_url: r.get("poster_url")?,
            backdrop_url: r.get("backdrop_url")?,
            tmdb_id: r.get("tmdb_id")?,
            release_year: r.get("release_year")?,
            original_title: r.get("original_title")?,
            identity_conflict: r.get::<_, i64>("identity_conflict")? != 0,
            added_at: r.get("added_at")?,
            position: r.get("position")?,
            tv_archive: r.get("tv_archive")?,
            tv_archive_duration: r.get("tv_archive_duration")?,
        })
    };

    let lim = limit.clamp(1, 500) as i64;
    let rows = match (playlist_id, content_type) {
        (Some(pid), Some(ct)) => stmt
            .query_map(params![pid, ct, lim], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?,
        (Some(pid), None) => stmt
            .query_map(params![pid, lim], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?,
        (None, Some(ct)) => stmt
            .query_map(params![ct, lim], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?,
        (None, None) => stmt
            .query_map(params![lim], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?,
    };
    Ok(rows)
}

pub fn reorder_favorites(conn: &mut Connection, updates: &[FavoriteReorderItem]) -> DbResult<()> {
    if updates.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction().map_err(map_sqlite_err)?;
    for item in updates {
        if let Some(fav_id) = item.favorite_id {
            tx.execute(
                "UPDATE favorites SET position = ?1 WHERE id = ?2 AND playlist_id = ?3",
                params![item.position, fav_id, item.playlist_id],
            )
            .map_err(map_sqlite_err)?;
        } else if let Some(cid) = item.content_id {
            tx.execute(
                "UPDATE favorites SET position = ?1
                 WHERE playlist_id = ?2
                   AND (content_id = ?3 OR EXISTS (
                       SELECT 1 FROM content c
                       INNER JOIN categories cat ON cat.id = c.category_id
                       WHERE c.id = ?3 AND cat.playlist_id = favorites.playlist_id
                         AND c.type = favorites.type AND c.xtream_id = favorites.xtream_id
                   ))",
                params![item.position, item.playlist_id, cid],
            )
            .map_err(map_sqlite_err)?;
        }
    }
    tx.commit().map_err(map_sqlite_err)
}
