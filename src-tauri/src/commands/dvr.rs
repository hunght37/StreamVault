use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;
use sv_core::{AppError, ChannelDrm, DvrSource, RecordingItem, RecordingSourceType};
use sv_media::{DvrScheduleRequest, DvrStartManualRequest};
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DvrStartManualInput {
    pub stream_url: String,
    #[serde(default)]
    pub fallback_stream_url: Option<String>,
    #[serde(default)]
    pub headers: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub drm: Option<ChannelDrm>,
    pub channel_name: String,
    #[serde(default)]
    pub channel_logo_url: Option<String>,
    #[serde(default)]
    pub playlist_id: Option<String>,
    #[serde(default)]
    pub playlist_name: Option<String>,
    #[serde(default)]
    pub source_type: Option<RecordingSourceType>,
    #[serde(default)]
    pub epg_channel_id: Option<String>,
    #[serde(default)]
    pub program_title: Option<String>,
    #[serde(default)]
    pub program_description: Option<String>,
    #[serde(default)]
    pub program_start: Option<String>,
    #[serde(default)]
    pub program_stop: Option<String>,
    #[serde(default)]
    pub recording_directory: Option<String>,
    #[serde(default)]
    pub source_item_key: Option<String>,
}

impl From<DvrStartManualInput> for DvrStartManualRequest {
    fn from(v: DvrStartManualInput) -> Self {
        Self {
            stream_url: v.stream_url,
            fallback_stream_url: v.fallback_stream_url,
            headers: v.headers,
            drm: v.drm,
            channel_name: v.channel_name,
            channel_logo_url: v.channel_logo_url,
            playlist_id: v.playlist_id,
            playlist_name: v.playlist_name,
            source_type: v.source_type,
            epg_channel_id: v.epg_channel_id,
            program_title: v.program_title,
            program_description: v.program_description,
            program_start: v.program_start,
            program_stop: v.program_stop,
            recording_directory: v
                .recording_directory
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            source_item_key: v.source_item_key,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DvrScheduleInput {
    pub source: DvrSource,
    pub scheduled_start: String,
    pub scheduled_stop: String,
    pub channel_name: String,
    #[serde(default)]
    pub channel_logo_url: Option<String>,
    #[serde(default)]
    pub playlist_id: Option<String>,
    #[serde(default)]
    pub playlist_name: Option<String>,
    #[serde(default)]
    pub source_type: Option<RecordingSourceType>,
    #[serde(default)]
    pub epg_channel_id: Option<String>,
    #[serde(default)]
    pub program_title: Option<String>,
    #[serde(default)]
    pub program_description: Option<String>,
    #[serde(default)]
    pub recording_directory: Option<String>,
    #[serde(default)]
    pub source_item_key: Option<String>,
    #[serde(default)]
    pub request_headers: Option<BTreeMap<String, String>>,
}

impl From<DvrScheduleInput> for DvrScheduleRequest {
    fn from(v: DvrScheduleInput) -> Self {
        Self {
            source: v.source,
            scheduled_start: v.scheduled_start,
            scheduled_stop: v.scheduled_stop,
            channel_name: v.channel_name,
            channel_logo_url: v.channel_logo_url,
            playlist_id: v.playlist_id,
            playlist_name: v.playlist_name,
            source_type: v.source_type,
            epg_channel_id: v.epg_channel_id,
            program_title: v.program_title,
            program_description: v.program_description,
            recording_directory: v.recording_directory,
            source_item_key: v.source_item_key,
            request_headers: v.request_headers,
        }
    }
}

async fn validate_dvr_urls(
    state: &AppState,
    primary: &str,
    fallback: Option<&str>,
) -> Result<(), AppError> {
    let primary_url = primary.to_string();
    let primary_policy = state.dvr_url_safety_policy_for(&primary_url);
    let primary_res = tokio::task::spawn_blocking(move || {
        sv_media::validate_dvr_stream_url(&primary_url, &primary_policy)
    })
    .await
    .map_err(|e| AppError::internal(format!("DVR URL check failed: {e}")))?;

    if primary_res.is_ok() {
        return Ok(());
    }
    if let Some(fb) = fallback.map(str::trim).filter(|s| !s.is_empty()) {
        let fb_url = fb.to_string();
        let fb_policy = state.dvr_url_safety_policy_for(&fb_url);
        let fb_res = tokio::task::spawn_blocking(move || {
            sv_media::validate_dvr_stream_url(&fb_url, &fb_policy)
        })
        .await
        .map_err(|e| AppError::internal(format!("DVR fallback URL check failed: {e}")))?;
        if fb_res.is_ok() {
            return Ok(());
        }
    }
    primary_res.map(|_| ())
}

#[tauri::command]
pub async fn dvr_start_manual(
    state: State<'_, AppState>,
    input: DvrStartManualInput,
) -> Result<RecordingItem, AppError> {
    validate_dvr_urls(
        &state,
        &input.stream_url,
        input.fallback_stream_url.as_deref(),
    )
    .await?;
    state.dvr_manager.start_manual(input.into()).await
}

#[tauri::command]
pub async fn dvr_stop(
    state: State<'_, AppState>,
    recording_id: i64,
) -> Result<(), AppError> {
    state.dvr_manager.stop(recording_id).await
}

#[tauri::command]
pub async fn dvr_schedule(
    state: State<'_, AppState>,
    input: DvrScheduleInput,
) -> Result<RecordingItem, AppError> {
    if let DvrSource::M3u { ref stream_url, .. } = input.source {
        validate_dvr_urls(&state, stream_url, None).await?;
    }
    state.dvr_scheduler.schedule(input.into()).await
}

#[tauri::command]
pub async fn dvr_cancel_schedule(
    state: State<'_, AppState>,
    id: i64,
) -> Result<bool, AppError> {
    state.dvr_scheduler.cancel_schedule(id).await
}

#[tauri::command]
pub async fn dvr_list(state: State<'_, AppState>) -> Result<Vec<RecordingItem>, AppError> {
    state.dvr_manager.list().await
}

#[tauri::command]
pub async fn dvr_delete_recording(
    state: State<'_, AppState>,
    id: i64,
    delete_file: Option<bool>,
) -> Result<(), AppError> {
    state
        .dvr_manager
        .delete_recording(id, delete_file.unwrap_or(false))
        .await
}
