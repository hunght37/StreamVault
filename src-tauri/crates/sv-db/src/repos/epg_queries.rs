use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use rusqlite::{params, types::Value as SqlValue, Connection, OptionalExtension};
use sv_core::{EpgChannel, EpgDisplayName, EpgIcon, EpgNowPlayingEntry, EpgProgram};

use crate::error::{map_sqlite_err, DbResult};
use crate::migrations::epg_index::epg_sql_timestamp;

fn epg_epoch_expr(col: &str) -> String {
    epg_sql_timestamp(
        col,
        |v| format!("unixepoch({v}, 'subsec')"),
        &format!("xmltv_legacy_epoch({col})"),
    )
}

fn map_channel_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<EpgChannel> {
    let display_name: String = r.get(1)?;
    let icon_url: Option<String> = r.get(2)?;
    let url: Option<String> = r.get(3)?;
    Ok(EpgChannel {
        id: r.get(0)?,
        display_name: vec![EpgDisplayName {
            lang: String::new(),
            value: display_name,
        }],
        icon: icon_url
            .into_iter()
            .map(|src| EpgIcon {
                src,
                width: None,
                height: None,
            })
            .collect(),
        url: url.into_iter().collect(),
        source_url: r.get(4)?,
    })
}

pub fn get_epg_channels(
    conn: &Connection,
    limit: usize,
    offset: usize,
) -> DbResult<Vec<EpgChannel>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, display_name, icon_url, url, source_url
             FROM epg_channels
             ORDER BY display_name COLLATE NOCASE, id
             LIMIT ?1 OFFSET ?2",
        )
        .map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map(
            params![limit.clamp(1, 10_000) as i64, offset as i64],
            map_channel_row,
        )
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub fn search_epg_channels(
    conn: &Connection,
    term: &str,
    limit: usize,
) -> DbResult<Vec<EpgChannel>> {
    let esc = term
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let pattern = format!("%{esc}%");
    let mut stmt = conn
        .prepare(
            "SELECT id, display_name, icon_url, url, source_url
             FROM epg_channels
             WHERE display_name LIKE ?1 ESCAPE '\\' OR id LIKE ?1 ESCAPE '\\'
             ORDER BY display_name COLLATE NOCASE
             LIMIT ?2",
        )
        .map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map(params![pattern, limit.clamp(1, 500) as i64], map_channel_row)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub(crate) fn resolve_epg_channel_id(conn: &Connection, key: &str) -> DbResult<String> {
    let trimmed = key.trim();
    if let Some(mapped) = conn
        .query_row(
            "SELECT epg_channel_id FROM epg_channel_mappings WHERE channel_key = ?1",
            [trimmed],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(map_sqlite_err)?
    {
        return Ok(mapped);
    }

    if let Some(id) = conn
        .query_row(
            "SELECT id FROM epg_channels
             WHERE id = ?1 OR epg_fold_channel_key(id) = epg_fold_channel_key(?1)
             LIMIT 1",
            [trimmed],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(map_sqlite_err)?
    {
        return Ok(id);
    }

    if let Some(id) = conn
        .query_row(
            "SELECT channel_id FROM epg_channel_names
             WHERE epg_fold_channel_key(display_name) = epg_fold_channel_key(?1)
             LIMIT 1",
            [trimmed],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(map_sqlite_err)?
    {
        return Ok(id);
    }

    Ok(trimmed.to_string())
}

fn map_program_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<EpgProgram> {
    let start_epoch: Option<f64> = r.get("start_epoch")?;
    let stop_epoch: Option<f64> = r.get("stop_epoch")?;
    let start_iso = start_epoch
        .and_then(|s| DateTime::from_timestamp_millis((s * 1000.0) as i64))
        .map(|dt: DateTime<Utc>| dt.to_rfc3339())
        .unwrap_or_else(|| r.get::<_, String>("start").unwrap_or_default());
    let stop_iso = stop_epoch
        .and_then(|s| DateTime::from_timestamp_millis((s * 1000.0) as i64))
        .map(|dt: DateTime<Utc>| dt.to_rfc3339())
        .unwrap_or_else(|| r.get::<_, String>("stop").unwrap_or_default());

    Ok(EpgProgram {
        id: r.get("id")?,
        channel: r.get("channel_id")?,
        start: start_iso,
        stop: stop_iso,
        title: r.get("title")?,
        desc: r.get("description")?,
        category: r.get("category")?,
        start_timestamp: start_epoch.map(|v| v as i64),
        stop_timestamp: stop_epoch.map(|v| v as i64),
        date: None,
        episode_num: r.get("episode_num")?,
        icon_url: r.get("icon_url")?,
        rating: r.get("rating")?,
        source_url: r.get("source_url")?,
    })
}

pub fn get_epg_programs(
    conn: &Connection,
    channel_id: &str,
    from_epoch_secs: Option<f64>,
    to_epoch_secs: Option<f64>,
    limit: usize,
) -> DbResult<Vec<EpgProgram>> {
    let resolved_id = resolve_epg_channel_id(conn, channel_id)?;
    let start_expr = epg_epoch_expr("start");
    let stop_expr = epg_epoch_expr("stop");

    let mut bind: Vec<SqlValue> = vec![SqlValue::Text(resolved_id)];
    let mut time_filters = String::new();
    if let Some(from) = from_epoch_secs {
        bind.push(SqlValue::Real(from));
        time_filters.push_str(&format!(" AND ({stop_expr}) >= ?{}", bind.len()));
    }
    if let Some(to) = to_epoch_secs {
        bind.push(SqlValue::Real(to));
        time_filters.push_str(&format!(" AND ({start_expr}) <= ?{}", bind.len()));
    }
    bind.push(SqlValue::Integer(limit.clamp(1, 2000) as i64));
    let limit_idx = bind.len();

    let sql = format!(
        "SELECT id, channel_id, start, stop, title, description, category,
                icon_url, rating, episode_num, source_url,
                ({start_expr}) AS start_epoch,
                ({stop_expr}) AS stop_epoch
         FROM epg_programs
         WHERE channel_id = ?1
           {time_filters}
         ORDER BY start_epoch ASC, id ASC
         LIMIT ?{limit_idx}"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(bind), map_program_row)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub fn get_now_playing_batch(
    conn: &Connection,
    channel_ids: &[String],
    now_epoch_secs: f64,
) -> DbResult<Vec<EpgNowPlayingEntry>> {
    if channel_ids.is_empty() {
        return Ok(Vec::new());
    }
    let start_expr = epg_epoch_expr("start");
    let stop_expr = epg_epoch_expr("stop");

    let mut resolved_map: HashMap<String, String> = HashMap::with_capacity(channel_ids.len());
    for raw_id in channel_ids {
        let trimmed = raw_id.trim();
        if !trimmed.is_empty() && !resolved_map.contains_key(trimmed) {
            let resolved = resolve_epg_channel_id(conn, trimmed)?;
            resolved_map.insert(trimmed.to_string(), resolved);
        }
    }

    let unique_targets: Vec<String> = resolved_map
        .values()
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    let mut current_by_channel: HashMap<String, EpgProgram> = HashMap::new();
    let mut next_by_channel: HashMap<String, EpgProgram> = HashMap::new();

    for chunk in unique_targets.chunks(500) {
        let placeholders = (1..=chunk.len())
            .map(|i| format!("?{}", i + 1))
            .collect::<Vec<_>>()
            .join(", ");
        let mut bind = Vec::with_capacity(chunk.len() + 1);
        bind.push(SqlValue::Real(now_epoch_secs));
        for ch in chunk {
            bind.push(SqlValue::Text(ch.clone()));
        }

        let cur_sql = format!(
            "SELECT id, channel_id, start, stop, title, description, category,
                    icon_url, rating, episode_num, source_url,
                    ({start_expr}) AS start_epoch,
                    ({stop_expr}) AS stop_epoch
             FROM epg_programs
             WHERE channel_id IN ({placeholders})
               AND ({start_expr}) <= ?1
               AND ({stop_expr}) > ?1
             ORDER BY start_epoch DESC"
        );
        let mut cur_stmt = conn.prepare(&cur_sql).map_err(map_sqlite_err)?;
        let cur_rows = cur_stmt
            .query_map(rusqlite::params_from_iter(bind.clone()), map_program_row)
            .map_err(map_sqlite_err)?;
        for row in cur_rows {
            let prog = row.map_err(map_sqlite_err)?;
            current_by_channel
                .entry(prog.channel.clone())
                .or_insert(prog);
        }

        let next_sql = format!(
            "SELECT id, channel_id, start, stop, title, description, category,
                    icon_url, rating, episode_num, source_url,
                    ({start_expr}) AS start_epoch,
                    ({stop_expr}) AS stop_epoch
             FROM epg_programs
             WHERE channel_id IN ({placeholders})
               AND ({start_expr}) > ?1
             ORDER BY start_epoch ASC"
        );
        let mut next_stmt = conn.prepare(&next_sql).map_err(map_sqlite_err)?;
        let next_rows = next_stmt
            .query_map(rusqlite::params_from_iter(bind), map_program_row)
            .map_err(map_sqlite_err)?;
        for row in next_rows {
            let prog = row.map_err(map_sqlite_err)?;
            next_by_channel.entry(prog.channel.clone()).or_insert(prog);
        }
    }

    let entries = channel_ids
        .iter()
        .filter_map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return None;
            }
            let target = resolved_map.get(trimmed)?;
            Some(EpgNowPlayingEntry {
                channel_id: trimmed.to_string(),
                current: current_by_channel.get(target).cloned(),
                next: next_by_channel.get(target).cloned(),
            })
        })
        .collect();
    Ok(entries)
}
