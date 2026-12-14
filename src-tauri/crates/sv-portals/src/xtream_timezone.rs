use std::str::FromStr;

use chrono::{DateTime, FixedOffset, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

/// Real-world UTC offsets span -12:00 .. +14:00.
const MAX_UTC_OFFSET_MINUTES: i32 = 14 * 60;
/// Offsets are multiples of 15 min; snapping absorbs second-level clock skew.
const OFFSET_GRANULARITY_MINUTES: f64 = 15.0;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtreamServerClockInfo {
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub time_now: Option<String>,
    #[serde(default)]
    pub timestamp_now: Option<i64>,
}

/// Checks whether `name` is a valid IANA timezone known to `chrono-tz`.
/// Rejects non-IANA strings such as `"UTC+3"` or empty strings.
pub fn is_supported_timezone_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return false;
    }
    Tz::from_str(trimmed).is_ok()
}

/// Parses `"UTC"`, `"UTC+03:00"`, `"UTC-03:30"` into offset minutes.
pub fn parse_fixed_offset_timezone(value: &str) -> Option<i32> {
    let trimmed = value.trim();
    if trimmed == "UTC" {
        return Some(0);
    }
    let rest = trimmed.strip_prefix("UTC")?;
    let (sign, digits) = if let Some(r) = rest.strip_prefix('+') {
        (1i32, r)
    } else if let Some(r) = rest.strip_prefix('-') {
        (-1i32, r)
    } else {
        return None;
    };
    let (hh_str, mm_str) = digits.split_once(':')?;
    if hh_str.len() != 2 || mm_str.len() != 2 {
        return None;
    }
    let hh: i32 = hh_str.parse().ok()?;
    let mm: i32 = mm_str.parse().ok()?;
    if !(0..=23).contains(&hh) || !(0..=59).contains(&mm) {
        return None;
    }
    let total = sign * (hh * 60 + mm);
    if total.abs() <= MAX_UTC_OFFSET_MINUTES {
        Some(total)
    } else {
        None
    }
}

/// Formats offset minutes into `"UTC"` or `"UTC±HH:MM"`.
pub fn format_fixed_offset_timezone(offset_minutes: i32) -> String {
    if offset_minutes == 0 {
        return "UTC".to_string();
    }
    let sign = if offset_minutes < 0 { '-' } else { '+' };
    let abs = offset_minutes.abs();
    format!("UTC{sign}{:02}:{:02}", abs / 60, abs % 60)
}

/// Parses `"YYYY-MM-DD HH:MM[:SS]"` or `"YYYY-MM-DDTHH:MM[:SS]"` as naive datetime.
pub fn parse_naive_datetime(value: &str) -> Option<NaiveDateTime> {
    let trimmed = value.trim();
    if trimmed.len() < 16 {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let sep = bytes[10] as char;
    if sep != ' ' && sep != 'T' {
        return None;
    }
    let date_part = &trimmed[..10];
    let time_part = &trimmed[11..];

    let mut date_segs = date_part.split('-');
    let year: i32 = date_segs.next()?.parse().ok()?;
    let month: u32 = date_segs.next()?.parse().ok()?;
    let day: u32 = date_segs.next()?.parse().ok()?;
    if date_segs.next().is_some() {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(year, month, day)?;

    let mut time_segs = time_part.split(':');
    let hour: u32 = time_segs.next()?.parse().ok()?;
    let minute: u32 = time_segs.next()?.parse().ok()?;
    let second: u32 = match time_segs.next() {
        Some(s) => s.parse().ok()?,
        None => 0,
    };
    if time_segs.next().is_some() {
        return None;
    }
    let time = NaiveTime::from_hms_opt(hour, minute, second)?;
    Some(NaiveDateTime::new(date, time))
}

/// Derives server UTC offset in minutes from `time_now` (as naive UTC) minus `timestamp_now`,
/// snapped to 15-minute increments.
pub fn derive_xtream_server_utc_offset_minutes(
    time_now: Option<&str>,
    timestamp_now: Option<i64>,
) -> Option<i32> {
    let naive = parse_naive_datetime(time_now?)?;
    let epoch_seconds = timestamp_now?;
    if epoch_seconds <= 0 {
        return None;
    }
    let wall_clock_seconds = naive.and_utc().timestamp();
    let raw_minutes = (wall_clock_seconds - epoch_seconds) as f64 / 60.0;
    let snapped = (raw_minutes / OFFSET_GRANULARITY_MINUTES).round() * OFFSET_GRANULARITY_MINUTES;
    let snapped_i32 = snapped as i32;
    if snapped_i32.abs() <= MAX_UTC_OFFSET_MINUTES {
        Some(snapped_i32)
    } else {
        None
    }
}

/// Resolves the single persistable timezone string for an Xtream server:
/// valid IANA `server_info.timezone` when known, else `UTC±HH:MM` snapped to 15 minutes
/// from `(time_now - timestamp_now)`.
pub fn resolve_xtream_server_timezone(server_info: &XtreamServerClockInfo) -> Option<String> {
    if let Some(name) = server_info.timezone.as_deref().map(str::trim) {
        if !name.is_empty() && is_supported_timezone_name(name) {
            return Some(name.to_string());
        }
    }
    let offset_minutes = derive_xtream_server_utc_offset_minutes(
        server_info.time_now.as_deref(),
        server_info.timestamp_now,
    )?;
    Some(format_fixed_offset_timezone(offset_minutes))
}

/// Formats `timestamp_seconds` as `YYYY-MM-DD:HH-MM` in the server's clock for timeshift URLs.
pub fn format_xtream_catchup_start(
    timestamp_seconds: i64,
    server_timezone: Option<&str>,
) -> String {
    let utc_dt = DateTime::from_timestamp(timestamp_seconds, 0).unwrap_or_else(Utc::now);
    if let Some(tz_str) = server_timezone.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(offset_min) = parse_fixed_offset_timezone(tz_str) {
            if let Some(fixed) = FixedOffset::east_opt(offset_min * 60) {
                let local_dt = utc_dt.with_timezone(&fixed);
                return local_dt.format("%Y-%m-%d:%H-%M").to_string();
            }
        }
        if let Ok(tz) = Tz::from_str(tz_str) {
            let local_dt = utc_dt.with_timezone(&tz);
            return local_dt.format("%Y-%m-%d:%H-%M").to_string();
        }
    }
    utc_dt.format("%Y-%m-%d:%H-%M").to_string()
}

/// Parses a `YYYY-MM-DD HH:mm[:ss]` string written by the server in its own timezone into Unix epoch seconds.
pub fn parse_xtream_server_local_datetime(
    value: &str,
    server_timezone: Option<&str>,
) -> Option<i64> {
    let naive = parse_naive_datetime(value)?;
    let tz_str = server_timezone.map(str::trim).filter(|s| !s.is_empty())?;

    if let Some(offset_min) = parse_fixed_offset_timezone(tz_str) {
        let fixed = FixedOffset::east_opt(offset_min * 60)?;
        return match fixed.from_local_datetime(&naive) {
            LocalResult::Single(dt) => Some(dt.timestamp()),
            LocalResult::Ambiguous(a, _) => Some(a.timestamp()),
            LocalResult::None => None,
        };
    }

    let tz = Tz::from_str(tz_str).ok()?;
    match tz.from_local_datetime(&naive) {
        LocalResult::Single(dt) => Some(dt.timestamp()),
        LocalResult::Ambiguous(early, _late) => Some(early.timestamp()),
        LocalResult::None => {
            // Non-existent wall-clock time during spring-forward DST gap: shift by +1h to resolve safely.
            let shifted = naive + chrono::Duration::hours(1);
            match tz.from_local_datetime(&shifted) {
                LocalResult::Single(dt) => Some(dt.timestamp() - 3600),
                LocalResult::Ambiguous(early, _) => Some(early.timestamp() - 3600),
                LocalResult::None => None,
            }
        }
    }
}
