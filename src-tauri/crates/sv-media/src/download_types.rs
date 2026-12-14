use std::collections::BTreeMap;

use sv_core::{ChannelDrm, DownloadContentType};

#[derive(Debug, Clone)]
pub struct EnqueueDownloadRequest {
    pub playlist_id: String,
    pub xtream_id: i64,
    pub content_type: DownloadContentType,
    pub programme_start: i64,
    pub catchup: Option<String>,
    pub series_xtream_id: Option<i64>,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    pub episode_identity_scope: Option<String>,
    pub title: String,
    pub url: String,
    pub file_name: Option<String>,
    pub poster_url: Option<String>,
    pub request_headers: Option<BTreeMap<String, String>>,
    pub metadata_snapshot: Option<String>,
    pub drm: Option<ChannelDrm>,
}
