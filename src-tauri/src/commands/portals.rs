use serde::{Deserialize, Serialize};
use serde_json::Value;
use sv_core::{AppError, Playlist};
use sv_portals::{
    normalize_xtream_server_url, NormalizedXtreamEpgItem, XtreamAccountResponse, XtreamClient,
    XtreamConnection,
};
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XmltvImportResult {
    pub total_channels: usize,
    pub total_programs: usize,
}

pub(crate) async fn load_playlist_or_err(
    state: &AppState,
    playlist_id: &str,
) -> Result<Playlist, AppError> {
    state
        .db
        .get_playlist(playlist_id.to_string())
        .await?
        .ok_or_else(|| AppError::not_found("Playlist not found"))
}

fn xtream_client_from_playlist(
    state: &AppState,
    pl: &Playlist,
) -> Result<XtreamClient, AppError> {
    let raw_url = pl
        .server_url
        .as_deref()
        .or(pl.url.as_deref())
        .ok_or_else(|| AppError::validation("Xtream server URL is missing"))?;
    let server_url = normalize_xtream_server_url(raw_url)?;
    let username = pl
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::validation("Xtream username is missing"))?
        .to_string();
    let password = pl
        .password
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::validation("Xtream password is missing"))?
        .to_string();
    let mut client = XtreamClient::new(
        XtreamConnection {
            server_url,
            username,
            password,
            user_agent: pl.user_agent.clone(),
            origin: pl.origin.clone(),
            referrer: pl.referrer.clone(),
        },
        state.portal_http.clone(),
    );
    client.set_server_timezone(pl.server_timezone.clone());
    Ok(client)
}

#[tauri::command]
pub async fn xtream_get_account_info(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<XtreamAccountResponse, AppError> {
    let mut pl = load_playlist_or_err(&state, &playlist_id).await?;
    let mut client = xtream_client_from_playlist(&state, &pl)?;
    let info = client.get_account_info(None).await?;
    let new_tz = client.server_timezone().map(str::to_string);
    if new_tz != pl.server_timezone {
        pl.server_timezone = new_tz;
        let _ = state.db.upsert_playlist(pl).await;
    }
    Ok(info)
}

#[tauri::command]
pub async fn xtream_get_vod_info(
    state: State<'_, AppState>,
    playlist_id: String,
    vod_id: i64,
) -> Result<Value, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let client = xtream_client_from_playlist(&state, &pl)?;
    client.get_vod_info(vod_id, None).await
}

#[tauri::command]
pub async fn xtream_get_series_info(
    state: State<'_, AppState>,
    playlist_id: String,
    series_id: i64,
) -> Result<Value, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let client = xtream_client_from_playlist(&state, &pl)?;
    client.get_series_info(series_id, None).await
}

#[tauri::command]
pub async fn xtream_get_short_epg(
    state: State<'_, AppState>,
    playlist_id: String,
    stream_id: i64,
    limit: Option<u32>,
) -> Result<Vec<NormalizedXtreamEpgItem>, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let client = xtream_client_from_playlist(&state, &pl)?;
    client.get_short_epg(stream_id, limit, None).await
}

#[tauri::command]
pub async fn xtream_get_full_epg(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<XmltvImportResult, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let client = xtream_client_from_playlist(&state, &pl)?;
    let label = format!("xtream:{playlist_id}");
    let stats = client.fetch_full_epg(&state.db, &label, None).await?;
    Ok(XmltvImportResult {
        total_channels: stats.total_channels,
        total_programs: stats.total_programs,
    })
}

#[tauri::command]
pub async fn reset_host_connectivity_guard(
    state: State<'_, AppState>,
    url: Option<String>,
) -> Result<bool, AppError> {
    if let Some(raw_url) = url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Ok(state.host_guard.reset_url(raw_url))
    } else {
        state.host_guard.clear();
        Ok(true)
    }
}
