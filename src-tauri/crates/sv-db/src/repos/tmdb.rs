use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{map_sqlite_err, DbResult};
use crate::repos::types::{TmdbCacheEntry, TmdbCacheStats};

pub fn get_tmdb_metadata(
    conn: &Connection,
    media_type: &str,
    lookup_key: &str,
    language: &str,
) -> DbResult<Option<TmdbCacheEntry>> {
    conn.query_row(
        "SELECT media_type, lookup_key, language, tmdb_id, payload, fetched_at
         FROM tmdb_metadata
         WHERE media_type = ?1 AND lookup_key = ?2 AND language = ?3
         LIMIT 1",
        params![media_type, lookup_key, language],
        |r| {
            Ok(TmdbCacheEntry {
                media_type: r.get(0)?,
                lookup_key: r.get(1)?,
                language: r.get(2)?,
                tmdb_id: r.get(3)?,
                payload: r.get(4)?,
                fetched_at: r.get(5)?,
            })
        },
    )
    .optional()
    .map_err(map_sqlite_err)
}

pub fn set_tmdb_metadata(conn: &mut Connection, entry: &TmdbCacheEntry) -> DbResult<()> {
    conn.execute(
        "INSERT INTO tmdb_metadata (media_type, lookup_key, language, tmdb_id, payload, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         ON CONFLICT(media_type, lookup_key, language) DO UPDATE SET
            tmdb_id = excluded.tmdb_id,
            payload = excluded.payload,
            fetched_at = excluded.fetched_at",
        params![
            entry.media_type,
            entry.lookup_key,
            entry.language,
            entry.tmdb_id,
            entry.payload,
        ],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn get_tmdb_cache_stats(conn: &Connection) -> DbResult<TmdbCacheStats> {
    conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(LENGTH(CAST(payload AS BLOB))), 0)
         FROM tmdb_metadata",
        [],
        |r| {
            Ok(TmdbCacheStats {
                entries: r.get::<_, i64>(0)?.max(0) as u64,
                bytes: r.get::<_, i64>(1)?.max(0) as u64,
            })
        },
    )
    .map_err(map_sqlite_err)
}

pub fn clear_tmdb_metadata(conn: &mut Connection) -> DbResult<usize> {
    conn.execute("DELETE FROM tmdb_metadata", [])
        .map_err(map_sqlite_err)
}
