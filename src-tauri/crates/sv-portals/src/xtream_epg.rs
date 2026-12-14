use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::xtream_models::value_to_i64;
use crate::xtream_timezone::parse_xtream_server_local_datetime;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedXtreamEpgItem {
    pub id: String,
    pub epg_id: String,
    pub title: String,
    pub description: String,
    pub lang: String,
    pub start: String,
    pub stop: String,
    pub channel_id: String,
    pub start_timestamp: Option<i64>,
    pub stop_timestamp: Option<i64>,
    pub has_archive: bool,
}

pub fn normalize_epg_listings(
    response: &Value,
    server_timezone: Option<&str>,
    full_schedule: bool,
) -> Vec<NormalizedXtreamEpgItem> {
    let raw_listings: Vec<&Value> = match response.get("epg_listings") {
        Some(Value::Array(arr)) => arr.iter().collect(),
        Some(Value::Object(map)) => map.values().collect(),
        _ => return Vec::new(),
    };

    let mut items: Vec<NormalizedXtreamEpgItem> = raw_listings
        .into_iter()
        .enumerate()
        .filter_map(|(idx, item)| {
            let start_ts = item.get("start_timestamp").and_then(parse_unix_ts);
            let stop_ts = item.get("stop_timestamp").and_then(parse_unix_ts);

            let start_raw = item.get("start").and_then(|v| v.as_str()).unwrap_or("");
            let stop_raw = item
                .get("stop")
                .or_else(|| item.get("end"))
                .and_then(|v| v.as_str())
                .unwrap_or("");

            let start = start_ts
                .and_then(epoch_to_iso)
                .unwrap_or_else(|| normalize_epg_date(start_raw, server_timezone));
            let stop = stop_ts
                .and_then(epoch_to_iso)
                .unwrap_or_else(|| normalize_epg_date(stop_raw, server_timezone));

            if start.is_empty() || stop.is_empty() {
                return None;
            }
            if full_schedule {
                let s_ms = parse_iso_ms(&start)?;
                let e_ms = parse_iso_ms(&stop)?;
                if e_ms <= s_ms {
                    return None;
                }
            }

            let channel_id = item
                .get("channel_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let epg_id = item
                .get("epg_id")
                .and_then(val_as_string)
                .unwrap_or_else(|| {
                    if full_schedule {
                        channel_id.clone()
                    } else {
                        String::new()
                    }
                });

            let title_raw = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let desc_raw = item
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("");

            Some(NormalizedXtreamEpgItem {
                id: item
                    .get("id")
                    .and_then(val_as_string)
                    .unwrap_or_else(|| idx.to_string()),
                epg_id,
                title: decode_base64_if_valid(title_raw).trim().to_string(),
                description: decode_base64_if_valid(desc_raw).trim().to_string(),
                lang: item
                    .get("lang")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                start,
                stop,
                channel_id,
                start_timestamp: start_ts,
                stop_timestamp: stop_ts,
                has_archive: item.get("has_archive").and_then(value_to_i64).unwrap_or(0) != 0,
            })
        })
        .collect();

    items.sort_by_key(|i| {
        i.start_timestamp
            .map(|ts| ts * 1000)
            .or_else(|| parse_iso_ms(&i.start))
            .unwrap_or(0)
    });
    items
}

fn decode_base64_if_valid(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.len().is_multiple_of(4) {
        return raw.to_string();
    }
    if let Ok(bytes) = BASE64_STANDARD.decode(trimmed) {
        if let Ok(utf8) = String::from_utf8(bytes) {
            return utf8;
        }
    }
    raw.to_string()
}

fn parse_unix_ts(val: &Value) -> Option<i64> {
    let n = value_to_i64(val)?;
    if n > 0 && n <= 8_640_000_000_000 { Some(n) } else { None }
}

fn epoch_to_iso(secs: i64) -> Option<String> {
    DateTime::from_timestamp(secs, 0)
        .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

fn normalize_epg_date(raw: &str, server_timezone: Option<&str>) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(secs) = parse_xtream_server_local_datetime(trimmed, server_timezone) {
        if let Some(iso) = epoch_to_iso(secs) {
            return iso;
        }
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return dt.to_utc().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    }
    trimmed.to_string()
}

fn parse_iso_ms(iso: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|dt| dt.timestamp_millis())
}

fn val_as_string(val: &Value) -> Option<String> {
    match val {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}
