use sv_core::{AppError, BackupManifest, Playlist, PlaylistType};
use sv_parsers::get_filename_from_url;
use sv_portals::StalkerIdentity;
use tauri::State;

use crate::commands::backup_export::export_backup;
use crate::commands::backup_import::{import_backup, BackupImportSummary};
use crate::commands::playlist_ops::{
    build_m3u_playlist_from_text, fetch_m3u_text_from_url, ingest_stalker_playlist,
    ingest_xtream_playlist, new_playlist_id,
};
use crate::commands::playlist_refresh::{refresh_existing_playlist, serialize_channels_to_m3u};
use crate::state::AppState;

#[tauri::command]
pub async fn import_m3u_url(
    state: State<'_, AppState>,
    url: String,
    title: Option<String>,
    user_agent: Option<String>,
    referrer: Option<String>,
    origin: Option<String>,
    operation_id: Option<String>,
) -> Result<Playlist, AppError> {
    let op_id = operation_id.unwrap_or_else(|| format!("m3u-url:{}", new_playlist_id()));
    let cancel = state.register_portal_cancel(&op_id);
    let raw_res = fetch_m3u_text_from_url(
        &state,
        &url,
        user_agent.as_deref(),
        referrer.as_deref(),
        origin.as_deref(),
        Some(&cancel),
    )
    .await;
    state.remove_portal_cancel(&op_id);
    let raw = raw_res?;

    let effective_title = title
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| get_filename_from_url(&url));

    let playlist = build_m3u_playlist_from_text(
        new_playlist_id(),
        effective_title,
        PlaylistType::M3uUrl,
        raw,
        Some(url),
        None,
        user_agent,
        referrer,
        origin,
    )?;
    state.db.upsert_playlist(playlist.clone()).await?;
    let _ = state.db.rebuild_m3u_search_indexes().await;
    Ok(playlist)
}

#[tauri::command]
pub async fn import_m3u_file(
    state: State<'_, AppState>,
    file_path: String,
    title: Option<String>,
    operation_id: Option<String>,
) -> Result<Playlist, AppError> {
    let _ = operation_id;
    let trimmed = file_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err(AppError::validation("Playlist file path is invalid"));
    }
    let path = std::path::PathBuf::from(trimmed);
    let raw = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| AppError::io(format!("Failed to read playlist file: {e}")))?;

    let effective_title = title
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "Imported M3U".to_string());

    let playlist = build_m3u_playlist_from_text(
        new_playlist_id(),
        effective_title,
        PlaylistType::M3uFile,
        raw,
        None,
        Some(trimmed.to_string()),
        None,
        None,
        None,
    )?;
    state.db.upsert_playlist(playlist.clone()).await?;
    let _ = state.db.rebuild_m3u_search_indexes().await;
    Ok(playlist)
}

#[tauri::command]
pub async fn import_m3u_text(
    state: State<'_, AppState>,
    text: String,
    title: Option<String>,
    operation_id: Option<String>,
) -> Result<Playlist, AppError> {
    let _ = operation_id;
    let effective_title = title
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Pasted Playlist".to_string());

    let playlist = build_m3u_playlist_from_text(
        new_playlist_id(),
        effective_title,
        PlaylistType::M3uText,
        text,
        None,
        None,
        None,
        None,
        None,
    )?;
    state.db.upsert_playlist(playlist.clone()).await?;
    let _ = state.db.rebuild_m3u_search_indexes().await;
    Ok(playlist)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn add_xtream_source(
    state: State<'_, AppState>,
    title: String,
    server_url: String,
    username: String,
    password: String,
    user_agent: Option<String>,
    referrer: Option<String>,
    origin: Option<String>,
    operation_id: Option<String>,
) -> Result<Playlist, AppError> {
    let id = new_playlist_id();
    let op_id = operation_id.unwrap_or_else(|| format!("xtream-add:{id}"));
    let cancel = state.register_portal_cancel(&op_id);
    let res = ingest_xtream_playlist(
        &state,
        id,
        title,
        server_url,
        username,
        password,
        user_agent,
        referrer,
        origin,
        &op_id,
        &cancel,
    )
    .await;
    state.remove_portal_cancel(&op_id);
    res
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn add_stalker_source(
    state: State<'_, AppState>,
    title: String,
    portal_url: String,
    mac_address: String,
    username: Option<String>,
    password: Option<String>,
    user_agent: Option<String>,
    referrer: Option<String>,
    origin: Option<String>,
    serial_number: Option<String>,
    device_id1: Option<String>,
    device_id2: Option<String>,
    signature1: Option<String>,
    signature2: Option<String>,
    operation_id: Option<String>,
) -> Result<Playlist, AppError> {
    let id = new_playlist_id();
    let op_id = operation_id.unwrap_or_else(|| format!("stalker-add:{id}"));
    let cancel = state.register_portal_cancel(&op_id);
    let res = ingest_stalker_playlist(
        &state,
        id,
        title,
        portal_url,
        mac_address,
        username,
        password,
        user_agent,
        referrer,
        origin,
        StalkerIdentity {
            serial_number,
            device_id1,
            device_id2,
            signature1,
            signature2,
        },
        &cancel,
    )
    .await;
    state.remove_portal_cancel(&op_id);
    res
}

#[tauri::command]
pub async fn list_playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>, AppError> {
    state.db.list_playlists().await
}

#[tauri::command]
pub async fn get_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Option<Playlist>, AppError> {
    state.db.get_playlist(playlist_id).await
}

#[tauri::command]
pub async fn update_playlist(
    state: State<'_, AppState>,
    playlist: Playlist,
) -> Result<Playlist, AppError> {
    state.db.upsert_playlist(playlist.clone()).await?;
    Ok(playlist)
}

#[tauri::command]
pub async fn refresh_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    operation_id: Option<String>,
) -> Result<Playlist, AppError> {
    let existing = state
        .db
        .get_playlist(playlist_id.clone())
        .await?
        .ok_or_else(|| AppError::not_found("Playlist not found"))?;
    let op_id = operation_id.unwrap_or_else(|| format!("refresh:{playlist_id}"));
    let cancel = state.register_portal_cancel(&op_id);
    let result = refresh_existing_playlist(&state, existing, &op_id, &cancel).await;
    state.remove_portal_cancel(&op_id);
    result
}

#[tauri::command]
pub async fn delete_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    operation_id: Option<String>,
) -> Result<(), AppError> {
    state.stop_stalker_watchdog(&playlist_id);
    let op_id = operation_id.unwrap_or_else(|| format!("delete-playlist:{playlist_id}"));
    state.db.delete_playlist(op_id, playlist_id).await
}

#[tauri::command]
pub async fn export_m3u(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<String, AppError> {
    let playlist = state
        .db
        .get_playlist(playlist_id)
        .await?
        .ok_or_else(|| AppError::not_found("Playlist not found"))?;
    Ok(serialize_channels_to_m3u(&playlist))
}

#[tauri::command]
pub async fn cancel_db_operation(
    state: State<'_, AppState>,
    operation_id: String,
) -> Result<bool, AppError> {
    Ok(state.cancel_operation(&operation_id))
}

#[tauri::command]
pub async fn export_backup_json(
    state: State<'_, AppState>,
    include_secrets: bool,
) -> Result<BackupManifest, AppError> {
    export_backup(&state, include_secrets).await
}

#[tauri::command]
pub async fn import_backup_json(
    state: State<'_, AppState>,
    manifest: BackupManifest,
) -> Result<BackupImportSummary, AppError> {
    import_backup(&state, manifest).await
}

#[tauri::command]
pub async fn consume_pending_open_file(
    state: State<'_, AppState>,
) -> Result<Option<String>, AppError> {
    Ok(state.consume_pending_open_file())
}
