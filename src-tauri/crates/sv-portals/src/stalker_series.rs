use std::collections::{BTreeMap, HashSet};
use std::future::Future;

use serde_json::Value;
use sv_core::AppError;

use crate::stalker_identity::normalize_identity_value;
use crate::stalker_season_title::{
    extract_first_number, has_season_range_in_title, resolve_enrichment_season_number,
};
use crate::stalker_series_types::{
    is_stalker_truthy_flag, unwrap_stalker_js_data, value_to_i32, value_to_string, value_to_usize,
    StalkerResolvedEpisode, StalkerSeasonGroup, StalkerSeriesCatalog, StalkerSeriesMode,
    StalkerVodEpisodeCoords,
};

/// Paginated `get_ordered_list` loader with duplicate-page cycle detection.
pub async fn fetch_ordered_rows<F, Fut>(
    base_params: BTreeMap<String, String>,
    mut request: F,
) -> Result<Vec<Value>, AppError>
where
    F: FnMut(BTreeMap<String, String>) -> Fut,
    Fut: Future<Output = Result<Value, AppError>>,
{
    let mut result = Vec::new();
    let mut page: usize = 1;
    let mut total: Option<usize> = None;
    let mut seen_pages: HashSet<String> = HashSet::new();

    while total.is_none_or(|t| result.len() < t) {
        let mut params = base_params.clone();
        params.insert("action".to_string(), "get_ordered_list".to_string());
        params.insert("p".to_string(), page.to_string());

        let response = request(params).await?;
        let total_items = response
            .get("js")
            .and_then(|js| js.get("total_items"))
            .and_then(value_to_usize);

        let rows = unwrap_stalker_js_data(&response)
            .and_then(|v| v.as_array())
            .ok_or_else(|| AppError::portal("Invalid series response. Retry this series."))?;

        if rows.is_empty() {
            break;
        }
        let fingerprint: String = rows
            .iter()
            .map(|r| value_to_string(r.get("id")).unwrap_or_default())
            .collect::<Vec<_>>()
            .join(",");
        if !seen_pages.insert(fingerprint) {
            return Err(AppError::portal("Provider did not advance the series page."));
        }

        result.extend(rows.iter().cloned());
        total = Some(total_items.unwrap_or(result.len()));
        page += 1;
    }

    Ok(result)
}

/// Loads all seasons and episodes across all 3 Stalker series modes.
pub async fn load_stalker_series_catalog<F, Fut>(
    item_id: &str,
    title: &str,
    raw_item: &Value,
    fallback_poster: Option<&str>,
    mut request: F,
) -> Result<StalkerSeriesCatalog, AppError>
where
    F: FnMut(BTreeMap<String, String>) -> Fut,
    Fut: Future<Output = Result<Value, AppError>>,
{
    let embedded_series = raw_item
        .get("series")
        .and_then(|v| v.as_array())
        .filter(|a| !a.is_empty())
        .cloned();

    let origin_is_vod = raw_item.get("origin").and_then(|v| v.as_str()) == Some("vod")
        || is_stalker_truthy_flag(raw_item.get("is_series"))
        || embedded_series.is_some();

    let mut lazy = origin_is_vod
        && is_stalker_truthy_flag(raw_item.get("is_series"))
        && embedded_series.is_none();

    let seasons_raw = if embedded_series.is_some() {
        Vec::new()
    } else {
        let mut params = BTreeMap::new();
        params.insert("type".to_string(), if lazy { "vod" } else { "series" }.to_string());
        let movie_id = if lazy {
            item_id.to_string()
        } else {
            item_id.split(':').next().unwrap_or(item_id).to_string()
        };
        params.insert("movie_id".to_string(), movie_id);
        fetch_ordered_rows(params, &mut request).await?
    };

    if lazy
        && !seasons_raw.is_empty()
        && seasons_raw.iter().all(|s| s.get("series").is_some_and(Value::is_array))
    {
        lazy = false;
    }

    if lazy {
        return load_lazy_vod_series(item_id, title, seasons_raw, fallback_poster, request).await;
    }

    Ok(build_regular_or_embedded_catalog(
        item_id,
        title,
        raw_item,
        embedded_series,
        seasons_raw,
        fallback_poster,
    ))
}

async fn load_lazy_vod_series<F, Fut>(
    item_id: &str,
    title: &str,
    mut seasons_raw: Vec<Value>,
    fallback_poster: Option<&str>,
    mut request: F,
) -> Result<StalkerSeriesCatalog, AppError>
where
    F: FnMut(BTreeMap<String, String>) -> Fut,
    Fut: Future<Output = Result<Value, AppError>>,
{
    if seasons_raw.iter().any(|s| !is_stalker_truthy_flag(s.get("is_season"))) {
        return Err(AppError::portal("Provider supplied unrecognizable seasons."));
    }
    seasons_raw.sort_by_key(|s| value_to_i32(s.get("season_number")).unwrap_or(0));

    let season_count = seasons_raw.len();
    let mut groups = Vec::with_capacity(season_count);
    for (idx, season_val) in seasons_raw.iter().enumerate() {
        let season_id = value_to_string(season_val.get("id")).unwrap_or_default();
        let video_id = value_to_string(season_val.get("video_id"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| item_id.to_string());
        let provider_season_num =
            value_to_i32(season_val.get("season_number")).unwrap_or((idx + 1) as i32);

        let resolved_season_num = if season_count == 1 {
            resolve_enrichment_season_number(title, provider_season_num, season_count)
        } else {
            provider_season_num
        };
        let season_key = value_to_string(season_val.get("season_number"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| resolved_season_num.to_string());
        let name = value_to_string(season_val.get("name"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Season {resolved_season_num}"));

        let mut ep_params = BTreeMap::new();
        ep_params.insert("type".to_string(), "vod".to_string());
        ep_params.insert("movie_id".to_string(), video_id.clone());
        ep_params.insert("season_id".to_string(), season_id.clone());

        let mut episodes_raw = fetch_ordered_rows(ep_params, &mut request).await?;
        if episodes_raw.iter().any(|e| !is_stalker_truthy_flag(e.get("is_episode"))) {
            return Err(AppError::portal("Provider supplied unrecognizable episodes."));
        }
        episodes_raw.sort_by_key(|e| {
            value_to_i32(e.get("series_number"))
                .or_else(|| value_to_i32(e.get("episode_num")))
                .unwrap_or(0)
        });

        let episodes = episodes_raw
            .iter()
            .map(|ep| map_lazy_episode(ep, resolved_season_num, &season_key, &video_id, &season_id, fallback_poster))
            .collect();

        groups.push(StalkerSeasonGroup {
            id: season_id,
            video_id,
            name,
            season_number: resolved_season_num,
            season_key,
            episodes,
        });
    }

    Ok(StalkerSeriesCatalog {
        mode: StalkerSeriesMode::VodLazySeries,
        seasons: groups,
    })
}

fn map_lazy_episode(
    ep: &Value,
    season_number: i32,
    season_key: &str,
    video_id: &str,
    season_id: &str,
    fallback_poster: Option<&str>,
) -> StalkerResolvedEpisode {
    let ep_id = value_to_string(ep.get("id")).unwrap_or_default();
    let ep_num = value_to_i32(ep.get("series_number"))
        .or_else(|| value_to_i32(ep.get("episode_num")))
        .unwrap_or(0);
    StalkerResolvedEpisode {
        id: ep_id.clone(),
        episode_num: ep_num,
        season_number,
        season_key: season_key.to_string(),
        title: value_to_string(ep.get("name")).unwrap_or_default(),
        custom_sid: "vod-series".to_string(),
        season_unknown: false,
        original_cmd: normalize_identity_value(ep.get("cmd").and_then(|v| v.as_str())),
        vod_episode: Some(StalkerVodEpisodeCoords {
            movie_id: video_id.to_string(),
            season_id: season_id.to_string(),
            episode_id: ep_id,
        }),
        poster_url: value_to_string(ep.get("cover")).or_else(|| fallback_poster.map(str::to_string)),
        description: value_to_string(ep.get("description")),
        duration: value_to_string(ep.get("duration")).map(|d| format!("{d} min")),
    }
}

fn build_regular_or_embedded_catalog(
    item_id: &str,
    title: &str,
    raw_item: &Value,
    embedded_series: Option<Vec<Value>>,
    seasons_raw: Vec<Value>,
    fallback_poster: Option<&str>,
) -> StalkerSeriesCatalog {
    let is_embedded = embedded_series.is_some();
    let mode = if is_embedded {
        StalkerSeriesMode::VodEmbeddedSeries
    } else {
        StalkerSeriesMode::RegularSeries
    };

    let regular_seasons: Vec<Value> = if let Some(series_arr) = embedded_series {
        let name = raw_item
            .get("info")
            .and_then(|i| i.get("name"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Episodes");
        vec![serde_json::json!({
            "id": item_id,
            "name": name,
            "cmd": raw_item.get("cmd").cloned().unwrap_or(Value::Null),
            "series": series_arr,
        })]
    } else {
        let mut sorted = seasons_raw;
        sorted.sort_by_key(|s| {
            extract_first_number(s.get("name").and_then(|v| v.as_str()).unwrap_or(""))
        });
        sorted
    };

    let o_name = raw_item.get("o_name").and_then(|v| v.as_str());
    let season_unknown = is_embedded
        && regular_seasons.len() == 1
        && (has_season_range_in_title(title) || o_name.is_some_and(has_season_range_in_title));

    let season_count = regular_seasons.len();
    let mut groups = Vec::with_capacity(season_count);
    for (idx, season_val) in regular_seasons.iter().enumerate() {
        let season_id = value_to_string(season_val.get("id")).unwrap_or_default();
        let name = value_to_string(season_val.get("name"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Season {}", idx + 1));
        let cmd = normalize_identity_value(season_val.get("cmd").and_then(|v| v.as_str()));
        let season_num = resolve_enrichment_season_number(title, (idx + 1) as i32, season_count);
        let season_key = season_num.to_string();

        let ep_nums: Vec<i32> = season_val
            .get("series")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| value_to_i32(Some(v))).filter(|&n| n > 0).collect())
            .unwrap_or_default();

        let episodes = ep_nums
            .into_iter()
            .map(|ep_num| StalkerResolvedEpisode {
                id: format!("{season_id}_{ep_num}"),
                episode_num: ep_num,
                season_number: season_num,
                season_key: season_key.clone(),
                title: String::new(),
                custom_sid: "regular-series".to_string(),
                season_unknown,
                original_cmd: cmd.clone(),
                vod_episode: None,
                poster_url: fallback_poster.map(str::to_string),
                description: None,
                duration: None,
            })
            .collect();

        groups.push(StalkerSeasonGroup {
            id: season_id,
            video_id: item_id.to_string(),
            name,
            season_number: season_num,
            season_key,
            episodes,
        });
    }

    StalkerSeriesCatalog { mode, seasons: groups }
}
