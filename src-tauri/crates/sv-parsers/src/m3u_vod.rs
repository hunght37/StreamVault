use sv_core::Channel;
use url::Url;

const VOD_CONTAINER_EXTENSIONS: &[&str] = &[
    "avi", "asf", "divx", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "rm", "rmvb",
    "vob", "webm", "wmv",
];

const DECLARED_MEDIA_EXTENSIONS: &[&str] = &[
    "avi", "asf", "divx", "flv", "m2ts", "m4v", "mkv", "mov", "mpeg", "mpg", "rm", "rmvb", "ts",
    "vob", "wmv", "aac", "flac", "m3u", "m3u8", "m4s", "mp3", "mp4", "mpd", "oga", "ogg", "ogv",
    "webm",
];

const NON_MEDIA_URL_EXTENSIONS: &[&str] = &["asp", "aspx", "cgi", "jsp", "mpv", "php", "pl"];
const MOVIE_PATH_SEGMENTS: &[&str] = &["movie", "movies", "vod"];
const SERIES_PATH_SEGMENT: &str = "series";

const SEASON_OR_EPISODE_WORDS: &[&str] = &[
    "season",
    "сезон",
    "staffel",
    "temporada",
    "saison",
    "episode",
    "episodio",
    "folge",
    "серия",
    "эпизод",
    "bölüm",
    "odcinek",
    "aflevering",
];

const ORDINAL_SUFFIXES: &[&str] = &["st", "nd", "rd", "th", "ой", "ои", "й", "и", "я"];

/// Extracts the file extension from a URL path, ignoring query strings and fragments.
pub fn get_extension_from_url(url: &str) -> Option<String> {
    let path = url.split(['#', '?']).next().unwrap_or("");
    let last_segment = path.rsplit('/').next().unwrap_or("");
    let dot_idx = last_segment.rfind('.')?;
    if dot_idx < 1 {
        return None;
    }
    let ext = last_segment[dot_idx + 1..].trim();
    (!ext.is_empty()).then(|| ext.to_string())
}

/// Normalized media extension detection matching `playback-media-extension.util.ts`.
pub fn get_playback_media_extension_from_url(url: &str) -> String {
    if let Some(ext) = get_media_extension_from_query(url, &["extension", "ext"]) {
        return ext;
    }
    let path_ext = get_extension_from_url(url)
        .map(|s| normalize_extension_token(&s))
        .unwrap_or_default();
    if DECLARED_MEDIA_EXTENSIONS.contains(&path_ext.as_str()) {
        return path_ext;
    }
    if let Some(ext) = get_media_extension_from_query(url, &["format", "container"]) {
        return ext;
    }
    if NON_MEDIA_URL_EXTENSIONS.contains(&path_ext.as_str()) {
        return String::new();
    }
    path_ext
}

/// Returns `true` when `url` points to a DASH (`.mpd`) stream.
pub fn is_dash_stream_url(url: &str) -> bool {
    !url.is_empty() && get_playback_media_extension_from_url(url) == "mpd"
}

/// Returns `true` when `channel` plays a DASH (`.mpd`) stream.
pub fn is_dash_channel(channel: &Channel) -> bool {
    is_dash_stream_url(&channel.url)
}

/// Detects series episode markers (e.g. `S01E02`, `1x02`, `Episode 5`, `2 серия`).
pub fn has_episode_marker(name: Option<&str>) -> bool {
    let Some(raw) = name.filter(|s| !s.is_empty()) else {
        return false;
    };
    has_season_episode_code(raw)
        || has_cross_episode_code(raw)
        || has_word_first_marker(raw)
        || has_number_first_marker(raw)
}

/// Playback evidence only: returns `true` if an M3U entry is likely a VOD asset.
pub fn is_likely_m3u_vod(channel: &Channel) -> bool {
    if channel.url.is_empty() || channel.radio == "true" || is_dash_stream_url(&channel.url) {
        return false;
    }
    let ext = get_playback_media_extension_from_url(&channel.url);
    if VOD_CONTAINER_EXTENSIONS.contains(&ext.as_str()) {
        return true;
    }
    path_segments_of(&channel.url)
        .iter()
        .any(|seg| MOVIE_PATH_SEGMENTS.contains(&seg.as_str()) || seg == SERIES_PATH_SEGMENT)
}

/// Movie-only metadata gate: excludes series episodes and `/series/` URLs.
pub fn is_likely_m3u_movie(channel: &Channel) -> bool {
    is_likely_m3u_vod(channel)
        && !has_episode_marker(Some(&channel.name))
        && !path_segments_of(&channel.url)
            .iter()
            .any(|seg| seg == SERIES_PATH_SEGMENT)
}

fn normalize_extension_token(value: &str) -> String {
    value
        .trim()
        .to_ascii_lowercase()
        .trim_start_matches('.')
        .to_string()
}

fn get_media_extension_from_query(url: &str, keys: &[&str]) -> Option<String> {
    let parsed = parse_url_with_fallback(url)?;
    for key in keys {
        for (k, v) in parsed.query_pairs() {
            if k == *key {
                if let Some(ext) = normalize_declared_media_extension(&v) {
                    return Some(ext);
                }
            }
        }
    }
    None
}

fn normalize_declared_media_extension(value: &str) -> Option<String> {
    let ext = normalize_extension_token(value);
    let normalized = match ext.as_str() {
        "hls" => "m3u8",
        "mpegts" | "mpeg-ts" => "ts",
        other => other,
    };
    if normalized.is_empty() || NON_MEDIA_URL_EXTENSIONS.contains(&normalized) {
        return None;
    }
    DECLARED_MEDIA_EXTENSIONS
        .contains(&normalized)
        .then(|| normalized.to_string())
}

fn parse_url_with_fallback(raw: &str) -> Option<Url> {
    Url::parse(raw)
        .ok()
        .or_else(|| Url::parse("http://streamvault.local").ok()?.join(raw).ok())
}

fn path_segments_of(url: &str) -> Vec<String> {
    let Some(parsed) = parse_url_with_fallback(url) else {
        return Vec::new();
    };
    parsed
        .path()
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
        .collect()
}

fn has_season_episode_code(s: &str) -> bool {
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    for (pos, &(idx, ch)) in chars.iter().enumerate() {
        if !ch.eq_ignore_ascii_case(&'s')
            || (pos > 0 && chars[pos - 1].1.is_ascii_alphanumeric())
        {
            continue;
        }
        let mut iter = s[idx + ch.len_utf8()..].chars().peekable();
        let mut s_digits = 0usize;
        while iter.peek().is_some_and(|c| c.is_ascii_digit()) && s_digits < 2 {
            iter.next();
            s_digits += 1;
        }
        if s_digits == 0 || iter.peek().is_some_and(|c| c.is_ascii_digit()) {
            continue;
        }
        while iter
            .peek()
            .is_some_and(|c| c.is_whitespace() || matches!(c, '.' | '_' | '-'))
        {
            iter.next();
        }
        if !iter.next().is_some_and(|c| c.eq_ignore_ascii_case(&'e')) {
            continue;
        }
        let mut e_digits = 0usize;
        while iter.peek().is_some_and(|c| c.is_ascii_digit()) && e_digits < 3 {
            iter.next();
            e_digits += 1;
        }
        if e_digits > 0 && !iter.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
            return true;
        }
    }
    false
}

fn has_cross_episode_code(s: &str) -> bool {
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    for (pos, &(idx, ch)) in chars.iter().enumerate() {
        if !ch.is_ascii_digit() || (pos > 0 && chars[pos - 1].1.is_ascii_digit()) {
            continue;
        }
        let mut iter = s[idx..].chars().peekable();
        let mut left_digits = 0usize;
        while iter.peek().is_some_and(|c| c.is_ascii_digit()) && left_digits < 2 {
            iter.next();
            left_digits += 1;
        }
        if left_digits == 0 || iter.next() != Some('x') {
            continue;
        }
        let mut right_digits = 0usize;
        while iter.peek().is_some_and(|c| c.is_ascii_digit()) && right_digits < 3 {
            iter.next();
            right_digits += 1;
        }
        if right_digits >= 2 && !iter.peek().is_some_and(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    false
}

fn has_word_first_marker(s: &str) -> bool {
    let lower = s.to_lowercase();
    let chars: Vec<(usize, char)> = lower.char_indices().collect();
    for (pos, &(idx, _)) in chars.iter().enumerate() {
        if pos > 0 && chars[pos - 1].1.is_alphabetic() {
            continue;
        }
        let slice = &lower[idx..];
        for word in SEASON_OR_EPISODE_WORDS {
            let Some(after_word) = slice.strip_prefix(word) else {
                continue;
            };
            let trimmed = after_word.trim_start_matches(|c: char| {
                c.is_whitespace() || matches!(c, '.' | '_' | '-')
            });
            let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
            if (1..=3).contains(&digits) {
                return true;
            }
        }
    }
    false
}

fn has_number_first_marker(s: &str) -> bool {
    let lower = s.to_lowercase();
    let chars: Vec<(usize, char)> = lower.char_indices().collect();
    for (pos, &(idx, ch)) in chars.iter().enumerate() {
        if !ch.is_ascii_digit()
            || (pos > 0 && (chars[pos - 1].1.is_alphabetic() || chars[pos - 1].1.is_ascii_digit()))
        {
            continue;
        }
        let slice = &lower[idx..];
        let digits = slice.chars().take_while(|c| c.is_ascii_digit()).count();
        if !(1..=2).contains(&digits) {
            continue;
        }
        let mut rest = slice[digits..].trim_start_matches(|c: char| {
            c.is_whitespace() || matches!(c, '.' | '_' | '-')
        });
        for ord in ORDINAL_SUFFIXES {
            if let Some(after_ord) = rest.strip_prefix(ord) {
                rest = after_ord.trim_start_matches(|c: char| {
                    c.is_whitespace() || matches!(c, '.' | '_' | '-')
                });
                break;
            }
        }
        for word in SEASON_OR_EPISODE_WORDS {
            if let Some(after_word) = rest.strip_prefix(word) {
                if !after_word.chars().next().is_some_and(|c| c.is_alphabetic()) {
                    return true;
                }
            }
        }
    }
    false
}
