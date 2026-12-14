use std::collections::{HashMap, HashSet};

use rusqlite::{params, types::Value as SqlValue, Connection};
use serde_json::Value;

use crate::error::{map_sqlite_err, DbResult};
use crate::migrations::tables::M3U_SEARCH_INDEX_STATE_READY;
pub use crate::repos::m3u_index_builder::rebuild_stale_m3u_search_indexes;
use crate::repos::m3u_index_builder::{
    parse_m3u_channels_and_hidden, parse_single_m3u_channel, M3uChannelEntry,
};
use crate::repos::search_text::{
    build_compound_fts_match_query, build_content_title_fts_match_query, build_like_patterns,
    normalize_search_match_text, score_search_text_match,
};
use crate::repos::types::{GlobalSearchResult, SearchSource};

fn to_m3u_search_result(
    playlist_id: &str,
    playlist_name: &str,
    ch: &M3uChannelEntry,
) -> GlobalSearchResult {
    GlobalSearchResult {
        source_type: SearchSource::M3u,
        content_type: "live".to_string(),
        playlist_id: playlist_id.to_string(),
        playlist_name: playlist_name.to_string(),
        id: format!("{playlist_id}::{}", ch.id),
        content_id: None,
        category_id: None,
        xtream_id: Some(-1),
        title: if !ch.name.is_empty() {
            ch.name.clone()
        } else if !ch.tvg_name.is_empty() {
            ch.tvg_name.clone()
        } else {
            ch.url.clone()
        },
        rating: None,
        added: None,
        poster_url: if ch.tvg_logo.is_empty() {
            None
        } else {
            Some(ch.tvg_logo.clone())
        },
        epg_channel_id: None,
        tv_archive: None,
        tv_archive_duration: None,
        direct_source: None,
        stream_url: Some(ch.url.clone()),
        group_title: Some(ch.group_title.clone()),
        channel_id: Some(ch.id.clone()),
        radio: Some(ch.radio.clone()),
        channel: Some(ch.raw.clone()),
    }
}

fn score_m3u_channel(
    name: &str,
    tvg_name: &str,
    group_title: &str,
    search_term: &str,
) -> Option<u32> {
    [name, tvg_name, group_title]
        .into_iter()
        .filter_map(|field| score_search_text_match(field, search_term))
        .min()
}

pub fn search_m3u_channels(
    conn: &Connection,
    search_term: &str,
    exclude_hidden: bool,
    limit: usize,
) -> DbResult<(Vec<(u32, GlobalSearchResult)>, bool)> {
    let search_text = normalize_search_match_text(search_term);
    if search_text.is_empty() || limit == 0 {
        return Ok((Vec::new(), false));
    }

    let mut results = Vec::new();
    let mut needs_rebuild = false;

    let indexed_playlists: Vec<(String, String, i64, i64, String)> = {
        let mut stmt = conn
            .prepare(&format!(
                "SELECT pl.id, pl.name, i.first_rowid, i.last_rowid,
                        COALESCE(json_extract(m.meta, '$.hiddenGroupTitles'), i.hidden_groups, '[]')
                 FROM playlists pl
                 JOIN m3u_search_index i ON i.playlist_id = pl.id AND i.state = {M3U_SEARCH_INDEX_STATE_READY}
                 LEFT JOIN playlist_document_meta m ON m.playlist_id = pl.id
                 WHERE pl.type IN ('m3u-file', 'm3u-text', 'm3u-url')
                   AND pl.payload IS NULL
                 ORDER BY pl.name, pl.id"
            ))
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?;
        rows
    };

    if !indexed_playlists.is_empty() {
        let fts_query = build_content_title_fts_match_query(search_term);
        let compound_query = build_compound_fts_match_query(search_term);

        for (pl_id, pl_name, first, last, hidden_json) in indexed_playlists {
            if first > last {
                continue;
            }
            let hidden_set: HashSet<String> = serde_json::from_str::<Vec<String>>(&hidden_json)
                .unwrap_or_default()
                .into_iter()
                .collect();

            let mut matched_rowids = HashSet::new();
            let mut push_rows = |rows: Vec<(i64, String, String, String, String)>| {
                for (rowid, fname, ftvg, fgroup, ch_str) in rows {
                    if !matched_rowids.insert(rowid) {
                        continue;
                    }
                    if let Some(score) = score_m3u_channel(&fname, &ftvg, &fgroup, search_term) {
                        if let Ok(ch_val) = serde_json::from_str::<Value>(&ch_str) {
                            if let Some(ch) = parse_single_m3u_channel(ch_val) {
                                if exclude_hidden && hidden_set.contains(&ch.group_title) {
                                    continue;
                                }
                                results.push((score, to_m3u_search_result(&pl_id, &pl_name, &ch)));
                            }
                        }
                    }
                }
            };

            for match_expr in [&fts_query, &compound_query] {
                if match_expr.is_empty() {
                    continue;
                }
                let mut stmt = conn
                    .prepare(
                        "SELECT rowid, name, tvg_name, group_title, channel
                         FROM m3u_search_fts
                         WHERE m3u_search_fts MATCH ?1
                           AND rowid BETWEEN ?2 AND ?3
                         LIMIT ?4",
                    )
                    .map_err(map_sqlite_err)?;
                let rows = stmt
                    .query_map(params![match_expr, first, last, limit as i64], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                    })
                    .map_err(map_sqlite_err)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(map_sqlite_err)?;
                push_rows(rows);
            }

            if fts_query.is_empty() && compound_query.is_empty() {
                let first_tok = search_text.split(' ').next().unwrap_or("");
                let prefix_patterns = build_like_patterns(first_tok, first_tok.chars().count() <= 2);
                let mut clauses = Vec::new();
                let mut bind: Vec<SqlValue> =
                    vec![SqlValue::Integer(first), SqlValue::Integer(last)];
                for pat in &prefix_patterns {
                    let p_idx = bind.len() + 1;
                    bind.push(SqlValue::Text(pat.clone()));
                    clauses.push(format!(
                        "(name LIKE ?{p_idx} ESCAPE '\\' OR tvg_name LIKE ?{p_idx} ESCAPE '\\' OR group_title LIKE ?{p_idx} ESCAPE '\\')"
                    ));
                }
                if !clauses.is_empty() {
                    let sql = format!(
                        "SELECT rowid, name, tvg_name, group_title, channel
                         FROM m3u_search_fts
                         WHERE rowid BETWEEN ?1 AND ?2
                           AND ({})
                         LIMIT ?{}",
                        clauses.join(" OR "),
                        bind.len() + 1
                    );
                    bind.push(SqlValue::Integer(limit as i64));
                    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
                    let rows = stmt
                        .query_map(rusqlite::params_from_iter(bind), |r| {
                            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                        })
                        .map_err(map_sqlite_err)?
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(map_sqlite_err)?;
                    push_rows(rows);
                }
            }
        }
    }

    let mut doc_stmt = conn
        .prepare(&format!(
            "SELECT pl.id, pl.name, COALESCE(pl.payload, pp.payload) AS doc, m.meta
             FROM playlists pl
             LEFT JOIN playlist_payloads pp ON pp.playlist_id = pl.id
             LEFT JOIN playlist_document_meta m ON m.playlist_id = pl.id
             WHERE pl.type IN ('m3u-file', 'm3u-text', 'm3u-url')
               AND COALESCE(pl.payload, pp.payload) IS NOT NULL
               AND NOT (
                   pl.payload IS NULL AND EXISTS (
                       SELECT 1 FROM m3u_search_index i
                       WHERE i.playlist_id = pl.id AND i.state = {M3U_SEARCH_INDEX_STATE_READY}
                   )
               )
             ORDER BY pl.name, pl.id"
        ))
        .map_err(map_sqlite_err)?;

    let doc_rows = doc_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;

    let mut seen_ids: HashMap<String, ()> = HashMap::new();
    for (pl_id, pl_name, doc, meta) in doc_rows {
        needs_rebuild = true;
        let (channels, hidden_groups) = parse_m3u_channels_and_hidden(&doc, meta.as_deref());
        for ch in channels {
            if exclude_hidden && hidden_groups.contains(&ch.group_title) {
                continue;
            }
            if let Some(score) =
                score_m3u_channel(&ch.name, &ch.tvg_name, &ch.group_title, search_term)
            {
                let res = to_m3u_search_result(&pl_id, &pl_name, &ch);
                if seen_ids.insert(res.id.clone(), ()).is_none() {
                    results.push((score, res));
                }
            }
            if results.len() >= limit {
                break;
            }
        }
    }

    Ok((results, needs_rebuild))
}
