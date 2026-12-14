mod url_parts;

use serde_json::{Map, Value};

pub use url_parts::{decode_fully, is_sensitive_key, REDACTED_VALUE};
use url_parts::{
    looks_like_search_params, looks_like_url, redact_query_string, redact_url_with,
};

const MAX_DEPTH_VALUE: &str = "[MaxDepth]";
const DEFAULT_MAX_DEPTH: usize = 6;
const DEFAULT_MAX_ARRAY_ITEMS: usize = 50;
const DEFAULT_MAX_OBJECT_KEYS: usize = 50;
const DEFAULT_MAX_STRING_LENGTH: usize = 2_000;

pub fn redact_url(raw: &str) -> String {
    redact_url_at_depth(raw, 0)
}

pub fn redact_value(value: &Value) -> Value {
    visit_value(value, 0)
}

pub fn redact_error(message: &str) -> String {
    visit_string(message, 0)
}

fn redact_url_at_depth(raw: &str, depth: usize) -> String {
    redact_url_with(raw, depth, visit_string, redact_embedded_pairs)
}

fn visit_value(value: &Value, depth: usize) -> Value {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
        Value::String(s) => Value::String(visit_string(s, depth)),
        Value::Array(items) => {
            if depth >= DEFAULT_MAX_DEPTH {
                return Value::String(MAX_DEPTH_VALUE.to_string());
            }
            let mut out: Vec<Value> = items
                .iter()
                .take(DEFAULT_MAX_ARRAY_ITEMS)
                .map(|item| visit_value(item, depth + 1))
                .collect();
            if items.len() > DEFAULT_MAX_ARRAY_ITEMS {
                out.push(Value::String(format!(
                    "[Truncated {} items]",
                    items.len() - DEFAULT_MAX_ARRAY_ITEMS
                )));
            }
            Value::Array(out)
        }
        Value::Object(map) => {
            if depth >= DEFAULT_MAX_DEPTH {
                return Value::String(MAX_DEPTH_VALUE.to_string());
            }
            let mut out = Map::new();
            for (k, v) in map.iter().take(DEFAULT_MAX_OBJECT_KEYS) {
                if is_sensitive_key(k) {
                    out.insert(k.clone(), redact_sensitive_value(v, depth + 1));
                } else {
                    out.insert(k.clone(), visit_value(v, depth + 1));
                }
            }
            if map.len() > DEFAULT_MAX_OBJECT_KEYS {
                out.insert(
                    "__truncatedKeys".to_string(),
                    Value::from(map.len() - DEFAULT_MAX_OBJECT_KEYS),
                );
            }
            Value::Object(out)
        }
    }
}

fn visit_string(input: &str, depth: usize) -> String {
    if depth >= DEFAULT_MAX_DEPTH {
        return MAX_DEPTH_VALUE.to_string();
    }
    let trimmed = input.trim();
    if (trimmed.starts_with('{') && trimmed.ends_with('}'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']'))
    {
        if let Ok(parsed) = serde_json::from_str::<Value>(trimmed) {
            return truncate_string(&visit_value(&parsed, depth + 1).to_string());
        }
    }
    if looks_like_url(trimmed) && !trimmed.contains(char::is_whitespace) {
        return truncate_string(&redact_url_at_depth(trimmed, depth));
    }
    if looks_like_search_params(trimmed) {
        return truncate_string(&redact_query_string(trimmed, depth, &visit_string));
    }
    let pairs_redacted = redact_embedded_pairs(input);
    truncate_string(&redact_embedded_urls(&pairs_redacted, depth))
}

fn redact_sensitive_value(value: &Value, depth: usize) -> Value {
    match value {
        Value::Array(items) => {
            if depth >= DEFAULT_MAX_DEPTH {
                return Value::String(MAX_DEPTH_VALUE.to_string());
            }
            let mut out: Vec<Value> = items
                .iter()
                .take(DEFAULT_MAX_ARRAY_ITEMS)
                .map(|item| redact_sensitive_value(item, depth + 1))
                .collect();
            if items.len() > DEFAULT_MAX_ARRAY_ITEMS {
                out.push(Value::String(format!(
                    "[Truncated {} items]",
                    items.len() - DEFAULT_MAX_ARRAY_ITEMS
                )));
            }
            Value::Array(out)
        }
        Value::Object(map) => {
            if depth >= DEFAULT_MAX_DEPTH {
                return Value::String(MAX_DEPTH_VALUE.to_string());
            }
            let mut out = Map::new();
            for (k, v) in map.iter().take(DEFAULT_MAX_OBJECT_KEYS) {
                out.insert(k.clone(), redact_sensitive_value(v, depth + 1));
            }
            if map.len() > DEFAULT_MAX_OBJECT_KEYS {
                out.insert(
                    "__truncatedKeys".to_string(),
                    Value::from(map.len() - DEFAULT_MAX_OBJECT_KEYS),
                );
            }
            Value::Object(out)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            Value::String(REDACTED_VALUE.to_string())
        }
    }
}

fn redact_embedded_urls(input: &str, depth: usize) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(rel) = input[cursor..].find("://") {
        let sep = cursor + rel;
        let scheme_start = input[cursor..sep]
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || "+.-".contains(c)))
            .map_or(cursor, |p| cursor + p + 1);
        if scheme_start == sep {
            out.push_str(&input[cursor..sep + 3]);
            cursor = sep + 3;
            continue;
        }
        out.push_str(&input[cursor..scheme_start]);
        let end = input[sep + 3..]
            .find(|c: char| c.is_whitespace() || "\"'<>".contains(c))
            .map_or(input.len(), |p| sep + 3 + p);
        let candidate = &input[scheme_start..end];
        out.push_str(&redact_url_at_depth(candidate, depth));
        cursor = end;
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_embedded_pairs(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphabetic() {
            let is_boundary =
                i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if is_boundary {
                let mut key_end = i;
                while key_end < bytes.len()
                    && (bytes[key_end].is_ascii_alphanumeric() || b"_.-".contains(&bytes[key_end]))
                {
                    key_end += 1;
                }
                let key = &input[i..key_end];
                let mut sep_end = key_end;
                while sep_end < bytes.len() && bytes[sep_end].is_ascii_whitespace() {
                    sep_end += 1;
                }
                if sep_end < bytes.len() && (bytes[sep_end] == b'=' || bytes[sep_end] == b':') {
                    let sep_char = bytes[sep_end] as char;
                    sep_end += 1;
                    while sep_end < bytes.len() && bytes[sep_end] == b' ' {
                        sep_end += 1;
                    }
                    if is_sensitive_key(key)
                        && sep_end < bytes.len()
                        && !input[key_end..].starts_with("://")
                    {
                        out.push_str(&input[i..sep_end]);
                        out.push_str(REDACTED_VALUE);
                        let mut val_end = sep_end;
                        if input[val_end..].to_ascii_lowercase().starts_with("bearer ") {
                            val_end += 7;
                        }
                        let stop_chars = if sep_char == '=' {
                            "& \t\r\n,;"
                        } else {
                            ";,\r\n"
                        };
                        while val_end < bytes.len() && !stop_chars.contains(bytes[val_end] as char)
                        {
                            val_end += 1;
                        }
                        i = val_end;
                        continue;
                    }
                }
            }
        }
        let ch = input[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn truncate_string(value: &str) -> String {
    let char_count = value.chars().count();
    if char_count <= DEFAULT_MAX_STRING_LENGTH {
        return value.to_string();
    }
    let prefix: String = value.chars().take(DEFAULT_MAX_STRING_LENGTH).collect();
    let omitted = char_count - DEFAULT_MAX_STRING_LENGTH;
    format!("{prefix}[Truncated {omitted} chars]")
}
