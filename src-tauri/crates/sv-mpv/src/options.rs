use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sv_core::{headers_from_parts, sanitize_header_value, sanitize_http_headers};

pub const EMBEDDED_MPV_FORBIDDEN_OPTION_KEYS: [&str; 9] = [
    "wid",
    "vo",
    "force-window",
    "input-ipc-server",
    "idle",
    "keep-open",
    "config",
    "include",
    "terminal",
];

pub const EMBEDDED_MPV_NETWORK_DEFAULT_OPTIONS: [(&str, &str); 2] = [
    ("network-timeout", "10"),
    ("demuxer-lavf-o", "reconnect=1,reconnect_delay_max=5"),
];

pub const DEFAULT_HWDEC_MODE: &str = "auto-safe";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilteredExtraOptions {
    pub allowed: Vec<(String, String)>,
    pub rejected_forbidden: Vec<String>,
    pub invalid_lines: Vec<String>,
}

/// Escapes `\` -> `\\` and `,` -> `\,` for mpv `OPT_STRINGLIST` options
/// (essential for Stalker MAG250 User-Agent strings containing commas).
pub fn escape_mpv_header_value(value: &str) -> String {
    let cleaned = sanitize_header_value(value).unwrap_or_default();
    let mut out = String::with_capacity(cleaned.len() + 8);
    for ch in cleaned.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ',' => out.push_str("\\,"),
            other => out.push(other),
        }
    }
    out
}

/// Formats allowlisted HTTP headers (`User-Agent`, `Origin`, `Referer`) into
/// mpv's `http-header-fields` stringlist value, escaping `\` and `,`.
pub fn format_http_header_fields(headers: &BTreeMap<String, String>) -> Option<String> {
    let sanitized = sanitize_http_headers(headers);
    if sanitized.is_empty() {
        return None;
    }
    let fields: Vec<String> = sanitized
        .into_iter()
        .map(|(k, v)| escape_mpv_header_value(&format!("{k}: {v}")))
        .collect();
    Some(fields.join(","))
}

pub fn merge_and_format_http_headers(
    user_agent: Option<&str>,
    referer: Option<&str>,
    origin: Option<&str>,
    headers: &BTreeMap<String, String>,
) -> (BTreeMap<String, String>, Option<String>) {
    let merged = headers_from_parts(user_agent, referer, origin, Some(headers));
    let formatted = format_http_header_fields(&merged);
    (merged, formatted)
}

pub fn is_forbidden_option_key(key: &str) -> bool {
    let normalized = key.trim().trim_start_matches("--");
    EMBEDDED_MPV_FORBIDDEN_OPTION_KEYS
        .iter()
        .any(|forbidden| forbidden.eq_ignore_ascii_case(normalized))
}

fn is_valid_option_key(key: &str) -> bool {
    let mut chars = key.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Parses `key=value` lines (one per line, optional leading `--`), strips
/// control characters, and rejects `EMBEDDED_MPV_FORBIDDEN_OPTION_KEYS` case-insensitively.
pub fn parse_and_filter_extra_options(raw: Option<&str>) -> FilteredExtraOptions {
    let mut result = FilteredExtraOptions::default();
    let Some(text) = raw else {
        return result;
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.contains('\0') {
            result.invalid_lines.push(line.to_string());
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            result.invalid_lines.push(line.to_string());
            continue;
        };
        let key = raw_key.trim().trim_start_matches("--");
        let val = raw_val.trim();
        if !is_valid_option_key(key) || val.is_empty() {
            result.invalid_lines.push(line.to_string());
            continue;
        }
        if is_forbidden_option_key(key) {
            let lower = key.to_ascii_lowercase();
            if !result.rejected_forbidden.contains(&lower) {
                result.rejected_forbidden.push(lower);
            }
            continue;
        }
        result.allowed.push((key.to_string(), val.to_string()));
    }

    result
}

/// Resolves `cacert.pem` from an explicit override, next to the running executable,
/// inside `<exe_dir>/resources/cacert.pem`, or in workspace `src-tauri/resources/cacert.pem`.
pub fn resolve_cacert_path(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = override_path {
        if path.is_file() {
            return Some(canonical_or_abs(path));
        }
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            for candidate in [
                exe_dir.join("cacert.pem"),
                exe_dir.join("resources").join("cacert.pem"),
            ] {
                if candidate.is_file() {
                    return Some(canonical_or_abs(&candidate));
                }
            }
            for ancestor in exe_dir.ancestors() {
                let candidate = ancestor.join("src-tauri").join("resources").join("cacert.pem");
                if candidate.is_file() {
                    return Some(canonical_or_abs(&candidate));
                }
            }
        }
    }

    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        for ancestor in Path::new(&manifest_dir).ancestors() {
            let candidate = ancestor.join("src-tauri").join("resources").join("cacert.pem");
            if candidate.is_file() {
                return Some(canonical_or_abs(&candidate));
            }
            let direct = ancestor.join("resources").join("cacert.pem");
            if direct.is_file() {
                return Some(canonical_or_abs(&direct));
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors() {
            let candidate = ancestor.join("src-tauri").join("resources").join("cacert.pem");
            if candidate.is_file() {
                return Some(canonical_or_abs(&candidate));
            }
        }
    }

    None
}

fn canonical_or_abs(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        // Avoid `\\?\` extended-length prefix for libmpv / ffmpeg C fopen compatibility.
        if let Ok(canon) = std::fs::canonicalize(path) {
            let s = canon.to_string_lossy();
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                return PathBuf::from(stripped);
            }
            return canon;
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(canon) = std::fs::canonicalize(path) {
            return canon;
        }
    }
    if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    }
}

/// Extracts the normalized lowercase host from an HTTP(S) or stream URL.
pub fn extract_url_host(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let after_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let authority = after_scheme
        .split(['/', '\\', '?', '#'])
        .next()
        .unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);
    if host_port.is_empty() {
        return None;
    }
    let host = if host_port.starts_with('[') {
        host_port
            .split_once(']')
            .map(|(inside, _)| &inside[1..])
            .unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    let normalized = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

pub fn is_trusted_insecure_tls_host(url: &str, trusted_hosts: &[String]) -> bool {
    let Some(url_host) = extract_url_host(url) else {
        return false;
    };
    if url_host.contains('*') {
        return false;
    }
    trusted_hosts.iter().any(|entry| {
        let trimmed = entry.trim();
        if trimmed.is_empty() || trimmed.contains('*') {
            return false;
        }
        let Some(host) = extract_url_host(trimmed) else {
            return false;
        };
        !host.contains('*') && url_host == host
    })
}

/// Returns `(tls-verify, ...)` options for a target stream URL.
pub fn build_tls_options(
    url: &str,
    trusted_insecure_tls_hosts: &[String],
    cacert_path: Option<&Path>,
) -> Vec<(&'static str, String)> {
    if is_trusted_insecure_tls_host(url, trusted_insecure_tls_hosts) {
        return vec![("tls-verify", "no".to_string())];
    }

    let mut opts = vec![("tls-verify", "yes".to_string())];
    if let Some(ca) = cacert_path {
        opts.push(("tls-ca-file", ca.to_string_lossy().into_owned()));
    }
    opts
}

pub fn build_session_init_options(
    hwdec: Option<&str>,
    cacert_path: Option<&Path>,
    extra_options: Option<&str>,
) -> (Vec<(String, String)>, FilteredExtraOptions) {
    build_session_init_options_with_reconnect(hwdec, cacert_path, extra_options, true)
}

pub fn build_session_init_options_with_reconnect(
    hwdec: Option<&str>,
    cacert_path: Option<&Path>,
    extra_options: Option<&str>,
    auto_reconnect: bool,
) -> (Vec<(String, String)>, FilteredExtraOptions) {
    let mut options = Vec::new();
    let hwdec_value = hwdec
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_HWDEC_MODE);
    options.push(("hwdec".to_string(), hwdec_value.to_string()));

    for (key, val) in EMBEDDED_MPV_NETWORK_DEFAULT_OPTIONS {
        if key == "demuxer-lavf-o" && !auto_reconnect {
            continue;
        }
        options.push((key.to_string(), val.to_string()));
    }

    options.push(("tls-verify".to_string(), "yes".to_string()));
    if let Some(ca) = cacert_path {
        options.push(("tls-ca-file".to_string(), ca.to_string_lossy().into_owned()));
    }

    let filtered = parse_and_filter_extra_options(extra_options);
    for (k, v) in &filtered.allowed {
        options.push((k.clone(), v.clone()));
    }

    (options, filtered)
}
