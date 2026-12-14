use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use sv_core::fold_search_text;

use crate::error::{map_sqlite_err, DbResult};
use crate::migrations::tables::{
    M3U_SEARCH_INDEX_STATE_BUILDING, M3U_SEARCH_INDEX_STATE_READY, M3U_SEARCH_INDEX_STATE_STALE,
};
use crate::writer::BATCH_SIZE;

#[derive(Debug, Clone)]
pub(crate) struct M3uChannelEntry {
    pub id: String,
    pub url: String,
    pub name: String,
    pub tvg_name: String,
    pub tvg_logo: String,
    pub group_title: String,
    pub radio: String,
    pub raw: Value,
}

pub(crate) fn parse_m3u_channels_and_hidden(
    payload_str: &str,
    meta_str: Option<&str>,
) -> (Vec<M3uChannelEntry>, HashSet<String>) {
    let payload_val: Option<Value> = serde_json::from_str(payload_str).ok();
    let meta_val: Option<Value> = meta_str.and_then(|s| serde_json::from_str(s).ok());

    let hidden_source = meta_val
        .as_ref()
        .and_then(|v| v.get("hiddenGroupTitles"))
        .or_else(|| payload_val.as_ref().and_then(|v| v.get("hiddenGroupTitles")));
    let hidden_groups: HashSet<String> = hidden_source
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let items_arr = payload_val
        .as_ref()
        .and_then(|v| {
            v.get("playlist")
                .and_then(|p| p.get("items"))
                .and_then(Value::as_array)
                .or_else(|| v.get("items").and_then(Value::as_array))
        })
        .cloned()
        .unwrap_or_default();

    let mut channels = Vec::with_capacity(items_arr.len());
    for item in items_arr {
        if let Some(entry) = parse_single_m3u_channel(item) {
            channels.push(entry);
        }
    }

    (channels, hidden_groups)
}

pub(crate) fn parse_single_m3u_channel(raw: Value) -> Option<M3uChannelEntry> {
    let url = raw.get("url")?.as_str()?.trim().to_string();
    let name = raw.get("name")?.as_str()?.trim().to_string();
    if url.is_empty() || name.is_empty() {
        return None;
    }
    let id = raw
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| url.clone());
    let tvg_name = raw
        .get("tvg")
        .and_then(|t| t.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let tvg_logo = raw
        .get("tvg")
        .and_then(|t| t.get("logo"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let group_title = raw
        .get("group")
        .and_then(|g| g.get("title"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let radio = raw
        .get("radio")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();

    Some(M3uChannelEntry {
        id,
        url,
        name,
        tvg_name,
        tvg_logo,
        group_title,
        radio,
        raw,
    })
}

fn remove_one_stale_slice(conn: &mut Connection) -> DbResult<bool> {
    let row: Option<(String, i64, i64)> = conn
        .query_row(
            &format!(
                "SELECT playlist_id, first_rowid, last_rowid
                 FROM m3u_search_index
                 WHERE state != {M3U_SEARCH_INDEX_STATE_READY}
                 LIMIT 1"
            ),
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(map_sqlite_err)?;

    let Some((playlist_id, first, last)) = row else {
        return Ok(false);
    };

    let tx = conn.transaction().map_err(map_sqlite_err)?;
    if first > last {
        tx.execute(
            &format!(
                "DELETE FROM m3u_search_index
                 WHERE playlist_id = ?1 AND state != {M3U_SEARCH_INDEX_STATE_READY}"
            ),
            [&playlist_id],
        )
        .map_err(map_sqlite_err)?;
    } else {
        let end = (first + BATCH_SIZE as i64 - 1).min(last);
        tx.execute(
            "DELETE FROM m3u_search_fts WHERE rowid BETWEEN ?1 AND ?2",
            [first, end],
        )
        .map_err(map_sqlite_err)?;
        tx.execute(
            &format!(
                "UPDATE m3u_search_index
                 SET first_rowid = ?1, state = {M3U_SEARCH_INDEX_STATE_STALE}
                 WHERE playlist_id = ?2"
            ),
            params![end + 1, playlist_id],
        )
        .map_err(map_sqlite_err)?;
    }
    tx.commit().map_err(map_sqlite_err)?;
    Ok(true)
}

/// Rebuilds any missing or stale M3U search index ranges in 5,000-row batches.
pub fn rebuild_stale_m3u_search_indexes(conn: &mut Connection) -> DbResult<usize> {
    while remove_one_stale_slice(conn)? {}

    let pending_ids: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT pl.id, pp.payload
                 FROM playlists pl
                 JOIN playlist_payloads pp ON pp.playlist_id = pl.id
                 WHERE pl.type IN ('m3u-file', 'm3u-text', 'm3u-url')
                   AND pl.payload IS NULL
                   AND NOT EXISTS (
                       SELECT 1 FROM m3u_search_index i WHERE i.playlist_id = pl.id
                   )",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?;
        rows
    };

    let mut total_indexed = 0usize;
    for (playlist_id, payload) in pending_ids {
        let (channels, hidden_groups) = parse_m3u_channels_and_hidden(&payload, None);
        let hidden_vec: Vec<String> = hidden_groups.into_iter().collect();
        let hidden_json = serde_json::to_string(&hidden_vec).unwrap_or_else(|_| "[]".to_string());

        let first_rowid: i64 = {
            let tx = conn.transaction().map_err(map_sqlite_err)?;
            let next_first: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(last_rowid), 0) + 1 FROM m3u_search_index",
                    [],
                    |r| r.get(0),
                )
                .map_err(map_sqlite_err)?;
            tx.execute(
                &format!(
                    "INSERT INTO m3u_search_index (playlist_id, first_rowid, last_rowid, state, hidden_groups)
                     VALUES (?1, ?2, ?3, {M3U_SEARCH_INDEX_STATE_BUILDING}, ?4)
                     ON CONFLICT(playlist_id) DO UPDATE SET
                        first_rowid = excluded.first_rowid,
                        last_rowid = excluded.last_rowid,
                        state = excluded.state,
                        hidden_groups = excluded.hidden_groups"
                ),
                params![playlist_id, next_first, next_first - 1, hidden_json],
            )
            .map_err(map_sqlite_err)?;
            tx.commit().map_err(map_sqlite_err)?;
            next_first
        };

        if channels.is_empty() {
            conn.execute(
                &format!(
                    "UPDATE m3u_search_index SET state = {M3U_SEARCH_INDEX_STATE_READY}
                     WHERE playlist_id = ?1 AND state = {M3U_SEARCH_INDEX_STATE_BUILDING}"
                ),
                [&playlist_id],
            )
            .map_err(map_sqlite_err)?;
            continue;
        }

        let mut next_rowid = first_rowid;
        let total_len = channels.len();
        let mut offset = 0usize;
        while offset < total_len {
            let end = (offset + BATCH_SIZE).min(total_len);
            let batch = &channels[offset..end];
            let last_rowid = next_rowid + batch.len() as i64 - 1;
            let is_last = end == total_len;
            let target_state = if is_last {
                M3U_SEARCH_INDEX_STATE_READY
            } else {
                M3U_SEARCH_INDEX_STATE_BUILDING
            };

            let tx = conn.transaction().map_err(map_sqlite_err)?;
            let changed = tx
                .execute(
                    &format!(
                        "UPDATE m3u_search_index
                         SET last_rowid = ?1, state = ?2
                         WHERE playlist_id = ?3 AND state = {M3U_SEARCH_INDEX_STATE_BUILDING}"
                    ),
                    params![last_rowid, target_state, playlist_id],
                )
                .map_err(map_sqlite_err)?;
            if changed == 0 {
                tx.rollback().map_err(map_sqlite_err)?;
                break;
            }

            {
                let mut ins = tx
                    .prepare_cached(
                        "INSERT INTO m3u_search_fts (rowid, name, tvg_name, group_title, channel)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                    )
                    .map_err(map_sqlite_err)?;
                for (i, ch) in batch.iter().enumerate() {
                    let ch_json =
                        serde_json::to_string(&ch.raw).unwrap_or_else(|_| "{}".to_string());
                    ins.execute(params![
                        next_rowid + i as i64,
                        fold_search_text(&ch.name),
                        fold_search_text(&ch.tvg_name),
                        fold_search_text(&ch.group_title),
                        ch_json,
                    ])
                    .map_err(map_sqlite_err)?;
                }
            }
            tx.commit().map_err(map_sqlite_err)?;
            total_indexed += batch.len();
            offset = end;
            next_rowid = last_rowid + 1;
        }
    }

    Ok(total_indexed)
}
