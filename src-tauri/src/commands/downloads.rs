use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde::Deserialize;
use sv_core::{AppError, ChannelDrm, DownloadContentType, DownloadItem, UrlSafetyPolicy};
use sv_media::{
    resolve_media_tools_status, EnqueueDownloadRequest, MediaToolsStatus, ARTWORK_HOST,
};
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueueDownloadInput {
    pub playlist_id: String,
    pub xtream_id: i64,
    pub content_type: DownloadContentType,
    #[serde(default)]
    pub programme_start: i64,
    #[serde(default)]
    pub catchup: Option<String>,
    #[serde(default)]
    pub series_xtream_id: Option<i64>,
    #[serde(default)]
    pub season_number: Option<i32>,
    #[serde(default)]
    pub episode_number: Option<i32>,
    #[serde(default)]
    pub episode_identity_scope: Option<String>,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub poster_url: Option<String>,
    #[serde(default)]
    pub request_headers: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub metadata_snapshot: Option<String>,
    #[serde(default)]
    pub drm: Option<ChannelDrm>,
}

impl From<EnqueueDownloadInput> for EnqueueDownloadRequest {
    fn from(v: EnqueueDownloadInput) -> Self {
        Self {
            playlist_id: v.playlist_id,
            xtream_id: v.xtream_id,
            content_type: v.content_type,
            programme_start: v.programme_start,
            catchup: v.catchup,
            series_xtream_id: v.series_xtream_id,
            season_number: v.season_number,
            episode_number: v.episode_number,
            episode_identity_scope: v.episode_identity_scope,
            title: v.title,
            url: v.url,
            file_name: v.file_name,
            poster_url: v.poster_url,
            request_headers: v.request_headers,
            metadata_snapshot: v.metadata_snapshot,
            drm: v.drm,
        }
    }
}

#[tauri::command]
pub async fn download_enqueue(
    state: State<'_, AppState>,
    input: EnqueueDownloadInput,
) -> Result<DownloadItem, AppError> {
    state.download_manager.enqueue(input.into()).await
}

#[tauri::command]
pub async fn download_pause(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.download_manager.pause(id).await
}

#[tauri::command]
pub async fn download_resume(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.download_manager.resume(id).await
}

#[tauri::command]
pub async fn download_cancel(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.download_manager.cancel(id).await
}

#[tauri::command]
pub async fn download_retry(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.download_manager.retry(id).await
}

#[tauri::command]
pub async fn download_remove(
    state: State<'_, AppState>,
    id: i64,
    delete_file: Option<bool>,
) -> Result<(), AppError> {
    state
        .download_manager
        .remove(id, delete_file.unwrap_or(false))
        .await
}

#[tauri::command]
pub async fn download_clear_completed(state: State<'_, AppState>) -> Result<usize, AppError> {
    state.download_manager.clear_completed().await
}

#[tauri::command]
pub async fn download_redownload_missing(
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), AppError> {
    state.download_manager.redownload_missing(id).await
}

#[tauri::command]
pub async fn download_list(state: State<'_, AppState>) -> Result<Vec<DownloadItem>, AppError> {
    state.download_manager.list().await
}

#[tauri::command]
pub async fn download_reveal_file(file_path: String) -> Result<(), AppError> {
    let trimmed = file_path.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return Err(AppError::validation("File path is invalid"));
    }
    let path = Path::new(trimmed);
    if !path.exists() {
        return Err(AppError::not_found("Downloaded file does not exist on disk"));
    }
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map_err(|e| AppError::io(format!("Failed to launch Explorer: {e}")))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err(AppError::validation(
            "Reveal file is only supported on Windows",
        ))
    }
}

#[tauri::command]
pub async fn media_tools_status(state: State<'_, AppState>) -> Result<MediaToolsStatus, AppError> {
    let settings = state.current_settings();
    Ok(resolve_media_tools_status(
        settings.n_m3u8dl_re_path.as_deref(),
        settings.ffmpeg_path.as_deref(),
        state.resource_dir.as_deref(),
    ))
}

#[tauri::command]
pub async fn artwork_cache_url(
    state: State<'_, AppState>,
    url: String,
) -> Result<String, AppError> {
    let (key, _) = state
        .artwork_cache
        .fetch_and_cache(&url, UrlSafetyPolicy::strict())
        .await?;
    Ok(format!("http://streamvault-artwork.localhost/{ARTWORK_HOST}/{key}"))
}
