use std::collections::BTreeMap;

use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::Engine;
use serde_json::Value;
use sv_core::ChannelDrm;

const KODIPROP_PREFIX: &str = "#kodiprop:";
const LICENSE_TYPE_PROP: &str = "inputstream.adaptive.license_type";
const LICENSE_KEY_PROP: &str = "inputstream.adaptive.license_key";
const DRM_LEGACY_PROP: &str = "inputstream.adaptive.drm_legacy";

const BASE64_INDIFFERENT: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// Returns `true` when `license_type` identifies ClearKey (`clearkey` or `org.w3.clearkey`).
pub fn is_clear_key_license_type(license_type: &str) -> bool {
    matches!(
        license_type.trim().to_ascii_lowercase().as_str(),
        "clearkey" | "org.w3.clearkey"
    )
}

/// Extracts `#KODIPROP` DRM configuration from a channel's raw M3U block.
/// Returns `None` when no DRM-related `#KODIPROP` directives are present.
pub fn extract_drm_from_raw(raw: Option<&str>) -> Option<ChannelDrm> {
    let props = collect_kodiprop_values(raw?);
    if props.is_empty() {
        return None;
    }

    let mut license_type = props
        .get(LICENSE_TYPE_PROP)
        .map(|v| v.trim().to_string())
        .unwrap_or_default();
    let mut license_key = props
        .get(LICENSE_KEY_PROP)
        .map(|v| v.trim().to_string())
        .unwrap_or_default();

    if let Some(drm_legacy) = props.get(DRM_LEGACY_PROP).map(|v| v.trim()) {
        if !drm_legacy.is_empty() && (license_type.is_empty() || license_key.is_empty()) {
            let (legacy_type, legacy_key) = drm_legacy
                .split_once('|')
                .map(|(t, k)| (t.trim(), k.trim()))
                .unwrap_or((drm_legacy, ""));
            if license_type.is_empty() {
                license_type = legacy_type.to_string();
            }
            if license_key.is_empty() {
                license_key = legacy_key.to_string();
            }
        }
    }

    if license_type.is_empty() && license_key.is_empty() {
        return None;
    }

    let normalized_type = license_type.to_ascii_lowercase();
    let clear_keys = if is_clear_key_license_type(&normalized_type) || normalized_type.is_empty() {
        parse_clear_keys(&license_key)
    } else {
        None
    };

    if let Some(keys) = clear_keys {
        Some(ChannelDrm {
            license_type: if normalized_type.is_empty() {
                "clearkey".to_string()
            } else {
                normalized_type
            },
            supported: true,
            clear_keys: Some(keys),
        })
    } else {
        Some(ChannelDrm {
            license_type: normalized_type,
            supported: false,
            clear_keys: None,
        })
    }
}

fn collect_kodiprop_values(raw: &str) -> BTreeMap<String, String> {
    let mut props = BTreeMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some(rest) = strip_ascii_prefix_ignore_case(trimmed, KODIPROP_PREFIX) else {
            continue;
        };
        let Some((name, value)) = rest.split_once('=') else {
            continue;
        };
        let name_trimmed = name.trim();
        if name_trimmed.is_empty() {
            continue;
        }
        let lower_name = name_trimmed.to_ascii_lowercase();
        if matches!(
            lower_name.as_str(),
            LICENSE_TYPE_PROP | LICENSE_KEY_PROP | DRM_LEGACY_PROP
        ) {
            props.insert(lower_name, value.trim().to_string());
        }
    }
    props
}

fn strip_ascii_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

fn parse_clear_keys(value: &str) -> Option<BTreeMap<String, String>> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('{') {
        parse_clear_keys_from_json(trimmed)
    } else {
        parse_clear_keys_from_pairs(trimmed)
    }
}

fn parse_clear_keys_from_pairs(value: &str) -> Option<BTreeMap<String, String>> {
    let mut keys = BTreeMap::new();
    for pair in value.split(',') {
        let (kid, key) = pair.split_once(':')?;
        if key.contains(':') {
            return None;
        }
        let kid_hex = normalize_key_component(kid)?;
        let key_hex = normalize_key_component(key)?;
        keys.insert(kid_hex, key_hex);
    }
    if keys.is_empty() {
        None
    } else {
        Some(keys)
    }
}

fn parse_clear_keys_from_json(value: &str) -> Option<BTreeMap<String, String>> {
    let parsed: Value = serde_json::from_str(value).ok()?;
    let obj = parsed.as_object()?;
    if let Some(entries) = obj.get("keys").and_then(Value::as_array) {
        parse_w3c_clearkey_license(entries)
    } else {
        parse_clearkey_map(obj)
    }
}

fn parse_w3c_clearkey_license(entries: &[Value]) -> Option<BTreeMap<String, String>> {
    let mut keys = BTreeMap::new();
    for entry in entries {
        let obj = entry.as_object()?;
        let kid = obj.get("kid").and_then(Value::as_str)?;
        let k = obj.get("k").and_then(Value::as_str)?;
        let kid_hex = normalize_key_component(kid)?;
        let key_hex = normalize_key_component(k)?;
        keys.insert(kid_hex, key_hex);
    }
    if keys.is_empty() {
        None
    } else {
        Some(keys)
    }
}

fn parse_clearkey_map(obj: &serde_json::Map<String, Value>) -> Option<BTreeMap<String, String>> {
    let mut keys = BTreeMap::new();
    for (kid, val) in obj {
        let key = val.as_str()?;
        let kid_hex = normalize_key_component(kid)?;
        let key_hex = normalize_key_component(key)?;
        keys.insert(kid_hex, key_hex);
    }
    if keys.is_empty() {
        None
    } else {
        Some(keys)
    }
}

fn normalize_key_component(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let compact: String = trimmed
        .chars()
        .filter(|&c| c != '-')
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if compact.len() == 32 && compact.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(compact);
    }
    base64_to_hex(trimmed)
}

fn base64_to_hex(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut eq_count = 0usize;
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'=' {
            eq_count += 1;
            if eq_count > 2 || idx + 1 + (2 - eq_count) < bytes.len() && bytes[idx + 1..].iter().any(|&c| c != b'=') {
                return None;
            }
        } else if eq_count > 0
            || !(b.is_ascii_alphanumeric() || b == b'_' || b == b'+' || b == b'/' || b == b'-')
        {
            return None;
        }
    }
    if bytes.is_empty() {
        return None;
    }

    let normalized: String = value
        .chars()
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            other => other,
        })
        .collect();

    let decoded = BASE64_INDIFFERENT.decode(normalized.as_bytes()).ok()?;
    if decoded.len() != 16 {
        return None;
    }
    Some(encode_lower_hex(&decoded))
}

fn encode_lower_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
