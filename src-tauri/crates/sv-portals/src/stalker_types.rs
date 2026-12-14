use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sv_core::{AppError, Playlist};

use crate::stalker_identity::{stalker_session_fingerprint, StalkerIdentity};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerConfig {
    pub portal_url: String,
    pub mac_address: String,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub identity: StalkerIdentity,
    #[serde(default)]
    pub is_full_portal: Option<bool>,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub session_identity: Option<String>,
    #[serde(default)]
    pub watchdog_timeout: Option<u32>,
    #[serde(default)]
    pub timeslot: Option<u32>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub referrer: Option<String>,
}

impl StalkerConfig {
    pub fn from_playlist(p: &Playlist) -> Result<Self, AppError> {
        let portal_url = p
            .portal_url
            .as_deref()
            .or(p.url.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::validation("Stalker portal URL is required"))?
            .to_string();
        let mac_address = p
            .mac_address
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::validation("Stalker MAC address is required"))?
            .to_string();

        Ok(Self {
            portal_url,
            mac_address,
            username: p.username.clone(),
            password: p.password.clone(),
            identity: StalkerIdentity {
                serial_number: p.stalker_serial_number.clone(),
                device_id1: p.stalker_device_id1.clone(),
                device_id2: p.stalker_device_id2.clone(),
                signature1: p.stalker_signature1.clone(),
                signature2: p.stalker_signature2.clone(),
            },
            is_full_portal: p.is_full_stalker_portal,
            token: p.stalker_token.clone(),
            session_identity: p.stalker_session_identity.clone(),
            watchdog_timeout: p.stalker_watchdog_timeout,
            timeslot: p.stalker_timeslot,
            user_agent: p.user_agent.clone(),
            origin: p.origin.clone(),
            referrer: p.referrer.clone(),
        })
    }

    pub fn fingerprint(&self) -> String {
        stalker_session_fingerprint(
            Some(&self.portal_url),
            Some(&self.mac_address),
            &self.identity,
            self.username.as_deref(),
            self.password.as_deref(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerDiscoveryResult {
    pub portal_url: String,
    pub is_full_portal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerAuthResult {
    pub token: String,
    pub session_identity: String,
    pub reused_stored_token: bool,
    pub watchdog_timeout_seconds: u32,
    pub timeslot_seconds: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_info: Option<sv_core::StalkerAccountInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerResolvedStream {
    pub stream_url: String,
    pub headers: BTreeMap<String, String>,
}
