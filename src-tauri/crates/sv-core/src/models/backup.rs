use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::playlist::{HiddenStalkerCategories, XtreamContentType};

pub const BACKUP_MANIFEST_KIND: &str = "streamvault-playlist-backup";
pub const BACKUP_MANIFEST_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSettings {
    #[serde(default)]
    pub epg_urls: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub kind: String,
    pub version: u32,
    pub exported_at: String,
    pub include_secrets: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<BackupSettings>,
    #[serde(default)]
    pub playlists: Vec<BackupPlaylistEntry>,
}

impl Default for BackupManifest {
    fn default() -> Self {
        Self {
            kind: BACKUP_MANIFEST_KIND.to_string(),
            version: BACKUP_MANIFEST_VERSION,
            exported_at: String::new(),
            include_secrets: false,
            settings: None,
            playlists: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "portalType", rename_all = "lowercase")]
pub enum BackupPlaylistEntry {
    #[serde(rename_all = "camelCase")]
    M3u {
        exported_id: String,
        title: String,
        auto_refresh: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        auto_import_epg: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        epg_urls: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        manual_epg_urls: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        disabled_epg_urls: Option<Vec<String>>,
        source: M3uBackupSource,
        user_state: M3uBackupUserState,
    },
    #[serde(rename_all = "camelCase")]
    Xtream {
        exported_id: String,
        title: String,
        auto_refresh: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        xtream_content_types: Option<Vec<XtreamContentType>>,
        connection: XtreamBackupConnection,
        user_state: XtreamBackupUserState,
    },
    #[serde(rename_all = "camelCase")]
    Stalker {
        exported_id: String,
        title: String,
        auto_refresh: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<i64>,
        connection: StalkerBackupConnection,
        user_state: StalkerBackupUserState,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct M3uBackupSource {
    pub kind: String,
    pub raw_m3u: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path_hint: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct M3uBackupUserState {
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub recently_viewed: Vec<Value>,
    #[serde(default)]
    pub hidden_group_titles: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked_group_titles: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XtreamBackupConnection {
    pub server_url: String,
    pub username: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XtreamBackupUserState {
    #[serde(default)]
    pub hidden_categories: Vec<Value>,
    #[serde(default)]
    pub favorites: Vec<Value>,
    #[serde(default)]
    pub recently_viewed: Vec<Value>,
    #[serde(default)]
    pub playback_positions: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_pins: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked_categories: Option<Vec<Value>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerBackupConnection {
    pub portal_url: String,
    pub mac_address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_full_stalker_portal: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_serial_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_device_id1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_device_id2: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_signature1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_signature2: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerBackupUserState {
    #[serde(default)]
    pub favorites: Vec<Value>,
    #[serde(default)]
    pub recently_viewed: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback_positions: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_categories: Option<HiddenStalkerCategories>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked_categories: Option<Vec<Value>>,
}
