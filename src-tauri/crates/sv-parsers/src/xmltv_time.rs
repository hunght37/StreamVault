use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};

const NAMED_OFFSETS: &[(&str, i32)] = &[
    ("Z", 0),
    ("UT", 0),
    ("UTC", 0),
    ("GMT", 0),
    ("BST", 3600),
    ("EST", -5 * 3600),
    ("EDT", -4 * 3600),
    ("CST", -6 * 3600),
    ("CDT", -5 * 3600),
    ("MST", -7 * 3600),
    ("MDT", -6 * 3600),
    ("PST", -8 * 3600),
    ("PDT", -7 * 3600),
];

/// Parses an XMLTV or ISO-8601 timestamp into UTC Unix epoch milliseconds.
///
/// Correctly preserves sign on negative zero-hour offsets such as `-0030`.
pub fn parse_xmltv_epoch_millis(input: &str) -> Option<i64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some((ndt, rest)) = parse_compact_wall_time(trimmed) {
        let offset_secs = parse_zone_and_annotations(rest)?;
        return Some(ndt.and_utc().timestamp_millis() - (offset_secs as i64) * 1000);
    }

    if let Some(ndt) = parse_iso_date_only(trimmed) {
        return Some(ndt.and_utc().timestamp_millis());
    }

    if let Some((ndt, rest)) = parse_iso_date_time(trimmed) {
        let offset_secs = parse_zone_and_annotations(rest)?;
        return Some(ndt.and_utc().timestamp_millis() - (offset_secs as i64) * 1000);
    }

    None
}

/// Parses an XMLTV or ISO-8601 timestamp into Unix epoch seconds.
pub fn parse_xmltv_epoch(input: &str) -> Option<i64> {
    parse_xmltv_epoch_millis(input).map(|ms| ms.div_euclid(1000))
}

/// Parses an XMLTV or ISO-8601 timestamp into fractional Unix epoch seconds.
pub fn parse_xmltv_epoch_f64(input: &str) -> Option<f64> {
    parse_xmltv_epoch_millis(input).map(|ms| ms as f64 / 1000.0)
}

/// Normalizes an XMLTV or ISO-8601 timestamp to UTC ISO-8601 (`YYYY-MM-DDTHH:MM:SS.sssZ`).
pub fn parse_xmltv_date(input: &str) -> Option<String> {
    let millis = parse_xmltv_epoch_millis(input)?;
    let dt: DateTime<Utc> = DateTime::from_timestamp_millis(millis)?;
    Some(dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

fn parse_compact_wall_time(s: &str) -> Option<(NaiveDateTime, &str)> {
    let digit_count = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digit_count != 12 && digit_count != 14 {
        return None;
    }
    let digits = &s[..digit_count];
    let year: i32 = digits[0..4].parse().ok()?;
    let month: u32 = digits[4..6].parse().ok()?;
    let day: u32 = digits[6..8].parse().ok()?;
    let hour: u32 = digits[8..10].parse().ok()?;
    let minute: u32 = digits[10..12].parse().ok()?;
    let second: u32 = if digit_count == 14 {
        digits[12..14].parse().ok()?
    } else {
        0
    };
    let ndt = build_naive_date_time(year, month, day, hour, minute, second, 0)?;
    Some((ndt, &s[digit_count..]))
}

fn parse_iso_date_only(s: &str) -> Option<NaiveDateTime> {
    if s.len() != 10 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i32 = s[0..4].parse().ok()?;
    let month: u32 = s[5..7].parse().ok()?;
    let day: u32 = s[8..10].parse().ok()?;
    build_naive_date_time(year, month, day, 0, 0, 0, 0)
}

fn parse_iso_date_time(s: &str) -> Option<(NaiveDateTime, &str)> {
    if s.len() < 16 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes.get(4) != Some(&b'-') || bytes.get(7) != Some(&b'-') {
        return None;
    }
    let year: i32 = s[0..4].parse().ok()?;
    let month: u32 = s[5..7].parse().ok()?;
    let day: u32 = s[8..10].parse().ok()?;

    let after_date = &s[10..];
    let sep = after_date.chars().next()?;
    if sep != 'T' && sep != 't' && !sep.is_whitespace() {
        return None;
    }
    let time_part = after_date.trim_start_matches(|c: char| c == 'T' || c == 't' || c.is_whitespace());
    if time_part.len() < 5 || time_part.as_bytes().get(2) != Some(&b':') {
        return None;
    }
    let hour: u32 = time_part[0..2].parse().ok()?;
    let minute: u32 = time_part[3..5].parse().ok()?;
    let mut rest = &time_part[5..];

    let mut second: u32 = 0;
    let mut millis: u32 = 0;
    if let Some(after_colon) = rest.strip_prefix(':') {
        if after_colon.len() < 2 {
            return None;
        }
        second = after_colon[0..2].parse().ok()?;
        rest = &after_colon[2..];
        if let Some(after_dot) = rest.strip_prefix('.') {
            let frac_len = after_dot.bytes().take_while(|b| b.is_ascii_digit()).count();
            if frac_len == 0 {
                return None;
            }
            let frac_digits = &after_dot[..frac_len];
            let mut ms_buf = [b'0'; 3];
            for (dst, src) in ms_buf.iter_mut().zip(frac_digits.bytes().take(3)) {
                *dst = src;
            }
            millis = std::str::from_utf8(&ms_buf).ok()?.parse().ok()?;
            rest = &after_dot[frac_len..];
        }
    }

    let ndt = build_naive_date_time(year, month, day, hour, minute, second, millis)?;
    Some((ndt, rest))
}

fn build_naive_date_time(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    millis: u32,
) -> Option<NaiveDateTime> {
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    if hour == 24 && minute == 0 && second == 0 && millis == 0 {
        let next_day = date.succ_opt()?;
        let time = NaiveTime::from_hms_milli_opt(0, 0, 0, 0)?;
        return Some(NaiveDateTime::new(next_day, time));
    }
    let time = NaiveTime::from_hms_milli_opt(hour, minute, second, millis)?;
    Some(NaiveDateTime::new(date, time))
}

fn parse_zone_and_annotations(rest: &str) -> Option<i32> {
    let trimmed = rest.trim();
    if trimmed.is_empty() {
        return Some(0);
    }

    let (offset_secs, after_zone) = parse_zone_prefix(trimmed)?;
    let tail = after_zone.trim();
    if tail.is_empty() {
        return Some(offset_secs);
    }
    if tail.starts_with('(') && valid_zone_annotations(tail) {
        Some(offset_secs)
    } else {
        None
    }
}

fn parse_zone_prefix(s: &str) -> Option<(i32, &str)> {
    // Check optional "GMT" or "UTC" prefix before a numeric offset (e.g. "GMT+0200", "UTC -05:00")
    let upper = s.to_ascii_uppercase();
    for prefix in ["GMT", "UTC"] {
        if let Some(after_prefix) = upper.strip_prefix(prefix) {
            let trimmed_after = after_prefix.trim_start();
            if trimmed_after.starts_with(['+', '-']) {
                let consumed_prefix = s.len() - trimmed_after.len();
                return parse_numeric_offset(&s[consumed_prefix..]);
            }
        }
    }

    if s.starts_with(['+', '-']) {
        return parse_numeric_offset(s);
    }

    // Named offsets
    let token_len = s
        .bytes()
        .take_while(|b| b.is_ascii_alphabetic())
        .count();
    if token_len == 0 {
        return None;
    }
    let token = s[..token_len].to_ascii_uppercase();
    let &(_, secs) = NAMED_OFFSETS.iter().find(|&&(name, _)| name == token)?;
    let after = &s[token_len..];
    if after.is_empty() || after.starts_with(|c: char| c.is_whitespace() || c == '(') {
        Some((secs, after))
    } else {
        None
    }
}

fn parse_numeric_offset(s: &str) -> Option<(i32, &str)> {
    let mut chars = s.chars();
    let sign_char = chars.next()?;
    // Parse sign from string prefix BEFORE numeric conversion so "-0030" keeps -1!
    let sign: i32 = match sign_char {
        '-' => -1,
        '+' => 1,
        _ => return None,
    };

    let after_sign = &s[1..];
    let hour_digits = match after_sign.bytes().take_while(|b| b.is_ascii_digit()).count() {
        0 => return None,
        1 => 1,
        2 => 2,
        n if n >= 3 => {
            // Compact form like -0030 or +0530: 2 hour digits + 2 minute digits
            if n == 3 {
                1
            } else {
                2
            }
        }
        _ => 2,
    };

    let hours: i32 = after_sign[..hour_digits].parse().ok()?;
    if !(0..=23).contains(&hours) {
        return None;
    }

    let mut rest = &after_sign[hour_digits..];
    let mut minutes: i32 = 0;

    if let Some(after_colon) = rest.strip_prefix(':') {
        let min_digits = after_colon
            .bytes()
            .take_while(|b| b.is_ascii_digit())
            .count()
            .min(2);
        if min_digits == 0 {
            return None;
        }
        minutes = after_colon[..min_digits].parse().ok()?;
        rest = &after_colon[min_digits..];
    } else {
        let min_digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
        if min_digits >= 2 {
            minutes = rest[..2].parse().ok()?;
            rest = &rest[2..];
        } else if min_digits == 1 {
            return None;
        }
    }

    if !(0..=59).contains(&minutes) {
        return None;
    }

    if !rest.is_empty() && !rest.starts_with(|c: char| c.is_whitespace() || c == '(') {
        return None;
    }

    Some((sign * (hours * 3600 + minutes * 60), rest))
}

fn valid_zone_annotations(annotations: &str) -> bool {
    let mut depth = 0usize;
    for ch in annotations.chars() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ')' => return false,
            c if depth == 0 && !c.is_whitespace() => return false,
            _ => {}
        }
    }
    depth == 0
}
