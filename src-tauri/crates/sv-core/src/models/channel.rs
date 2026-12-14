use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const STORED_HEADER_ALLOWLIST: [&str; 3] = ["User-Agent", "Origin", "Referer"];

/// Normalizes HTTP headers against `STORED_HEADER_ALLOWLIST` (`User-Agent`, `Origin`, `Referer`)
/// case-insensitively and strips ASCII control characters (`\x00..=\x1f`, `\x7f`).
pub fn sanitize_http_headers(headers: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut sanitized = BTreeMap::new();
    for (key, value) in headers {
        let Some(canonical_key) = canonical_allowed_header_key(key) else {
            continue;
        };
        if let Some(clean_val) = sanitize_header_value(value) {
            sanitized.insert(canonical_key.to_string(), clean_val);
        }
    }
    sanitized
}

pub fn canonical_allowed_header_key(key: &str) -> Option<&'static str> {
    let trimmed = key.trim();
    STORED_HEADER_ALLOWLIST
        .iter()
        .copied()
        .find(|allowed| allowed.eq_ignore_ascii_case(trimmed))
}

pub fn sanitize_header_value(value: &str) -> Option<String> {
    let cleaned: String = value
        .chars()
        .filter(|&c| {
            let code = c as u32;
            !(code <= 0x1F || code == 0x7F)
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn headers_from_parts(
    user_agent: Option<&str>,
    referer: Option<&str>,
    origin: Option<&str>,
    extra: Option<&BTreeMap<String, String>>,
) -> BTreeMap<String, String> {
    let mut raw = BTreeMap::new();
    if let Some(map) = extra {
        for (k, v) in map {
            raw.insert(k.clone(), v.clone());
        }
    }
    if let Some(ua) = user_agent {
        raw.insert("User-Agent".to_string(), ua.to_string());
    }
    if let Some(r) = referer {
        raw.insert("Referer".to_string(), r.to_string());
    }
    if let Some(o) = origin {
        raw.insert("Origin".to_string(), o.to_string());
    }
    sanitize_http_headers(&raw)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelGroup {
    #[serde(default)]
    pub title: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelTvg {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub logo: String,
    #[serde(default)]
    pub rec: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelCatchup {
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub catchup_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelHttp {
    #[serde(default)]
    pub referrer: String,
    #[serde(rename = "user-agent", default)]
    pub user_agent: String,
    #[serde(default)]
    pub origin: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelDrm {
    pub license_type: String,
    pub supported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_keys: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackStreamSourceKind {
    Hls,
    Dash,
    Mpegts,
    Native,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    #[serde(default)]
    pub id: String,
    pub url: String,
    pub name: String,
    #[serde(default)]
    pub group: ChannelGroup,
    #[serde(default)]
    pub tvg: ChannelTvg,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epg_params: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeshift: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catchup: Option<ChannelCatchup>,
    #[serde(default)]
    pub http: ChannelHttp,
    #[serde(default)]
    pub radio: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drm: Option<ChannelDrm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_kind: Option<PlaybackStreamSourceKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
}
