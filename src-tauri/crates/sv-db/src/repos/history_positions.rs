use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{map_sqlite_err, DbResult};
use crate::migrations::tables::RECENTLY_VIEWED_CHRONOLOGY;
use crate::repos::types::{
    ContinueWatchingItem, PlaybackPositionInput, PlaybackPositionRow, RecentlyViewedRow,
};

pub fn record_recently_viewed(
    conn: &mut Connection,
    content_id: i64,
    playlist_id: &str,
) -> DbResult<()> {
    conn.execute(
        "INSERT INTO recently_viewed (content_id, playlist_id, viewed_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         ON CONFLICT(content_id, playlist_id) DO UPDATE SET
            viewed_at = excluded.viewed_at",
        params![content_id, playlist_id],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn list_recently_viewed(
    conn: &Connection,
    playlist_id: Option<&str>,
    parental_lock_active: bool,
    limit: usize,
) -> DbResult<Vec<RecentlyViewedRow>> {
    let lock_clause = if parental_lock_active {
        "AND COALESCE(cat.locked, 0) = 0"
    } else {
        ""
    };
    let pl_clause = if playlist_id.is_some() {
        "AND rv.playlist_id = ?1"
    } else {
        ""
    };
    let limit_idx = if playlist_id.is_some() { 2 } else { 1 };
    let sql = format!(
        "SELECT c.id, c.category_id, c.title, c.rating, c.added, c.poster_url,
                c.backdrop_url, c.tmdb_id, c.release_year, c.original_title,
                c.xtream_id, c.type, c.tv_archive, c.tv_archive_duration,
                cat.playlist_id, p.name AS playlist_name, rv.viewed_at
         FROM recently_viewed rv
         INNER JOIN content c ON c.id = rv.content_id
         INNER JOIN categories cat ON cat.id = c.category_id
         INNER JOIN playlists p ON p.id = cat.playlist_id
         WHERE 1 = 1
           {pl_clause}
           {lock_clause}
         ORDER BY {RECENTLY_VIEWED_CHRONOLOGY} DESC
         LIMIT ?{limit_idx}"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let map_row = |r: &rusqlite::Row<'_>| {
        Ok(RecentlyViewedRow {
            id: r.get("id")?,
            category_id: r.get("category_id")?,
            playlist_id: r.get("playlist_id")?,
            playlist_name: r.get("playlist_name")?,
            xtream_id: r.get("xtream_id")?,
            content_type: r.get("type")?,
            title: r.get("title")?,
            rating: r.get("rating")?,
            added: r.get("added")?,
            poster_url: r.get("poster_url")?,
            backdrop_url: r.get("backdrop_url")?,
            tmdb_id: r.get("tmdb_id")?,
            release_year: r.get("release_year")?,
            original_title: r.get("original_title")?,
            tv_archive: r.get("tv_archive")?,
            tv_archive_duration: r.get("tv_archive_duration")?,
            viewed_at: r.get("viewed_at")?,
        })
    };

    let lim = limit.clamp(1, 200) as i64;
    let rows = if let Some(pid) = playlist_id {
        stmt.query_map(params![pid, lim], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?
    } else {
        stmt.query_map(params![lim], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?
    };
    Ok(rows)
}

pub fn clear_recently_viewed(conn: &mut Connection, playlist_id: Option<&str>) -> DbResult<()> {
    if let Some(pid) = playlist_id {
        conn.execute("DELETE FROM recently_viewed WHERE playlist_id = ?1", [pid])
            .map_err(map_sqlite_err)?;
    } else {
        conn.execute("DELETE FROM recently_viewed", [])
            .map_err(map_sqlite_err)?;
    }
    Ok(())
}

pub fn save_playback_position(
    conn: &mut Connection,
    playlist_id: &str,
    input: &PlaybackPositionInput,
) -> DbResult<()> {
    conn.execute(
        "INSERT INTO playback_positions (
            playlist_id, content_xtream_id, content_type, series_xtream_id,
            season_number, episode_number, position_seconds, duration_seconds, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         ON CONFLICT(content_xtream_id, playlist_id, content_type) DO UPDATE SET
            series_xtream_id = excluded.series_xtream_id,
            season_number = excluded.season_number,
            episode_number = excluded.episode_number,
            position_seconds = excluded.position_seconds,
            duration_seconds = excluded.duration_seconds,
            updated_at = excluded.updated_at",
        params![
            playlist_id,
            input.content_xtream_id,
            input.content_type,
            input.series_xtream_id,
            input.season_number,
            input.episode_number,
            input.position_seconds,
            input.duration_seconds,
        ],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn get_playback_position(
    conn: &Connection,
    playlist_id: &str,
    content_xtream_id: i64,
    content_type: &str,
) -> DbResult<Option<PlaybackPositionRow>> {
    conn.query_row(
        "SELECT id, playlist_id, content_xtream_id, content_type, series_xtream_id,
                season_number, episode_number, position_seconds, duration_seconds, updated_at
         FROM playback_positions
         WHERE playlist_id = ?1 AND content_xtream_id = ?2 AND content_type = ?3",
        params![playlist_id, content_xtream_id, content_type],
        |r| {
            Ok(PlaybackPositionRow {
                id: r.get(0)?,
                playlist_id: r.get(1)?,
                content_xtream_id: r.get(2)?,
                content_type: r.get(3)?,
                series_xtream_id: r.get(4)?,
                season_number: r.get(5)?,
                episode_number: r.get(6)?,
                position_seconds: r.get(7)?,
                duration_seconds: r.get(8)?,
                updated_at: r.get(9)?,
            })
        },
    )
    .optional()
    .map_err(map_sqlite_err)
}

pub fn clear_playback_position(
    conn: &mut Connection,
    playlist_id: &str,
    content_xtream_id: i64,
    content_type: &str,
) -> DbResult<()> {
    conn.execute(
        "DELETE FROM playback_positions
         WHERE playlist_id = ?1 AND content_xtream_id = ?2 AND content_type = ?3",
        params![playlist_id, content_xtream_id, content_type],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn list_continue_watching(
    conn: &Connection,
    playlist_id: Option<&str>,
    parental_lock_active: bool,
    limit: usize,
) -> DbResult<Vec<ContinueWatchingItem>> {
    let lock_join = if parental_lock_active {
        "AND COALESCE(owner.locked, 0) = 0"
    } else {
        ""
    };
    let lock_where = if parental_lock_active {
        "AND COALESCE(cat.locked, 1) = 0"
    } else {
        ""
    };
    let pl_where = if playlist_id.is_some() {
        "AND pp.playlist_id = ?1"
    } else {
        ""
    };
    let limit_idx = if playlist_id.is_some() { 2 } else { 1 };

    let sql = format!(
        "SELECT pp.id, pp.playlist_id, pp.content_xtream_id, pp.content_type,
                pp.series_xtream_id, pp.season_number, pp.episode_number,
                pp.position_seconds, pp.duration_seconds, pp.updated_at,
                p.name AS playlist_name,
                c.id AS content_id, c.title, c.poster_url, c.backdrop_url, c.category_id
         FROM playback_positions pp
         INNER JOIN playlists p ON p.id = pp.playlist_id
         LEFT JOIN content c ON c.id = (
             SELECT cand.id FROM content cand
             INNER JOIN categories owner ON owner.id = cand.category_id
             WHERE owner.playlist_id = pp.playlist_id
               {lock_join}
               AND (
                   (pp.content_type = 'vod' AND cand.type = 'movie' AND cand.xtream_id = pp.content_xtream_id)
                   OR (pp.content_type = 'episode' AND cand.type = 'series' AND cand.xtream_id = pp.series_xtream_id)
               )
             ORDER BY cand.id LIMIT 1
         )
         LEFT JOIN categories cat ON cat.id = c.category_id
         WHERE pp.position_seconds > 0
           {pl_where}
           {lock_where}
         ORDER BY pp.updated_at DESC
         LIMIT ?{limit_idx}"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let map_row = |r: &rusqlite::Row<'_>| {
        Ok(ContinueWatchingItem {
            position: PlaybackPositionRow {
                id: r.get("id")?,
                playlist_id: r.get("playlist_id")?,
                content_xtream_id: r.get("content_xtream_id")?,
                content_type: r.get("content_type")?,
                series_xtream_id: r.get("series_xtream_id")?,
                season_number: r.get("season_number")?,
                episode_number: r.get("episode_number")?,
                position_seconds: r.get("position_seconds")?,
                duration_seconds: r.get("duration_seconds")?,
                updated_at: r.get("updated_at")?,
            },
            playlist_name: r.get("playlist_name")?,
            content_id: r.get("content_id")?,
            title: r.get("title")?,
            poster_url: r.get("poster_url")?,
            backdrop_url: r.get("backdrop_url")?,
            category_id: r.get("category_id")?,
        })
    };

    let lim = limit.clamp(1, 200) as i64;
    let rows = if let Some(pid) = playlist_id {
        stmt.query_map(params![pid, lim], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?
    } else {
        stmt.query_map(params![lim], map_row)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?
    };
    Ok(rows)
}
