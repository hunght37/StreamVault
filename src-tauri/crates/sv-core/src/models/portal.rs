use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::models::channel::{ChannelDrm, PlaybackStreamSourceKind};
use crate::models::dvr::DvrSource;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbOperationEvent {
    pub operation_id: String,
    pub phase: String,
    pub processed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedStreamInfo {
    pub stream_url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drm: Option<ChannelDrm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_kind: Option<PlaybackStreamSourceKind>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedPortalPlayback {
    pub stream_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_fresh_stream_url: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_auto_ts_url: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_live: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_time: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drm: Option<ChannelDrm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_kind: Option<PlaybackStreamSourceKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VodAlternativeSource {
    pub playlist_id: String,
    pub playlist_title: String,
    pub content_id: i64,
    pub xtream_id: i64,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_url: Option<String>,
}

/// Provider-neutral DVR stream resolver so `sv-media` never depends on `sv-portals`.
pub trait DvrStreamResolver: Send + Sync {
    fn resolve_dvr_stream<'a>(
        &'a self,
        source: &'a DvrSource,
    ) -> BoxFuture<'a, Result<ResolvedStreamInfo, AppError>>;
}

/// Provider-neutral VOD stream resolver so `sv-media` never depends on `sv-portals`.
pub trait VodSourceResolver: Send + Sync {
    fn resolve_vod_stream<'a>(
        &'a self,
        playlist_id: &'a str,
        content_id: i64,
    ) -> BoxFuture<'a, Result<ResolvedStreamInfo, AppError>>;
}

/// Combined provider-neutral resolver contract implemented in `src-tauri` over `sv-portals`.
pub trait PortalStreamResolver: DvrStreamResolver + VodSourceResolver + Send + Sync {}

impl<T: DvrStreamResolver + VodSourceResolver + Send + Sync> PortalStreamResolver for T {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StoragePartKind {
    Xtream,
    M3u,
    Stalker,
    Epg,
    Tmdb,
    Personal,
    Downloads,
    ImageCache,
    DbFree,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePartItem {
    pub id: String,
    pub label: String,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePart {
    pub kind: StoragePartKind,
    pub bytes: u64,
    pub estimated: bool,
    pub items: Vec<StoragePartItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsage {
    pub measured_at: u64,
    pub database_bytes: u64,
    pub data_directory: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_disk_bytes: Option<u64>,
    pub parts: Vec<StoragePart>,
}
