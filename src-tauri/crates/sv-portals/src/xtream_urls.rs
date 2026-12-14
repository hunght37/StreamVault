use std::collections::BTreeMap;

use serde_json::Value;
use sv_core::{AppError, StreamFormat, XtreamCatalogItemType};
use sv_db::{XtreamCategoryInput, XtreamContentInput};
use url::Url;

use crate::xtream_models::{
    value_to_i64, value_to_nonempty_string, XtreamConnection, XTREAM_CLIENT_USER_AGENT,
};

/// Normalizes an Xtream server URL by stripping trailing slashes and `/get.php`, `/player_api.php`, or `/panel_api.php`.
pub fn normalize_xtream_server_url(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("Xtream URL is required"));
    }
    let parsed = Url::parse(trimmed).map_err(|_| AppError::validation("Invalid Xtream URL"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        _ => return Err(AppError::unsafe_url("Only http and https Xtream URLs are supported")),
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::validation(
            "URL credentials are not supported in Xtream server URL",
        ));
    }

    let origin = parsed.origin().ascii_serialization();
    let mut path = parsed.path().trim_end_matches('/').to_string();
    for suffix in ["/get.php", "/player_api.php", "/panel_api.php"] {
        if path.len() >= suffix.len()
            && path[path.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
        {
            path.truncate(path.len() - suffix.len());
            break;
        }
    }
    Ok(format!("{origin}{path}"))
}

pub fn build_xtream_live_urls(
    server_url: &str,
    username: &str,
    password: &str,
    xtream_id: i64,
    format: StreamFormat,
) -> Result<(String, Option<String>), AppError> {
    let base = normalize_xtream_server_url(server_url)?;
    let user = username.trim();
    let pass = password.trim();
    if user.is_empty() || pass.is_empty() {
        return Err(AppError::validation("Xtream username and password are required"));
    }
    if xtream_id <= 0 {
        return Err(AppError::validation("Valid Xtream stream id is required"));
    }
    let enc_user = percent_encode_segment(user);
    let enc_pass = percent_encode_segment(pass);
    let prefix = format!("{base}/live/{enc_user}/{enc_pass}/{xtream_id}");
    match format {
        StreamFormat::Ts => Ok((format!("{prefix}.ts"), None)),
        StreamFormat::M3u8 => Ok((format!("{prefix}.m3u8"), None)),
        StreamFormat::Rtmp => Ok((format!("{prefix}.rtmp"), None)),
        StreamFormat::Auto => Ok((format!("{prefix}.m3u8"), Some(format!("{prefix}.ts")))),
    }
}

pub fn build_xtream_stream_url(
    server_url: &str,
    username: &str,
    password: &str,
    kind: &str,
    stream_id: i64,
    extension: &str,
) -> Result<String, AppError> {
    let ext = extension.trim().trim_start_matches('.');
    if stream_id <= 0 || ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::validation(
            "Provider did not supply a complete stream ID and extension",
        ));
    }
    let base = normalize_xtream_server_url(server_url)?;
    let enc_user = percent_encode_segment(username.trim());
    let enc_pass = percent_encode_segment(password.trim());
    Ok(format!("{base}/{kind}/{enc_user}/{enc_pass}/{stream_id}.{ext}"))
}

/// Builds a catch-up / timeshift URL:
/// `<base>/timeshift/<user>/<pass>/<duration_min>/<YYYY-MM-DD:HH-MM>/<stream_id>.ts`
pub fn build_xtream_timeshift_url(
    server_url: &str,
    username: &str,
    password: &str,
    stream_id: i64,
    duration_minutes: u32,
    start_epoch_secs: i64,
    server_timezone: Option<&str>,
) -> Result<String, AppError> {
    if stream_id <= 0 {
        return Err(AppError::validation("Valid Xtream stream id is required"));
    }
    let base = normalize_xtream_server_url(server_url)?;
    let enc_user = percent_encode_segment(username.trim());
    let enc_pass = percent_encode_segment(password.trim());
    let formatted_start =
        crate::xtream_timezone::format_xtream_catchup_start(start_epoch_secs, server_timezone);
    Ok(format!(
        "{base}/timeshift/{enc_user}/{enc_pass}/{duration_minutes}/{formatted_start}/{stream_id}.ts"
    ))
}

pub fn build_xtream_request_headers(conn: &XtreamConnection) -> BTreeMap<String, String> {
    let mut headers = BTreeMap::new();
    let ua = conn
        .user_agent
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(XTREAM_CLIENT_USER_AGENT);
    headers.insert("User-Agent".to_string(), ua.to_string());
    if let Some(origin) = conn.origin.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        headers.insert("Origin".to_string(), origin.to_string());
    }
    if let Some(refe) = conn.referrer.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        headers.insert("Referer".to_string(), refe.to_string());
    }
    headers
}

pub fn to_xtream_category_input(raw: &Value) -> Option<XtreamCategoryInput> {
    let id = raw.get("category_id").and_then(value_to_i64)?;
    let name = raw
        .get("category_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Uncategorized")
        .to_string();
    Some(XtreamCategoryInput {
        category_id: id,
        category_name: name,
    })
}

pub fn to_xtream_content_input(
    raw: &Value,
    content_type: XtreamCatalogItemType,
) -> Option<XtreamContentInput> {
    let xtream_id = match content_type {
        XtreamCatalogItemType::Series => raw.get("series_id").and_then(value_to_i64)?,
        _ => raw
            .get("stream_id")
            .or_else(|| raw.get("id"))
            .and_then(value_to_i64)?,
    };
    let category_xtream_id = raw.get("category_id").and_then(value_to_i64).unwrap_or(0);
    let title = raw
        .get("name")
        .or_else(|| raw.get("title"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Untitled")
        .to_string();

    let added = match content_type {
        XtreamCatalogItemType::Series => raw
            .get("last_modified")
            .or_else(|| raw.get("added"))
            .and_then(value_to_nonempty_string),
        _ => raw.get("added").and_then(value_to_nonempty_string),
    };
    let catalog_added = added.as_deref().and_then(|s| s.parse::<i64>().ok());

    let poster_url = raw
        .get("stream_icon")
        .or_else(|| raw.get("cover"))
        .or_else(|| raw.get("poster"))
        .and_then(value_to_nonempty_string);

    let backdrop_url = raw.get("backdrop_path").and_then(|v| {
        if let Some(arr) = v.as_array() {
            arr.first().and_then(value_to_nonempty_string)
        } else {
            value_to_nonempty_string(v)
        }
    });

    let tmdb_id = raw
        .get("tmdb")
        .or_else(|| raw.get("tmdb_id"))
        .and_then(value_to_i64)
        .filter(|&id| id > 0);

    let release_year = raw
        .get("year")
        .or_else(|| raw.get("releaseDate"))
        .or_else(|| raw.get("releasedate"))
        .and_then(value_to_nonempty_string)
        .and_then(|s| s.get(..4).and_then(|y| y.parse::<i32>().ok()));

    Some(XtreamContentInput {
        category_xtream_id,
        xtream_id,
        title,
        rating: raw
            .get("rating")
            .or_else(|| raw.get("rating_imdb"))
            .and_then(value_to_nonempty_string),
        added,
        catalog_added,
        poster_url,
        backdrop_url,
        tmdb_id,
        release_year,
        original_title: raw.get("o_name").and_then(value_to_nonempty_string),
        epg_channel_id: raw.get("epg_channel_id").and_then(value_to_nonempty_string),
        tv_archive: raw.get("tv_archive").and_then(value_to_i64).map(|n| n as i32),
        tv_archive_duration: raw
            .get("tv_archive_duration")
            .and_then(value_to_i64)
            .map(|n| n as i32),
        direct_source: raw.get("direct_source").and_then(value_to_nonempty_string),
        content_type,
    })
}

fn percent_encode_segment(input: &str) -> String {
    url::form_urlencoded::byte_serialize(input.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}
