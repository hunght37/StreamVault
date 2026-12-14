use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct M3uHeader {
    pub attrs: BTreeMap<String, String>,
    pub raw: String,
    pub epg_urls: Vec<String>,
}

/// Returns the last segment (part after the final `'/'`) of the given URL.
pub fn get_filename_from_url(value: &str) -> String {
    if value.len() > 1 {
        if let Some(pos) = value.rfind('/') {
            return value[pos + 1..].to_string();
        }
    }
    "Untitled playlist".to_string()
}

/// Extracts deduplicated remote (`http://`/`https://`) EPG URLs from an `M3uHeader`.
pub fn extract_m3u_epg_urls(header: &M3uHeader) -> Vec<String> {
    if !header.epg_urls.is_empty() {
        return header.epg_urls.clone();
    }
    extract_m3u_epg_urls_from_attrs(&header.attrs)
}

pub(crate) fn parse_extm3u_header(line: &str) -> M3uHeader {
    let after = line.get("#EXTM3U".len()..).unwrap_or("").trim();
    let (attrs, _) = parse_m3u_attributes(after, false);
    let epg_urls = extract_m3u_epg_urls_from_attrs(&attrs);
    M3uHeader {
        attrs,
        raw: line.to_string(),
        epg_urls,
    }
}

pub(crate) fn extract_m3u_epg_urls_from_attrs(attrs: &BTreeMap<String, String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut urls = Vec::new();
    for key in ["x-tvg-url", "url-tvg", "tvg-url"] {
        if let Some(value) = attrs.get(key) {
            for candidate in value.split([',', ' ', '\t', '"', '\'']) {
                let trimmed = candidate.trim();
                if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
                    && seen.insert(trimmed.to_string())
                {
                    urls.push(trimmed.to_string());
                }
            }
        }
    }
    urls
}

/// Parses `key="val" key2='val2' key3=val3` attributes, stopping at an unquoted `,` if `stop_at_comma` is true.
pub(crate) fn parse_m3u_attributes(
    input: &str,
    stop_at_comma: bool,
) -> (BTreeMap<String, String>, String) {
    let mut attrs = BTreeMap::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if stop_at_comma && bytes[i] == b',' {
            return (attrs, input[i + 1..].to_string());
        }

        let key_start = i;
        while i < bytes.len()
            && bytes[i] != b'='
            && !bytes[i].is_ascii_whitespace()
            && !(stop_at_comma && bytes[i] == b',')
        {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if stop_at_comma && bytes[i] == b',' {
            return (attrs, input[i + 1..].to_string());
        }
        if bytes[i] != b'=' {
            continue;
        }

        let key = input[key_start..i].trim().to_ascii_lowercase();
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let value = if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            let val = input[val_start..i].to_string();
            if i < bytes.len() {
                i += 1;
            }
            val
        } else {
            let val_start = i;
            while i < bytes.len()
                && !bytes[i].is_ascii_whitespace()
                && !(stop_at_comma && bytes[i] == b',')
            {
                i += 1;
            }
            input[val_start..i].to_string()
        };

        if !key.is_empty() {
            attrs.insert(key, value);
        }
    }

    (attrs, String::new())
}
