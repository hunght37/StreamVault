use serde_json::Value;
use sv_core::{AppError, Playlist, StalkerAccountInfo};
use sv_portals::{
    normalize_mac, StalkerClient, StalkerConfig, StalkerDiscoveryResult, StalkerIdentity,
    StalkerResolvedEpisode, StalkerResolvedStream, StalkerSeriesCatalog,
};
use tauri::State;

use crate::commands::portals::load_playlist_or_err;
use crate::state::AppState;

async fn persist_stalker_session_if_updated(
    state: &AppState,
    mut playlist: Playlist,
    client: &StalkerClient,
    account_info: Option<StalkerAccountInfo>,
) {
    let snap = client.snapshot_config().await;
    let changed = playlist.stalker_token != snap.token
        || playlist.stalker_session_identity != snap.session_identity
        || playlist.stalker_watchdog_timeout != snap.watchdog_timeout
        || playlist.stalker_timeslot != snap.timeslot
        || playlist.is_full_stalker_portal != snap.is_full_portal
        || (account_info.is_some() && playlist.stalker_account_info != account_info);
    if changed {
        playlist.stalker_token = snap.token;
        playlist.stalker_session_identity = snap.session_identity;
        playlist.stalker_watchdog_timeout = snap.watchdog_timeout;
        playlist.stalker_timeslot = snap.timeslot;
        playlist.is_full_stalker_portal = snap.is_full_portal;
        if account_info.is_some() {
            playlist.stalker_account_info = account_info;
        }
        let _ = state.db.upsert_playlist(playlist.clone()).await;
    }
    state.ensure_stalker_watchdog(&playlist);
}

#[tauri::command]
pub async fn stalker_discover(
    state: State<'_, AppState>,
    portal_url: String,
    mac_address: String,
    username: Option<String>,
    password: Option<String>,
    user_agent: Option<String>,
) -> Result<StalkerDiscoveryResult, AppError> {
    let norm_mac = normalize_mac(&mac_address)
        .ok_or_else(|| AppError::validation("Enter a valid MAC address."))?;
    let cfg = StalkerConfig {
        portal_url,
        mac_address: norm_mac,
        username,
        password,
        identity: StalkerIdentity::default(),
        is_full_portal: None,
        token: None,
        session_identity: None,
        watchdog_timeout: None,
        timeslot: None,
        user_agent,
        origin: None,
        referrer: None,
    };
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    client.discover(None).await
}

#[tauri::command]
pub async fn stalker_get_account_info(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Option<StalkerAccountInfo>, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let cfg = StalkerConfig::from_playlist(&pl)?;
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    let auth = client.authenticate(None).await?;
    let info = auth
        .account_info
        .clone()
        .or_else(|| pl.stalker_account_info.clone());
    persist_stalker_session_if_updated(&state, pl, &client, auth.account_info).await;
    Ok(info)
}

#[tauri::command]
pub async fn stalker_get_ordered_list(
    state: State<'_, AppState>,
    playlist_id: String,
    media_type: String,
    category: String,
    page: u32,
    query: Option<String>,
) -> Result<Value, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let cfg = StalkerConfig::from_playlist(&pl)?;
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    let res = client
        .get_ordered_list(&media_type, &category, page, query.as_deref(), None)
        .await?;
    persist_stalker_session_if_updated(&state, pl, &client, None).await;
    Ok(res)
}

#[tauri::command]
pub async fn stalker_get_seasons(
    state: State<'_, AppState>,
    playlist_id: String,
    item_id: String,
    title: String,
    raw_item: Value,
    fallback_poster: Option<String>,
) -> Result<StalkerSeriesCatalog, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let cfg = StalkerConfig::from_playlist(&pl)?;
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    let res = client
        .get_series_catalog(
            &item_id,
            &title,
            &raw_item,
            fallback_poster.as_deref(),
            None,
        )
        .await?;
    persist_stalker_session_if_updated(&state, pl, &client, None).await;
    Ok(res)
}

#[tauri::command]
pub async fn stalker_resolve_episode(
    state: State<'_, AppState>,
    playlist_id: String,
    episode: StalkerResolvedEpisode,
) -> Result<StalkerResolvedStream, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let cfg = StalkerConfig::from_playlist(&pl)?;
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    let cmd = client.resolve_episode_command(&episode, None).await?;
    let series_num = if episode.custom_sid == "vod-series" {
        None
    } else {
        Some(episode.episode_num)
    };
    let stream = client.create_link("vod", &cmd, series_num, None).await?;
    persist_stalker_session_if_updated(&state, pl, &client, None).await;
    Ok(stream)
}

#[tauri::command]
pub async fn stalker_create_link(
    state: State<'_, AppState>,
    playlist_id: String,
    media_type: String,
    cmd: String,
    series_num: Option<i32>,
) -> Result<StalkerResolvedStream, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let cfg = StalkerConfig::from_playlist(&pl)?;
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    let stream = client
        .create_link(&media_type, &cmd, series_num, None)
        .await?;
    persist_stalker_session_if_updated(&state, pl, &client, None).await;
    Ok(stream)
}

#[tauri::command]
pub async fn stalker_get_short_epg(
    state: State<'_, AppState>,
    playlist_id: String,
    channel_id: String,
    size: Option<u32>,
) -> Result<Vec<Value>, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let cfg = StalkerConfig::from_playlist(&pl)?;
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    let res = client
        .get_short_epg(&channel_id, size.unwrap_or(10), None)
        .await?;
    persist_stalker_session_if_updated(&state, pl, &client, None).await;
    Ok(res)
}

#[tauri::command]
pub async fn stalker_get_epg_info(
    state: State<'_, AppState>,
    playlist_id: String,
    period_hours: Option<u32>,
) -> Result<Value, AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let cfg = StalkerConfig::from_playlist(&pl)?;
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    let res = client
        .get_epg_info(period_hours.unwrap_or(6), None)
        .await?;
    persist_stalker_session_if_updated(&state, pl, &client, None).await;
    Ok(res)
}

#[tauri::command]
pub async fn stalker_watchdog_ping(
    state: State<'_, AppState>,
    playlist_id: String,
    init: Option<bool>,
) -> Result<(), AppError> {
    let pl = load_playlist_or_err(&state, &playlist_id).await?;
    let cfg = StalkerConfig::from_playlist(&pl)?;
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    client.watchdog_ping(init.unwrap_or(false), None).await?;
    persist_stalker_session_if_updated(&state, pl, &client, None).await;
    Ok(())
}
