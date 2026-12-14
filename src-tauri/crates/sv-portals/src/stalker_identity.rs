use serde::{Deserialize, Serialize};
use url::Url;

use crate::hash::{md5_hex_upper, sha256_hex_upper};

pub const INFOMIR_MAC_OUI: &str = "00:1A:79";
pub const LEGACY_DEFAULT_STALKER_SERIAL: &str = "BEDACD4569BAF";
const STALKER_DEVICE_ID2_SALT: &str = "stalker";

pub const STALKER_MAG_USER_AGENT: &str =
    "Mozilla/5.0 (QtEmbedded; U; Linux; C) AppleWebKit/533.3 (KHTML, like Gecko) MAG250";
pub const STALKER_STREAM_USER_AGENT: &str = "KSPlayer";

pub const STALKER_STB_PROFILE_PARAMS: [(&str, &str); 8] = [
    (
        "ver",
        "ImageDescription: 0.2.18-r14-pub-250; ImageDate: Fri Jan 15 15:20:44 EET 2016; PORTAL version: 5.6.0; API Version: JS API version: 328; STB API version: 134; Player Engine version: 0x566",
    ),
    ("stb_type", "MAG250"),
    ("hw_version", "1.7-BD-00"),
    ("image_version", "218"),
    ("client_type", "STB"),
    ("num_banks", "2"),
    ("video_out", "hdmi"),
    ("hd", "1"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerIdentity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id2: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature2: Option<String>,
}

impl StalkerIdentity {
    pub fn normalized(&self) -> Self {
        Self {
            serial_number: normalize_stalker_serial_number(self.serial_number.as_deref()),
            device_id1: normalize_identity_value(self.device_id1.as_deref()),
            device_id2: normalize_identity_value(self.device_id2.as_deref()),
            signature1: normalize_identity_value(self.signature1.as_deref()),
            signature2: normalize_identity_value(self.signature2.as_deref()),
        }
    }
}

/// Canonicalizes a MAC address to uppercase colon format `XX:XX:XX:XX:XX:XX`.
pub fn normalize_mac(value: &str) -> Option<String> {
    let digits: String = value
        .chars()
        .filter(|c| !matches!(c, ' ' | '\t' | '\r' | '\n' | ':' | '.' | '-'))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if digits.len() != 12 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!(
        "{}:{}:{}:{}:{}:{}",
        &digits[0..2],
        &digits[2..4],
        &digits[4..6],
        &digits[6..8],
        &digits[8..10],
        &digits[10..12]
    ))
}

/// Returns `true` when the normalized MAC sits in Infomir's `00:1A:79` OUI.
pub fn has_infomir_mac_oui(value: &str) -> bool {
    normalize_mac(value).is_some_and(|mac| mac.starts_with("00:1A:79:"))
}

pub fn normalize_identity_value(value: Option<&str>) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
}

pub fn normalize_stalker_serial_number(value: Option<&str>) -> Option<String> {
    let trimmed = normalize_identity_value(value)?;
    if trimmed.eq_ignore_ascii_case(LEGACY_DEFAULT_STALKER_SERIAL) {
        None
    } else {
        Some(trimmed)
    }
}

/// Derives StbEmu-style `(device_id1, device_id2)` from a valid MAC.
pub fn derive_device_ids_from_mac(mac_address: &str) -> Option<(String, String)> {
    let normalized = normalize_mac(mac_address)?;
    let id1 = sha256_hex_upper(&normalized);
    let id2 = sha256_hex_upper(&format!("{normalized}{STALKER_DEVICE_ID2_SALT}"));
    Some((id1, id2))
}

/// Derives StbEmu-style 13-char uppercase MD5 serial number from a valid MAC.
pub fn derive_serial_number_from_mac(mac_address: &str) -> Option<String> {
    let normalized = normalize_mac(mac_address)?;
    let digest = md5_hex_upper(&normalized);
    Some(digest[..13].to_string())
}

/// JSON-encoded tuple of MAC + identity fields so delimiter collisions cannot alias tuples.
pub fn stalker_identity_fingerprint(mac_address: Option<&str>, identity: &StalkerIdentity) -> String {
    let tuple = [
        normalize_identity_value(mac_address).unwrap_or_default(),
        normalize_identity_value(identity.serial_number.as_deref()).unwrap_or_default(),
        normalize_identity_value(identity.device_id1.as_deref()).unwrap_or_default(),
        normalize_identity_value(identity.device_id2.as_deref()).unwrap_or_default(),
        normalize_identity_value(identity.signature1.as_deref()).unwrap_or_default(),
        normalize_identity_value(identity.signature2.as_deref()).unwrap_or_default(),
    ];
    serde_json::to_string(&tuple).unwrap_or_default()
}

/// Canonical session fingerprint: `[endpoint, identity_fingerprint, username, password]`.
pub fn stalker_session_fingerprint(
    portal_url: Option<&str>,
    mac_address: Option<&str>,
    identity: &StalkerIdentity,
    username: Option<&str>,
    password: Option<&str>,
) -> String {
    let endpoint = portal_endpoint(portal_url);
    let id_fp = stalker_identity_fingerprint(mac_address, identity);
    let tuple = [
        endpoint,
        id_fp,
        username.unwrap_or("").to_string(),
        password.unwrap_or("").to_string(),
    ];
    serde_json::to_string(&tuple).unwrap_or_default()
}

fn portal_endpoint(portal_url: Option<&str>) -> String {
    let Some(raw) = portal_url else {
        return String::new();
    };
    let Ok(parsed) = Url::parse(raw) else {
        return raw.to_string();
    };
    let origin = parsed.origin().ascii_serialization();
    let path = parsed.path().trim_end_matches('/');
    let endpoint = format!("{origin}{path}");
    if !parsed.username().is_empty() || parsed.password().is_some() {
        serde_json::to_string(&[
            endpoint.as_str(),
            parsed.username(),
            parsed.password().unwrap_or(""),
        ])
        .unwrap_or(endpoint)
    } else {
        endpoint
    }
}
