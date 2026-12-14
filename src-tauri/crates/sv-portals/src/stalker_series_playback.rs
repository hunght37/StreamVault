use std::collections::BTreeMap;
use std::future::Future;

use serde_json::Value;
use sv_core::AppError;
use url::Url;

use crate::stalker_series_types::{is_stalker_truthy_flag, value_to_string, StalkerResolvedEpisode};

/// Resolves the playable command for a Stalker episode, including `protocol: "custom"` -> `/media/file_<id>.mpg`.
pub async fn resolve_stalker_episode_command<F, Fut>(
    episode: &StalkerResolvedEpisode,
    mut request: F,
) -> Result<String, AppError>
where
    F: FnMut(BTreeMap<String, String>) -> Fut,
    Fut: Future<Output = Result<Value, AppError>>,
{
    if let Some(cmd) = episode
        .original_cmd
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(cmd.to_string());
    }

    let coords = episode
        .vod_episode
        .as_ref()
        .filter(|c| {
            episode.custom_sid == "vod-series"
                && !c.movie_id.trim().is_empty()
                && !c.season_id.trim().is_empty()
                && !c.episode_id.trim().is_empty()
        })
        .ok_or_else(|| AppError::portal("nothing_to_play"))?;

    let mut params = BTreeMap::new();
    params.insert("action".to_string(), "get_ordered_list".to_string());
    params.insert("type".to_string(), "vod".to_string());
    params.insert("movie_id".to_string(), coords.movie_id.clone());
    params.insert("season_id".to_string(), coords.season_id.clone());
    params.insert("episode_id".to_string(), coords.episode_id.clone());
    params.insert("p".to_string(), "1".to_string());

    let response = request(params).await?;
    let js = response.get("js");
    if js.and_then(|v| v.get("error")).is_some() {
        return Err(AppError::portal("nothing_to_play"));
    }
    let rows = js
        .and_then(|v| v.as_array().or_else(|| v.get("data").and_then(|d| d.as_array())))
        .ok_or_else(|| AppError::portal("nothing_to_play"))?;

    for file in rows {
        if !is_stalker_truthy_flag(file.get("is_file")) {
            continue;
        }
        if let Some(ft) = file.get("file_type").and_then(|v| v.as_str()) {
            if ft != "video" {
                continue;
            }
        }
        if let Some(vid) = value_to_string(file.get("video_id")) {
            if vid != coords.movie_id {
                continue;
            }
        }
        if let Some(sid) = value_to_string(file.get("series_id")) {
            if sid != coords.episode_id {
                continue;
            }
        }
        if file.get("protocol").and_then(|v| v.as_str()) == Some("custom") {
            let raw_id = value_to_string(file.get("id")).unwrap_or_default();
            let file_id = raw_id.trim();
            if let Ok(n) = file_id.parse::<u64>() {
                if n > 0 && !file_id.starts_with('0') {
                    return Ok(format!("/media/file_{file_id}.mpg"));
                }
            }
            continue;
        }

        let Some(cmd) = file
            .get("cmd")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        return Ok(cmd.to_string());
    }

    Err(AppError::portal("nothing_to_play"))
}

pub fn normalize_stalker_playback_command(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(space_idx) = trimmed.find(' ') {
        if space_idx > 0 {
            let candidate = trimmed[space_idx + 1..].trim();
            if has_http_scheme(candidate) || candidate.starts_with('/') || candidate.starts_with('?')
            {
                return candidate.to_string();
            }
        }
    }
    trimmed.to_string()
}

pub fn resolve_stalker_static_playback_url(
    use_http_tmp_link: Option<&Value>,
    use_load_balancing: Option<&Value>,
    cmd: &str,
) -> Option<String> {
    let has_evidence = use_http_tmp_link.is_some_and(|v| !v.is_null())
        || use_load_balancing.is_some_and(|v| !v.is_null());
    if !has_evidence
        || is_stalker_truthy_flag(use_http_tmp_link)
        || is_stalker_truthy_flag(use_load_balancing)
    {
        return None;
    }
    let cleaned = normalize_stalker_playback_command(cmd);
    let parsed = Url::parse(&cleaned).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return None;
    }
    if sv_core::url_safety::is_local_hostname(parsed.host_str()?) {
        return None;
    }
    Some(cleaned)
}

pub fn resolve_stalker_playback_url(
    portal_url: &str,
    original_cmd: &str,
    response_cmd: &str,
) -> String {
    let url = normalize_stalker_playback_command(response_cmd);
    if url.is_empty() || has_http_scheme(&url) {
        return url;
    }
    let Ok(parsed) = Url::parse(portal_url) else {
        return url;
    };
    let origin = parsed.origin().ascii_serialization();
    let base_path = strip_portal_api_base_path(parsed.path());

    if url.starts_with('?') {
        let norm_orig = normalize_stalker_playback_command(original_cmd);
        if has_http_scheme(&norm_orig) {
            return format!("{norm_orig}{url}");
        }
        return format!("{origin}{base_path}{norm_orig}{url}");
    }
    if url.starts_with('/') {
        return format!("{origin}{base_path}{url}");
    }
    url
}

pub fn should_resolve_movie_file_id(has_files: Option<&Value>, cmd: &str) -> bool {
    has_files.is_some_and(|v| !v.is_null())
        && !cmd.contains("://")
        && cmd.contains("/media/")
        && !cmd.contains("/media/file_")
}

fn strip_portal_api_base_path(path: &str) -> String {
    for suffix in ["/portal.php", "/server/load.php"] {
        if path.len() >= suffix.len()
            && path[path.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
        {
            return path[..path.len() - suffix.len()].to_string();
        }
    }
    if path.to_ascii_lowercase().ends_with(".php") {
        if let Some(idx) = path.rfind('/') {
            return path[..idx].to_string();
        }
    }
    let parts: Vec<&str> = path.split('/').collect();
    for (idx, part) in parts.iter().enumerate() {
        if matches!(*part, "stalker_portal" | "c" | "portal") {
            return format!("/{}", parts[1..=idx].join("/"));
        }
    }
    String::new()
}

fn has_http_scheme(s: &str) -> bool {
    s.len() >= 7
        && (s[..7].eq_ignore_ascii_case("http://")
            || s.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("https://")))
}
