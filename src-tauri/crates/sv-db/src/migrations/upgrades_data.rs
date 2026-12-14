use rusqlite::{Connection, OptionalExtension};

use crate::error::{map_sqlite_err, DbResult};

const XTREAM_ADDED_EPOCH_MILLISECONDS_THRESHOLD: i64 = 10_000_000_000;
const XTREAM_ADDED_EPOCH_SECONDS_MIGRATION_KEY: &str =
    "migration:xtream-content-added-epoch-seconds:v1";
const EPG_PROGRAM_SOURCE_URL_BACKFILL_MIGRATION_KEY: &str =
    "migration:epg-program-source-url-backfill:v1";
const EPG_PROGRAM_SOURCE_URL_BACKFILL_BATCH_SIZE: usize = 50_000;

fn xtream_cache_unique_indexes_exist(conn: &Connection) -> DbResult<bool> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master
             WHERE type = 'index'
               AND name IN ('categories_playlist_type_xtream_unique', 'content_category_type_xtream_unique')",
            [],
            |r| r.get(0),
        )
        .map_err(map_sqlite_err)?;
    Ok(count == 2)
}

pub fn deduplicate_xtream_cache(conn: &mut Connection) -> DbResult<()> {
    if xtream_cache_unique_indexes_exist(conn)? {
        return Ok(());
    }

    let tx = conn.transaction().map_err(map_sqlite_err)?;

    let dup_categories: Vec<(String, String, i64)> = {
        let mut stmt = tx
            .prepare(
                "SELECT playlist_id, type, xtream_id
                 FROM categories
                 GROUP BY playlist_id, type, xtream_id
                 HAVING COUNT(*) > 1",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?;
        rows
    };

    for (playlist_id, cat_type, xtream_id) in dup_categories {
        let candidates: Vec<i64> = {
            let mut stmt = tx
                .prepare(
                    "SELECT categories.id
                     FROM categories
                     LEFT JOIN content ON content.category_id = categories.id
                     WHERE categories.playlist_id = ?1
                       AND categories.type = ?2
                       AND categories.xtream_id = ?3
                     GROUP BY categories.id, categories.hidden
                     ORDER BY COUNT(content.id) DESC, COALESCE(categories.hidden, 0) ASC, categories.id ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(rusqlite::params![playlist_id, cat_type, xtream_id], |r| r.get(0))
                .map_err(map_sqlite_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sqlite_err)?;
            rows
        };
        if let Some(&canonical_id) = candidates.first() {
            for &dup_id in &candidates[1..] {
                tx.execute(
                    "UPDATE content SET category_id = ?1 WHERE category_id = ?2",
                    [canonical_id, dup_id],
                )
                .map_err(map_sqlite_err)?;
                tx.execute("DELETE FROM categories WHERE id = ?1", [dup_id])
                    .map_err(map_sqlite_err)?;
            }
        }
    }

    let dup_content: Vec<(i64, String, i64)> = {
        let mut stmt = tx
            .prepare(
                "SELECT category_id, type, xtream_id
                 FROM content
                 GROUP BY category_id, type, xtream_id
                 HAVING COUNT(*) > 1",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?;
        rows
    };

    for (category_id, item_type, xtream_id) in dup_content {
        let candidates: Vec<i64> = {
            let mut stmt = tx
                .prepare(
                    "SELECT id FROM content
                     WHERE category_id = ?1 AND type = ?2 AND xtream_id = ?3
                     ORDER BY id ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(rusqlite::params![category_id, item_type, xtream_id], |r| r.get(0))
                .map_err(map_sqlite_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sqlite_err)?;
            rows
        };
        if let Some(&canonical_id) = candidates.first() {
            for &dup_id in &candidates[1..] {
                tx.execute(
                    "UPDATE OR IGNORE favorites SET content_id = ?1 WHERE content_id = ?2",
                    [canonical_id, dup_id],
                )
                .map_err(map_sqlite_err)?;
                tx.execute("DELETE FROM favorites WHERE content_id = ?1", [dup_id])
                    .map_err(map_sqlite_err)?;
                tx.execute(
                    "INSERT INTO recently_viewed (content_id, playlist_id, viewed_at)
                     SELECT ?1, playlist_id, viewed_at
                     FROM recently_viewed
                     WHERE content_id = ?2
                     ON CONFLICT(content_id, playlist_id) DO UPDATE SET
                        viewed_at = CASE
                            WHEN excluded.viewed_at > recently_viewed.viewed_at THEN excluded.viewed_at
                            ELSE recently_viewed.viewed_at
                        END",
                    [canonical_id, dup_id],
                )
                .map_err(map_sqlite_err)?;
                tx.execute("DELETE FROM recently_viewed WHERE content_id = ?1", [dup_id])
                    .map_err(map_sqlite_err)?;
                tx.execute("DELETE FROM content WHERE id = ?1", [dup_id])
                    .map_err(map_sqlite_err)?;
            }
        }
    }

    tx.commit().map_err(map_sqlite_err)
}

pub fn normalize_xtream_content_added_epochs(conn: &mut Connection) -> DbResult<()> {
    let done: Option<String> = conn
        .query_row(
            "SELECT value FROM app_state WHERE key = ?1",
            [XTREAM_ADDED_EPOCH_SECONDS_MIGRATION_KEY],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_sqlite_err)?;
    if done.as_deref() == Some("done") {
        return Ok(());
    }

    let tx = conn.transaction().map_err(map_sqlite_err)?;
    tx.execute(
        "UPDATE content
         SET added = CAST(CAST(added AS INTEGER) / 1000 AS TEXT)
         WHERE added IS NOT NULL
           AND added <> ''
           AND added NOT GLOB '*[^0-9]*'
           AND CAST(added AS INTEGER) >= ?1
           AND CAST(added AS INTEGER) / 1000 < ?2",
        [
            XTREAM_ADDED_EPOCH_MILLISECONDS_THRESHOLD,
            XTREAM_ADDED_EPOCH_MILLISECONDS_THRESHOLD,
        ],
    )
    .map_err(map_sqlite_err)?;
    tx.execute(
        "INSERT INTO app_state (key, value, updated_at)
         VALUES (?1, 'done', datetime('now'))
         ON CONFLICT(key) DO UPDATE SET
            value = excluded.value,
            updated_at = excluded.updated_at",
        [XTREAM_ADDED_EPOCH_SECONDS_MIGRATION_KEY],
    )
    .map_err(map_sqlite_err)?;
    tx.commit().map_err(map_sqlite_err)
}

pub fn backfill_epg_program_source_urls(conn: &mut Connection) -> DbResult<()> {
    let done: Option<String> = conn
        .query_row(
            "SELECT value FROM app_state WHERE key = ?1",
            [EPG_PROGRAM_SOURCE_URL_BACKFILL_MIGRATION_KEY],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_sqlite_err)?;
    if done.as_deref() == Some("done") {
        return Ok(());
    }

    loop {
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        let changed = tx
            .execute(
                &format!(
                    "UPDATE epg_programs
                     SET source_url = (
                         SELECT epg_channels.source_url
                         FROM epg_channels
                         WHERE epg_channels.id = epg_programs.channel_id
                         LIMIT 1
                     )
                     WHERE id IN (
                         SELECT pending_programs.id
                         FROM epg_programs AS pending_programs
                         JOIN epg_channels ON epg_channels.id = pending_programs.channel_id
                         WHERE pending_programs.source_url IS NULL
                           AND epg_channels.source_url IS NOT NULL
                           AND epg_channels.source_url <> ''
                         LIMIT {EPG_PROGRAM_SOURCE_URL_BACKFILL_BATCH_SIZE}
                     )"
                ),
                [],
            )
            .map_err(map_sqlite_err)?;
        tx.commit().map_err(map_sqlite_err)?;
        if changed < EPG_PROGRAM_SOURCE_URL_BACKFILL_BATCH_SIZE {
            break;
        }
    }

    let tx = conn.transaction().map_err(map_sqlite_err)?;
    tx.execute(
        "INSERT INTO app_state (key, value, updated_at)
         VALUES (?1, 'done', datetime('now'))
         ON CONFLICT(key) DO UPDATE SET
            value = excluded.value,
            updated_at = excluded.updated_at",
        [EPG_PROGRAM_SOURCE_URL_BACKFILL_MIGRATION_KEY],
    )
    .map_err(map_sqlite_err)?;
    tx.commit().map_err(map_sqlite_err)
}

pub fn reconcile_playlist_payload_table(conn: &mut Connection) -> DbResult<bool> {
    let pending: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM playlists
             WHERE type IN ('m3u-file', 'm3u-text', 'm3u-url') AND payload IS NOT NULL
             LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_sqlite_err)?;
    if pending.is_none() {
        return Ok(false);
    }

    let tx = conn.transaction().map_err(map_sqlite_err)?;
    tx.execute(
        "DELETE FROM playlist_document_meta
         WHERE playlist_id IN (SELECT id FROM playlists WHERE payload IS NOT NULL)",
        [],
    )
    .map_err(map_sqlite_err)?;
    tx.execute(
        "INSERT INTO playlist_payloads (playlist_id, payload)
         SELECT id, payload FROM playlists
         WHERE type IN ('m3u-file', 'm3u-text', 'm3u-url') AND payload IS NOT NULL
         ON CONFLICT(playlist_id) DO UPDATE SET payload = excluded.payload",
        [],
    )
    .map_err(map_sqlite_err)?;
    tx.execute(
        "UPDATE playlists SET payload = NULL
         WHERE type IN ('m3u-file', 'm3u-text', 'm3u-url') AND payload IS NOT NULL",
        [],
    )
    .map_err(map_sqlite_err)?;
    tx.commit().map_err(map_sqlite_err)?;
    Ok(true)
}
