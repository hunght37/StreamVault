use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::xtream_timezone::XtreamServerClockInfo;

pub const XTREAM_CLIENT_USER_AGENT: &str = "VLC/3.0.18 LibVLC/3.0.18";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XtreamCodeAction {
    GetAccountInfo,
    GetLiveCategories,
    GetVodCategories,
    GetSeriesCategories,
    GetLiveStreams,
    GetVodStreams,
    GetSeries,
    GetVodInfo,
    GetSeriesInfo,
    GetShortEpg,
    GetSimpleDataTable,
    GetSimpleDateTable,
}

impl XtreamCodeAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GetAccountInfo => "get_account_info",
            Self::GetLiveCategories => "get_live_categories",
            Self::GetVodCategories => "get_vod_categories",
            Self::GetSeriesCategories => "get_series_categories",
            Self::GetLiveStreams => "get_live_streams",
            Self::GetVodStreams => "get_vod_streams",
            Self::GetSeries => "get_series",
            Self::GetVodInfo => "get_vod_info",
            Self::GetSeriesInfo => "get_series_info",
            Self::GetShortEpg => "get_short_epg",
            Self::GetSimpleDataTable => "get_simple_data_table",
            Self::GetSimpleDateTable => "get_simple_date_table",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XtreamConnection {
    pub server_url: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub referrer: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum XtreamPortalStatus {
    Active,
    Inactive,
    Expired,
    Unavailable,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct XtreamUserInfo {
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub auth: Option<Value>,
    #[serde(default)]
    pub exp_date: Option<Value>,
    #[serde(default)]
    pub is_trial: Option<Value>,
    #[serde(default)]
    pub active_cons: Option<Value>,
    #[serde(default)]
    pub max_connections: Option<Value>,
    #[serde(default)]
    pub created_at: Option<Value>,
    #[serde(default)]
    pub allowed_output_formats: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct XtreamServerInfo {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub port: Option<Value>,
    #[serde(default)]
    pub https_port: Option<Value>,
    #[serde(default)]
    pub server_protocol: Option<String>,
    #[serde(default)]
    pub rtmp_port: Option<Value>,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub timestamp_now: Option<Value>,
    #[serde(default)]
    pub time_now: Option<String>,
}

impl XtreamServerInfo {
    pub fn to_clock_info(&self) -> XtreamServerClockInfo {
        XtreamServerClockInfo {
            timezone: self.timezone.clone(),
            time_now: self.time_now.clone(),
            timestamp_now: self.timestamp_now.as_ref().and_then(value_to_i64),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct XtreamAccountResponse {
    #[serde(default)]
    pub user_info: Option<XtreamUserInfo>,
    #[serde(default)]
    pub server_info: Option<XtreamServerInfo>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtreamVodPlaybackSource {
    pub stream_id: i64,
    pub container_extension: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_source: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct XtreamEpgListing {
    #[serde(default)]
    pub id: Option<Value>,
    #[serde(default)]
    pub epg_id: Option<Value>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub end: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub start_timestamp: Option<Value>,
    #[serde(default)]
    pub stop_timestamp: Option<Value>,
    #[serde(default)]
    pub has_archive: Option<Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct XtreamEpgResponse {
    #[serde(default)]
    pub epg_listings: Vec<XtreamEpgListing>,
}

pub fn resolve_xtream_portal_status(
    resp: &XtreamAccountResponse,
    now_epoch_secs: i64,
) -> XtreamPortalStatus {
    let Some(user_info) = &resp.user_info else {
        return XtreamPortalStatus::Unavailable;
    };
    let auth = normalize_auth_value(user_info.auth.as_ref());
    if auth == Some(false) {
        return XtreamPortalStatus::Inactive;
    }
    let status_norm = user_info
        .status
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if status_norm == "expired" {
        return XtreamPortalStatus::Expired;
    }
    let is_active = status_norm == "active" || (auth == Some(true) && status_norm.is_empty());
    if !is_active {
        return if status_norm.is_empty() {
            XtreamPortalStatus::Unavailable
        } else {
            XtreamPortalStatus::Inactive
        };
    }
    if let Some(exp) = resolve_xtream_portal_expiration(resp) {
        if exp < now_epoch_secs {
            return XtreamPortalStatus::Expired;
        }
    }
    XtreamPortalStatus::Active
}

pub fn resolve_xtream_portal_expiration(resp: &XtreamAccountResponse) -> Option<i64> {
    let raw = resp.user_info.as_ref()?.exp_date.as_ref()?;
    let parsed = value_to_i64(raw)?;
    if parsed > 0 { Some(parsed) } else { None }
}

/// Recovers `stream_id`, `container_extension`, and `direct_source` from `movie_data` or top-level VOD JSON.
pub fn resolve_xtream_vod_playback_source(vod_payload: &Value) -> Option<XtreamVodPlaybackSource> {
    if let Some(movie_data) = vod_payload.get("movie_data") {
        if let Some(found) = extract_vod_candidate(movie_data) {
            return Some(found);
        }
    }
    extract_vod_candidate(vod_payload)
}

fn extract_vod_candidate(obj: &Value) -> Option<XtreamVodPlaybackSource> {
    let stream_id = obj.get("stream_id").and_then(value_to_i64).filter(|&id| id > 0)?;
    let container_extension = obj
        .get("container_extension")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let direct_source = obj
        .get("direct_source")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| Url::parse(s).ok())
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .map(|u| u.to_string());

    if container_extension.is_empty() && direct_source.is_none() {
        return None;
    }

    Some(XtreamVodPlaybackSource {
        stream_id,
        container_extension,
        direct_source,
    })
}

pub(crate) fn value_to_i64(val: &Value) -> Option<i64> {
    match val {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() { None } else { trimmed.parse::<i64>().ok() }
        }
        _ => None,
    }
}

pub(crate) fn value_to_nonempty_string(val: &Value) -> Option<String> {
    match val {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
        }
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn normalize_auth_value(val: Option<&Value>) -> Option<bool> {
    match val? {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => match n.as_i64() {
            Some(1) => Some(true),
            Some(0) => Some(false),
            _ => None,
        },
        Value::String(s) => match s.trim() {
            "1" | "true" => Some(true),
            "0" | "false" => Some(false),
            _ => None,
        },
        _ => None,
    }
}
