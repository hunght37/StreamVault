use url::Url;

pub const REDACTED_VALUE: &str = "[Redacted]";
const MAX_DECODE_ROUNDS: usize = 4;

const SENSITIVE_KEY_NAMES: &[&str] = &[
    "apikey",
    "auth",
    "authorization",
    "cookie",
    "credentials",
    "deviceid",
    "deviceid1",
    "deviceid2",
    "embeddedmpvextraoptions",
    "login",
    "mac",
    "macaddress",
    "mpvplayerarguments",
    "passwd",
    "password",
    "prehash",
    "pwd",
    "secret",
    "serialnumber",
    "setcookie",
    "signature",
    "signature1",
    "signature2",
    "sn",
    "stalkersessionidentity",
    "token",
    "username",
    "vlcplayerarguments",
];

const SENSITIVE_KEY_SUFFIXES: &[&str] = &[
    "apikey",
    "authorization",
    "cookie",
    "deviceid",
    "deviceid1",
    "deviceid2",
    "macaddress",
    "passwd",
    "password",
    "prehash",
    "secret",
    "serialnumber",
    "signature",
    "signature1",
    "signature2",
    "stalkersessionidentity",
    "token",
    "username",
];

const XTREAM_CREDENTIAL_SEGMENTS: &[&str] = &["live", "movie", "series", "timeshift"];

pub fn decode_fully(value: &str) -> String {
    let mut current = value.to_string();
    for _ in 0..MAX_DECODE_ROUNDS {
        if !current.contains('%') {
            break;
        }
        let Some(decoded) = percent_decode_once(&current) else {
            break;
        };
        if decoded == current {
            break;
        }
        current = decoded;
    }
    current
}

fn percent_decode_once(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn is_sensitive_key(key: &str) -> bool {
    let normalized: String = decode_fully(key)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if normalized.is_empty() {
        return false;
    }
    SENSITIVE_KEY_NAMES.contains(&normalized.as_str())
        || SENSITIVE_KEY_SUFFIXES.iter().any(|s| normalized.ends_with(s))
}

pub fn looks_like_url(s: &str) -> bool {
    let trimmed = s.trim();
    let Some((scheme, _)) = trimmed.split_once("://") else {
        return false;
    };
    !scheme.is_empty()
        && scheme.bytes().enumerate().all(|(i, b)| {
            b.is_ascii_alphabetic() || (i > 0 && (b.is_ascii_digit() || b"+.-".contains(&b)))
        })
}

pub fn looks_like_search_params(s: &str) -> bool {
    !s.is_empty()
        && !s.contains(char::is_whitespace)
        && s.split('&')
            .all(|pair| pair.split_once('=').is_some_and(|(k, _)| !k.is_empty()))
}

pub fn redact_url_with<F>(raw: &str, depth: usize, visit_str: F, fallback: impl FnOnce(&str) -> String) -> String
where
    F: Fn(&str, usize) -> String,
{
    let Ok(mut parsed) = Url::parse(raw.trim()) else {
        return fallback(raw);
    };

    let _ = parsed.set_username("");
    let _ = parsed.set_password(None);

    let redacted_path = mask_xtream_path(parsed.path());
    let redacted_query = parsed
        .query()
        .map(|q| redact_query_string(q, depth, &visit_str));
    let redacted_fragment = parsed.fragment().map(|f| {
        if looks_like_search_params(f) {
            redact_query_string(f, depth, &visit_str)
        } else {
            f.to_string()
        }
    });

    let mut out = String::new();
    out.push_str(parsed.scheme());
    out.push_str("://");
    if let Some(host) = parsed.host_str() {
        out.push_str(host);
    }
    if let Some(port) = parsed.port() {
        out.push(':');
        out.push_str(&port.to_string());
    }
    out.push_str(&redacted_path);
    if let Some(q) = redacted_query {
        if !q.is_empty() {
            out.push('?');
            out.push_str(&q);
        }
    }
    if let Some(f) = redacted_fragment {
        if !f.is_empty() {
            out.push('#');
            out.push_str(&f);
        }
    }
    out
}

pub fn mask_xtream_path(path: &str) -> String {
    let raw_segments: Vec<&str> = path.split('/').collect();
    let mut whole: Vec<(String, usize)> = Vec::with_capacity(raw_segments.len());
    let mut split: Vec<(String, usize)> = Vec::new();

    for (owner, raw) in raw_segments.iter().enumerate() {
        let decoded = decode_fully(raw);
        for sub in decoded.split('/') {
            split.push((sub.to_string(), owner));
        }
        whole.push((decoded, owner));
    }

    let mut masked_owners = vec![false; raw_segments.len()];
    for parts in [&whole, &split] {
        for idx in 0..parts.len() {
            if idx + 2 < parts.len() {
                let marker = parts[idx].0.to_ascii_lowercase();
                if XTREAM_CREDENTIAL_SEGMENTS.contains(&marker.as_str())
                    && !parts[idx + 1].0.is_empty()
                    && !parts[idx + 2].0.is_empty()
                {
                    masked_owners[parts[idx + 1].1] = true;
                    masked_owners[parts[idx + 2].1] = true;
                }
            }
        }
    }

    raw_segments
        .iter()
        .enumerate()
        .map(|(i, seg)| if masked_owners[i] { REDACTED_VALUE } else { *seg })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn redact_query_string<F>(query: &str, depth: usize, visit_str: &F) -> String
where
    F: Fn(&str, usize) -> String,
{
    query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| match part.split_once('=') {
            Some((k, v)) => {
                if is_sensitive_key(k) {
                    format!("{k}={REDACTED_VALUE}")
                } else {
                    let decoded_v = decode_fully(v);
                    if looks_like_url(&decoded_v) {
                        format!("{k}={}", visit_str(&decoded_v, depth + 1))
                    } else {
                        format!("{k}={v}")
                    }
                }
            }
            None => part.to_string(),
        })
        .collect::<Vec<_>>()
        .join("&")
}
