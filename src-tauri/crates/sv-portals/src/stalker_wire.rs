use std::collections::BTreeMap;

use serde_json::Value;
use url::Url;

use crate::hash::sha1_hex_upper;
use crate::stalker_identity::{normalize_stalker_serial_number, STALKER_MAG_USER_AGENT};

const STALKER_CFDUID_LENGTH: usize = 32;
const STALKER_SERIAL_CFDUID_SUFFIX: &str = "e030245495acd6ebfc1";

pub fn generate_prehash(mac_address: &str) -> String {
    sha1_hex_upper(&mac_address.to_ascii_uppercase())
}

pub fn build_stalker_serial_cfduid(serial_number: &str) -> String {
    let prefix: String = serial_number
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect();
    let combined = format!("{prefix}{STALKER_SERIAL_CFDUID_SUFFIX}");
    let mut out: String = combined.chars().take(STALKER_CFDUID_LENGTH).collect();
    while out.len() < STALKER_CFDUID_LENGTH {
        out.push('0');
    }
    out
}

pub fn build_stalker_cookie(mac_address: &str, effective_serial: Option<&str>) -> String {
    let mut parts = vec![
        format!("mac={mac_address}"),
        "stb_lang=en_US@rg=dezzzz".to_string(),
        "timezone=Europe/Berlin".to_string(),
    ];
    if let Some(sn) = effective_serial {
        parts.push(format!("__cfduid={}", build_stalker_serial_cfduid(sn)));
    }
    parts.join("; ")
}

pub fn build_stalker_identity_headers_and_params(
    mac_address: &str,
    params: &BTreeMap<String, String>,
    token: Option<&str>,
    serial_number: Option<&str>,
) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let effective_serial = normalize_stalker_serial_number(serial_number);
    let mut request_params = params.clone();

    let is_profile = request_params.get("type").map(String::as_str) == Some("stb")
        && request_params.get("action").map(String::as_str) == Some("get_profile");

    if !is_profile {
        request_params.remove("sn");
    } else {
        if let Some(sn) = &effective_serial {
            request_params.insert("sn".to_string(), sn.clone());
        } else {
            request_params.remove("sn");
        }
        if let Some(metrics_str) = request_params.get("metrics").cloned() {
            if let Ok(Value::Object(mut obj)) = serde_json::from_str::<Value>(&metrics_str) {
                if let Some(sn) = &effective_serial {
                    obj.insert("sn".to_string(), Value::String(sn.clone()));
                } else {
                    obj.remove("sn");
                }
                if let Ok(serialized) = serde_json::to_string(&Value::Object(obj)) {
                    request_params.insert("metrics".to_string(), serialized);
                }
            }
        }
    }

    let mut headers = BTreeMap::new();
    if !mac_address.trim().is_empty() {
        headers.insert(
            "Cookie".to_string(),
            build_stalker_cookie(mac_address, effective_serial.as_deref()),
        );
    }
    headers.insert("User-Agent".to_string(), STALKER_MAG_USER_AGENT.to_string());
    headers.insert("X-User-Agent".to_string(), STALKER_MAG_USER_AGENT.to_string());
    headers.insert("Accept".to_string(), "*/*".to_string());
    headers.insert("Connection".to_string(), "keep-alive".to_string());
    headers.insert("Accept-Language".to_string(), "en-US,en;q=0.9".to_string());

    if is_profile {
        if let Some(sn) = &effective_serial {
            headers.insert("SN".to_string(), sn.clone());
        }
    }
    if let Some(tok) = token.map(str::trim).filter(|s| !s.is_empty()) {
        headers.insert("Authorization".to_string(), format!("Bearer {tok}"));
    }

    (request_params, headers)
}

/// Wire encoding for Stalker `cmd` parameter: preserves `%` and WHATWG safe query chars,
/// percent-encoding `&`, `#`, `;`, spaces, quotes, and non-ASCII bytes.
pub fn encode_stalker_cmd_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for ch in value.chars() {
        let is_safe = ch.is_ascii_alphanumeric()
            || matches!(
                ch,
                '-' | '_'
                    | '.'
                    | '~'
                    | '!'
                    | '*'
                    | '('
                    | ')'
                    | '/'
                    | ':'
                    | '?'
                    | '@'
                    | '$'
                    | ','
                    | '+'
                    | '='
                    | '['
                    | ']'
                    | '%'
            );
        if is_safe {
            encoded.push(ch);
        } else {
            let mut buf = [0u8; 4];
            for &b in ch.encode_utf8(&mut buf).as_bytes() {
                encoded.push_str(&format!("%{b:02X}"));
            }
        }
    }
    encoded
}

pub fn build_stalker_request_url(
    portal_url: &str,
    request_params: &BTreeMap<String, String>,
) -> Option<String> {
    let parsed = Url::parse(portal_url).ok()?;
    let origin = parsed.origin().ascii_serialization();
    let path = parsed.path();
    let mut query_parts = Vec::with_capacity(request_params.len() + 1);
    for (k, v) in request_params {
        if k == "cmd" {
            query_parts.push(format!("cmd={}", encode_stalker_cmd_value(v)));
        } else {
            let enc: String = url::form_urlencoded::byte_serialize(v.as_bytes())
                .collect::<String>()
                .replace('+', "%20");
            query_parts.push(format!("{k}={enc}"));
        }
    }
    if !request_params.contains_key("JsHttpRequest") {
        query_parts.push("JsHttpRequest=1-xml".to_string());
    }
    Some(format!("{origin}{path}?{}", query_parts.join("&")))
}

/// Checks whether a stream URL shares the portal's hostname without an `https -> http` downgrade.
pub fn is_stalker_stream_credential_safe(portal_url: &str, stream_url: &str) -> bool {
    let (Ok(portal), Ok(stream)) = (Url::parse(portal_url), Url::parse(stream_url)) else {
        return false;
    };
    if !matches!(stream.scheme(), "http" | "https") {
        return false;
    }
    let norm = |u: &Url| {
        u.host_str()
            .unwrap_or("")
            .trim_end_matches('.')
            .to_ascii_lowercase()
    };
    if norm(&portal) != norm(&stream) {
        return false;
    }
    !(portal.scheme() == "https" && stream.scheme() == "http")
}
