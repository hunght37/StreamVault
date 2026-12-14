use chrono::{DateTime, Duration, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use rusqlite::functions::FunctionFlags;
use rusqlite::Connection;

use crate::error::{map_sqlite_err, DbResult};

/// Configure SQLite pragmas and register deterministic UDFs on every connection.
pub fn configure_connection(conn: &Connection, readonly: bool) -> DbResult<()> {
    conn.busy_timeout(std::time::Duration::from_millis(5000))
        .map_err(map_sqlite_err)?;

    if readonly {
        conn.execute_batch(
            "PRAGMA busy_timeout = 5000;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA cache_size = -64000;
             PRAGMA temp_store = MEMORY;
             PRAGMA mmap_size = 268435456;",
        )
        .map_err(map_sqlite_err)?;
    } else {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA cache_size = -64000;
             PRAGMA temp_store = MEMORY;
             PRAGMA mmap_size = 268435456;",
        )
        .map_err(map_sqlite_err)?;
    }

    register_udfs(conn)
}

/// Register deterministic StreamVault SQLite UDFs on `conn`.
pub fn register_udfs(conn: &Connection) -> DbResult<()> {
    register_epg_channel_key_fold_function(conn)?;
    register_epg_timestamp_function(conn)?;
    Ok(())
}

/// Unicode-aware lowercasing for EPG channel IDs and display names.
pub fn register_epg_channel_key_fold_function(conn: &Connection) -> DbResult<()> {
    conn.create_scalar_function(
        "epg_fold_channel_key",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let val = ctx.get_raw(0);
            match val.as_str() {
                Ok(s) => Ok(Some(s.to_lowercase())),
                Err(_) => Ok(None::<String>),
            }
        },
    )
    .map_err(map_sqlite_err)
}

/// Parses XMLTV compact timestamps (`YYYYMMDDHHmmss ±HHMM` including `-0030`),
/// named offsets (`Z/UT/UTC/GMT/BST/EST/EDT/CST/CDT/MST/MDT/PST/PDT`), and ISO
/// timestamps into Unix epoch seconds (`f64`).
pub fn register_epg_timestamp_function(conn: &Connection) -> DbResult<()> {
    conn.create_scalar_function(
        "xmltv_legacy_epoch",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let val = ctx.get_raw(0);
            match val.as_str() {
                Ok(s) => Ok(parse_epg_timestamp_seconds(s)),
                Err(_) => Ok(None::<f64>),
            }
        },
    )
    .map_err(map_sqlite_err)
}

/// Deterministic Rust port of `iptvnator`'s `parseEpgTimestamp(input) / 1000`.
pub fn parse_epg_timestamp_seconds(input: &str) -> Option<f64> {
    let value = input.trim();
    if value.is_empty() {
        return None;
    }

    if let Some((date_time, zone, annotations)) = split_compact_datetime(value) {
        return parse_wall_time(&date_time, zone, annotations);
    }

    if is_iso_date(value) {
        let dt = NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()?;
        let ndt = dt.and_hms_opt(0, 0, 0)?;
        let utc = DateTime::<chrono::Utc>::from_naive_utc_and_offset(ndt, chrono::Utc);
        return Some(utc.timestamp_millis() as f64 / 1000.0);
    }

    if let Some((date_time, zone, annotations)) = split_iso_datetime(value) {
        return parse_wall_time(&date_time, zone, annotations);
    }

    None
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[7] == b'-'
        && b[8..10].iter().all(u8::is_ascii_digit)
}

fn split_compact_datetime(s: &str) -> Option<(String, Option<&str>, Option<&str>)> {
    let bytes = s.as_bytes();
    if bytes.len() < 12 || !bytes[..12].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let has_seconds = bytes.len() >= 14 && bytes[12..14].iter().all(u8::is_ascii_digit);
    let digit_end = if has_seconds { 14 } else { 12 };

    // Must not have extra digits immediately attached
    if bytes.get(digit_end).is_some_and(u8::is_ascii_digit) {
        return None;
    }

    let year = &s[0..4];
    let month = &s[4..6];
    let day = &s[6..8];
    let hour = &s[8..10];
    let minute = &s[10..12];
    let second = if has_seconds { &s[12..14] } else { "00" };
    let dt = format!("{year}-{month}-{day}T{hour}:{minute}:{second}");

    let rest = s[digit_end..].trim();
    if rest.is_empty() {
        return Some((dt, None, None));
    }

    let (zone, ann) = split_zone_and_annotations(rest)?;
    Some((dt, Some(zone), ann))
}

fn split_iso_datetime(s: &str) -> Option<(String, Option<&str>, Option<&str>)> {
    let bytes = s.as_bytes();
    if bytes.len() < 16 || !is_iso_date(&s[..10]) {
        return None;
    }
    if bytes[10] != b'T' && bytes[10] != b't' && !bytes[10].is_ascii_whitespace() {
        return None;
    }
    let time_and_rest = s[11..].trim_start();
    let tb = time_and_rest.as_bytes();
    // Expect HH:MM(:SS(.fff...)?)?
    if tb.len() < 5
        || !tb[0..2].iter().all(u8::is_ascii_digit)
        || tb[2] != b':'
        || !tb[3..5].iter().all(u8::is_ascii_digit)
    {
        return None;
    }

    let mut idx = 5;
    if tb.get(idx) == Some(&b':') {
        if tb.len() < idx + 3
            || !tb[idx + 1..idx + 3].iter().all(u8::is_ascii_digit)
        {
            return None;
        }
        idx += 3;
        if tb.get(idx) == Some(&b'.') {
            let frac_start = idx + 1;
            let mut frac_end = frac_start;
            while tb.get(frac_end).is_some_and(u8::is_ascii_digit) {
                frac_end += 1;
            }
            if frac_end == frac_start {
                return None;
            }
            idx = frac_end;
        }
    }

    let time_part = &time_and_rest[..idx];
    let normalized_time = if let Some(dot) = time_part.find('.') {
        let frac = &time_part[dot + 1..];
        let truncated = &frac[..frac.len().min(3)];
        format!("{}.{}", &time_part[..dot], truncated)
    } else if time_part.len() == 5 {
        format!("{time_part}:00")
    } else {
        time_part.to_string()
    };

    let dt = format!("{}T{}", &s[..10], normalized_time);
    let rest = time_and_rest[idx..].trim();
    if rest.is_empty() {
        return Some((dt, None, None));
    }

    let (zone, ann) = split_zone_and_annotations(rest)?;
    Some((dt, Some(zone), ann))
}

fn split_zone_and_annotations(rest: &str) -> Option<(&str, Option<&str>)> {
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    if let Some(paren_idx) = rest.find('(') {
        let zone = rest[..paren_idx].trim();
        let ann = rest[paren_idx..].trim();
        if zone.is_empty() || !valid_zone_annotations(ann) {
            return None;
        }
        Some((zone, Some(ann)))
    } else {
        Some((rest, None))
    }
}

fn valid_zone_annotations(annotations: &str) -> bool {
    let mut depth: usize = 0;
    for ch in annotations.chars() {
        match ch {
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
            }
            _ if depth == 0 && !ch.is_whitespace() => return false,
            _ => {}
        }
    }
    depth == 0
}

fn parse_named_offset_seconds(upper_zone: &str) -> Option<i32> {
    match upper_zone {
        "Z" | "UT" | "UTC" | "GMT" => Some(0),
        "BST" => Some(3600),
        "EST" => Some(-5 * 3600),
        "EDT" => Some(-4 * 3600),
        "CST" => Some(-6 * 3600),
        "CDT" => Some(-5 * 3600),
        "MST" => Some(-7 * 3600),
        "MDT" => Some(-6 * 3600),
        "PST" => Some(-8 * 3600),
        "PDT" => Some(-7 * 3600),
        _ => None,
    }
}

fn parse_offset_seconds(zone: &str) -> Option<i32> {
    let upper = zone.trim().to_ascii_uppercase();
    if let Some(secs) = parse_named_offset_seconds(&upper) {
        return Some(secs);
    }

    let numeric = upper
        .strip_prefix("GMT")
        .or_else(|| upper.strip_prefix("UTC"))
        .map(str::trim_start)
        .unwrap_or(&upper);

    let (sign, rest) = if let Some(r) = numeric.strip_prefix('+') {
        (1i32, r)
    } else if let Some(r) = numeric.strip_prefix('-') {
        (-1i32, r)
    } else {
        return None;
    };

    if rest.is_empty() {
        return None;
    }

    let (hours, minutes) = if let Some((h_str, m_str)) = rest.split_once(':') {
        if h_str.is_empty() || h_str.len() > 2 || m_str.is_empty() || m_str.len() > 2 {
            return None;
        }
        if !h_str.bytes().all(|b| b.is_ascii_digit()) || !m_str.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        (h_str.parse::<i32>().ok()?, m_str.parse::<i32>().ok()?)
    } else if rest.len() <= 2 {
        if !rest.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        (rest.parse::<i32>().ok()?, 0)
    } else if rest.len() == 4 {
        if !rest.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        (rest[0..2].parse::<i32>().ok()?, rest[2..4].parse::<i32>().ok()?)
    } else if rest.len() == 3 {
        if !rest.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        (rest[0..1].parse::<i32>().ok()?, rest[1..3].parse::<i32>().ok()?)
    } else {
        return None;
    };

    if hours > 23 || minutes > 59 {
        return None;
    }

    Some(sign * (hours * 3600 + minutes * 60))
}

fn parse_wall_time(
    date_time: &str,
    zone: Option<&str>,
    annotations: Option<&str>,
) -> Option<f64> {
    if let Some(ann) = annotations {
        if !valid_zone_annotations(ann) {
            return None;
        }
    }

    let offset_secs = match zone {
        Some(z) => parse_offset_seconds(z)?,
        None => 0,
    };
    let offset = FixedOffset::east_opt(offset_secs)?;

    let (date_str, time_str) = date_time.split_once('T')?;
    let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").ok()?;

    // Support ISO "24:00:00(.000)?" rollover matching date-fns parseISO
    let (final_date, final_time) = if time_str.starts_with("24:00:00")
        && time_str[8..].trim_start_matches('.').chars().all(|c| c == '0')
    {
        (date + Duration::days(1), NaiveTime::from_hms_opt(0, 0, 0)?)
    } else {
        let time = if time_str.contains('.') {
            NaiveTime::parse_from_str(time_str, "%H:%M:%S%.f").ok()?
        } else {
            NaiveTime::parse_from_str(time_str, "%H:%M:%S").ok()?
        };
        (date, time)
    };

    let ndt = NaiveDateTime::new(final_date, final_time);
    let dt = offset.from_local_datetime(&ndt).single()?;
    Some(dt.timestamp_millis() as f64 / 1000.0)
}
