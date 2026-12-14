use std::time::{SystemTime, UNIX_EPOCH};

use chrono::DateTime;
use sv_core::{Channel, EpgProgram};
use url::Url;

use crate::xmltv_time::parse_xmltv_epoch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CatchupSupportMode {
    None,
    Source,
    Shift,
    Append,
}

/// Returns the archive retention window in days (`catchup-days`, `timeshift`, or `tvg-rec`).
pub fn get_m3u_archive_days(channel: &Channel) -> u32 {
    let candidate = first_non_blank(&[
        channel.catchup.as_ref().and_then(|c| c.days.as_deref()),
        channel.timeshift.as_deref(),
        Some(channel.tvg.rec.as_str()),
    ]);
    let Some(raw) = candidate else {
        return 0;
    };
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| n.floor() as u32)
        .unwrap_or(0)
}

/// Returns `true` when the channel declares archive days and a valid catch-up mode.
pub fn is_m3u_catchup_playback_supported(channel: &Channel) -> bool {
    get_m3u_catchup_support_mode(channel) != CatchupSupportMode::None
}

/// Resolves an M3U catch-up playback URL for `program` in `source`, `shift`, or `append` mode.
pub fn resolve_m3u_catchup_url(
    channel: &Channel,
    program: &EpgProgram,
    now_timestamp_seconds: Option<i64>,
) -> Option<String> {
    let support_mode = get_m3u_catchup_support_mode(channel);
    if support_mode == CatchupSupportMode::None {
        return None;
    }

    let start_ts = resolve_timestamp_seconds(&program.start, program.start_timestamp)?;
    let end_ts = resolve_timestamp_seconds(&program.stop, program.stop_timestamp).unwrap_or(start_ts);
    let now_ts = normalize_now_timestamp(now_timestamp_seconds);

    let base_url = match support_mode {
        CatchupSupportMode::Source => channel
            .catchup
            .as_ref()
            .and_then(|c| c.source.as_deref())
            .map(str::trim)?
            .to_string(),
        CatchupSupportMode::Shift => channel.url.trim().to_string(),
        CatchupSupportMode::Append => {
            let suffix = channel
                .catchup
                .as_ref()
                .and_then(|c| c.source.as_deref())
                .map(str::trim)
                .unwrap_or("");
            format!("{}{}", channel.url.trim(), suffix)
        }
        CatchupSupportMode::None => return None,
    };

    if base_url.is_empty() {
        return None;
    }

    if (support_mode == CatchupSupportMode::Source || support_mode == CatchupSupportMode::Append)
        && has_catchup_template_placeholders(&base_url)
    {
        let substituted = substitute_catchup_template(&base_url, start_ts, end_ts, now_ts)?;
        return is_http_url(&substituted).then_some(substituted);
    }

    set_catchup_query_params(&base_url, start_ts, now_ts)
}

/// Extracts the `lutc` archive window end epoch seconds from a resolved catch-up URL.
pub fn get_m3u_catchup_window_end_seconds(playback_url: Option<&str>) -> Option<i64> {
    let raw = playback_url?.trim();
    let parsed = Url::parse(raw).ok()?;
    for (k, v) in parsed.query_pairs() {
        if k == "lutc" {
            if let Ok(ts) = v.parse::<i64>() {
                if ts > 0 {
                    return Some(ts);
                }
            }
        }
    }
    None
}

fn get_m3u_catchup_support_mode(channel: &Channel) -> CatchupSupportMode {
    if get_m3u_archive_days(channel) == 0 {
        return CatchupSupportMode::None;
    }

    let catchup_source = channel
        .catchup
        .as_ref()
        .and_then(|c| c.source.as_deref())
        .map(str::trim)
        .unwrap_or("");
    let catchup_type = channel
        .catchup
        .as_ref()
        .and_then(|c| c.catchup_type.as_deref())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let stream_url = channel.url.trim();

    if is_http_url(catchup_source) {
        return CatchupSupportMode::Source;
    }

    if catchup_type == "append" && !catchup_source.is_empty() && is_http_url(stream_url) {
        return CatchupSupportMode::Append;
    }

    if (catchup_type == "shift" || catchup_type.is_empty()) && is_http_url(stream_url) {
        return CatchupSupportMode::Shift;
    }

    CatchupSupportMode::None
}

fn resolve_timestamp_seconds(date_str: &str, unix_ts: Option<i64>) -> Option<i64> {
    if let Some(ts) = unix_ts {
        if ts > 0 {
            return Some(ts);
        }
    }
    parse_xmltv_epoch(date_str)
}

fn normalize_now_timestamp(now_timestamp_seconds: Option<i64>) -> i64 {
    match now_timestamp_seconds {
        Some(ts) if ts > 0 => ts,
        _ => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
    }
}

fn has_catchup_template_placeholders(template: &str) -> bool {
    const TOKENS: &[&str] = &[
        "{utc}",
        "${utc}",
        "{start}",
        "${start}",
        "{end}",
        "${end}",
        "{utcend}",
        "${utcend}",
        "{lutc}",
        "${lutc}",
        "{now}",
        "${now}",
        "{duration}",
        "${duration}",
        "{offset}",
        "${offset}",
        "{Y}",
        "${Y}",
        "{m}",
        "${m}",
        "{d}",
        "${d}",
        "{H}",
        "${H}",
        "{M}",
        "${M}",
        "{S}",
        "${S}",
    ];
    TOKENS.iter().any(|tok| template.contains(tok))
}

fn substitute_catchup_template(
    template: &str,
    start_ts: i64,
    end_ts: i64,
    now_ts: i64,
) -> Option<String> {
    let dt = DateTime::from_timestamp(start_ts, 0)?;
    let duration = (end_ts - start_ts).max(0);
    let offset = (now_ts - start_ts).max(0);

    let y = dt.format("%Y").to_string();
    let mo = dt.format("%m").to_string();
    let d = dt.format("%d").to_string();
    let h = dt.format("%H").to_string();
    let mi = dt.format("%M").to_string();
    let s = dt.format("%S").to_string();
    let start_s = start_ts.to_string();
    let end_s = end_ts.to_string();
    let now_s = now_ts.to_string();
    let dur_s = duration.to_string();
    let off_s = offset.to_string();

    let mut out = template.to_string();
    for (token, value) in [
        ("${utcend}", end_s.as_str()),
        ("{utcend}", end_s.as_str()),
        ("${start}", start_s.as_str()),
        ("{start}", start_s.as_str()),
        ("${utc}", start_s.as_str()),
        ("{utc}", start_s.as_str()),
        ("${end}", end_s.as_str()),
        ("{end}", end_s.as_str()),
        ("${lutc}", now_s.as_str()),
        ("{lutc}", now_s.as_str()),
        ("${now}", now_s.as_str()),
        ("{now}", now_s.as_str()),
        ("${duration}", dur_s.as_str()),
        ("{duration}", dur_s.as_str()),
        ("${offset}", off_s.as_str()),
        ("{offset}", off_s.as_str()),
        ("${Y}", y.as_str()),
        ("{Y}", y.as_str()),
        ("${m}", mo.as_str()),
        ("{m}", mo.as_str()),
        ("${d}", d.as_str()),
        ("{d}", d.as_str()),
        ("${H}", h.as_str()),
        ("{H}", h.as_str()),
        ("${M}", mi.as_str()),
        ("{M}", mi.as_str()),
        ("${S}", s.as_str()),
        ("{S}", s.as_str()),
    ] {
        out = out.replace(token, value);
    }
    Some(out)
}

fn set_catchup_query_params(raw_url: &str, utc: i64, lutc: i64) -> Option<String> {
    let mut url = Url::parse(raw_url.trim()).ok()?;
    let existing: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(k, _)| k != "utc" && k != "lutc")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    {
        let mut serializer = url.query_pairs_mut();
        serializer.clear();
        for (k, v) in existing {
            serializer.append_pair(&k, &v);
        }
        serializer.append_pair("utc", &utc.to_string());
        serializer.append_pair("lutc", &lutc.to_string());
    }
    Some(url.into())
}

fn is_http_url(value: &str) -> bool {
    Url::parse(value)
        .map(|u| matches!(u.scheme(), "http" | "https"))
        .unwrap_or(false)
}

fn first_non_blank<'a>(values: &[Option<&'a str>]) -> Option<&'a str> {
    values
        .iter()
        .flatten()
        .copied()
        .find(|v| !v.trim().is_empty())
}
