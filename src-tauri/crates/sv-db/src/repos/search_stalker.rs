use std::collections::HashSet;

use rusqlite::Connection;
use serde_json::Value;

use crate::error::{map_sqlite_err, DbResult};
use crate::repos::search_text::score_search_text_match;
use crate::repos::types::{GlobalSearchResult, SearchSource};

pub(crate) fn search_stalker_payloads(
    conn: &Connection,
    search_term: &str,
    types: &[String],
    exclude_hidden: bool,
    limit: usize,
) -> DbResult<Vec<(u32, GlobalSearchResult)>> {
    let mut stmt = conn
        .prepare("SELECT id, name, payload FROM playlists WHERE type = 'stalker' AND payload IS NOT NULL")
        .map_err(map_sqlite_err)?;
    let rows: Vec<(String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;

    let mut out = Vec::new();
    for (pl_id, pl_name, raw) in rows {
        let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let hidden_cats: HashSet<String> = doc
            .get("hiddenStalkerCategories")
            .and_then(Value::as_object)
            .map(|obj| {
                obj.values()
                    .filter_map(Value::as_array)
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        let items = doc
            .get("items")
            .and_then(Value::as_array)
            .or_else(|| {
                doc.get("playlist")
                    .and_then(|p| p.get("items"))
                    .and_then(Value::as_array)
            });
        let Some(items) = items else {
            continue;
        };

        for item in items {
            let title = item
                .get("name")
                .or_else(|| item.get("o_name"))
                .or_else(|| item.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                continue;
            }
            let item_type = item.get("type").and_then(Value::as_str).unwrap_or("live");
            if !types.iter().any(|t| t == item_type) {
                continue;
            }
            if exclude_hidden {
                if let Some(cat_id) = item.get("category_id").and_then(Value::as_str) {
                    if hidden_cats.contains(cat_id) {
                        continue;
                    }
                }
            }
            if let Some(score) = score_search_text_match(title, search_term) {
                let item_id = item
                    .get("id")
                    .and_then(|v| {
                        v.as_str()
                            .map(str::to_string)
                            .or_else(|| v.as_i64().map(|n| n.to_string()))
                    })
                    .unwrap_or_else(|| title.to_string());
                let poster = item
                    .get("logo")
                    .or_else(|| item.get("screenshot_uri"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                out.push((
                    score,
                    GlobalSearchResult {
                        source_type: SearchSource::Stalker,
                        content_type: item_type.to_string(),
                        playlist_id: pl_id.clone(),
                        playlist_name: pl_name.clone(),
                        id: format!("{pl_id}::{item_id}"),
                        content_id: None,
                        category_id: None,
                        xtream_id: item_id.parse::<i64>().ok(),
                        title: title.to_string(),
                        rating: None,
                        added: None,
                        poster_url: poster,
                        epg_channel_id: None,
                        tv_archive: None,
                        tv_archive_duration: None,
                        direct_source: None,
                        stream_url: item.get("cmd").and_then(Value::as_str).map(str::to_string),
                        group_title: None,
                        channel_id: Some(item_id),
                        radio: None,
                        channel: Some(item.clone()),
                    },
                ));
                if out.len() >= limit {
                    return Ok(out);
                }
            }
        }
    }
    Ok(out)
}
