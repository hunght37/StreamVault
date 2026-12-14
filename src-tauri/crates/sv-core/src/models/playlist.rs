use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlaylistType {
    Xtream,
    Stalker,
    M3uFile,
    M3uText,
    M3uUrl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum XtreamContentType {
    Live,
    #[serde(rename = "movies", alias = "movie")]
    Movies,
    Series,
}

impl XtreamContentType {
    pub const fn as_category_type(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Movies => "movies",
            Self::Series => "series",
        }
    }

    pub const fn as_content_type(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Movies => "movie",
            Self::Series => "series",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum XtreamCatalogItemType {
    Live,
    Movie,
    Series,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerAccountInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expire_date: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tariff_plan_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenStalkerCategories {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub itv: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vod: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    #[serde(rename = "_id", alias = "id")]
    pub id: String,
    pub title: String,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub playlist_type: Option<PlaylistType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_raw_m3u: Option<String>,
    #[serde(default)]
    pub import_date: String,
    #[serde(default)]
    pub last_usage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorites: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<Value>,
    #[serde(default)]
    pub count: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epg_urls: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_epg_urls: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual_epg_urls: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_epg_urls: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_import_epg: Option<bool>,
    #[serde(default)]
    pub auto_refresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_date: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_state: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_temporary: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac_address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portal_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recently_viewed: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_full_stalker_portal: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_timezone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xtream_content_types: Option<Vec<XtreamContentType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_session_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_watchdog_timeout: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_timeslot: Option<u32>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalker_account_info: Option<StalkerAccountInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_stalker_categories: Option<HiddenStalkerCategories>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_group_titles: Option<Vec<String>>,
}
