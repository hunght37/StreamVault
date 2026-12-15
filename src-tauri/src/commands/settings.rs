use serde::{Deserialize, Serialize};
use sv_core::{hash_pin, verify_pin, AppError, Settings};
use sv_db::repos::app_state::{get_app_state, set_app_state};
use tauri::State;

use crate::state::{
    normalize_settings, AppState, APP_STATE_PARENTAL_PIN_KEY, APP_STATE_SETTINGS_KEY,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParentalStatus {
    pub enabled: bool,
    pub unlocked: bool,
    pub active: bool,
    pub has_pin: bool,
    pub relock_minutes: u32,
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings, AppError> {
    Ok(state.current_settings())
}

#[tauri::command]
pub async fn update_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, AppError> {
    let prev = state.current_settings();
    let normalized = normalize_settings(settings);
    let encoded = serde_json::to_string(&normalized)
        .map_err(|e| AppError::internal(format!("Failed to serialize settings: {e}")))?;

    state
        .db
        .write("update-settings", move |conn, _| {
            set_app_state(conn, APP_STATE_SETTINGS_KEY, &encoded)
        })
        .await?;

    state.apply_settings_side_effects(&normalized);

    if normalized.remote_control {
        let should_restart = !state.remote_server.is_running().await
            || prev.remote_control_port != normalized.remote_control_port;
        if should_restart {
            state
                .remote_server
                .start(normalized.remote_control_port, state.remote_cmd_tx.clone())
                .await
                .map_err(|e| AppError::internal(format!("Remote control failed to start: {e}")))?;
        }
    } else if state.remote_server.is_running().await {
        state.remote_server.stop().await;
    }

    Ok(normalized)
}

#[tauri::command]
pub async fn set_parental_pin(
    state: State<'_, AppState>,
    pin: String,
    current_pin: Option<String>,
) -> Result<(), AppError> {
    let existing = state
        .db
        .read(|conn| get_app_state(conn, APP_STATE_PARENTAL_PIN_KEY))
        .await?;

    if let Some(existing_hash) = existing.as_deref().filter(|s| !s.trim().is_empty()) {
        let candidate = current_pin.as_deref().unwrap_or("");
        if !verify_pin(candidate, existing_hash) {
            return Err(AppError::auth("Current parental lock PIN is incorrect"));
        }
    }

    let hashed = hash_pin(&pin)?;
    state
        .db
        .write("set-parental-pin", move |conn, _| {
            set_app_state(conn, APP_STATE_PARENTAL_PIN_KEY, &hashed)
        })
        .await?;

    state.set_parental_unlocked(true);
    Ok(())
}

#[tauri::command]
pub async fn verify_parental_pin(
    state: State<'_, AppState>,
    pin: String,
) -> Result<bool, AppError> {
    let existing = state
        .db
        .read(|conn| get_app_state(conn, APP_STATE_PARENTAL_PIN_KEY))
        .await?;
    let Some(stored_hash) = existing.as_deref().filter(|s| !s.trim().is_empty()) else {
        return Ok(false);
    };
    let ok = verify_pin(&pin, stored_hash);
    if ok {
        state.set_parental_unlocked(true);
    }
    Ok(ok)
}

#[tauri::command]
pub async fn lock_parental(state: State<'_, AppState>) -> Result<ParentalStatus, AppError> {
    state.set_parental_unlocked(false);
    get_parental_status(state).await
}

#[tauri::command]
pub async fn get_parental_status(state: State<'_, AppState>) -> Result<ParentalStatus, AppError> {
    let settings = state.current_settings();
    let has_pin = state
        .db
        .read(|conn| get_app_state(conn, APP_STATE_PARENTAL_PIN_KEY))
        .await?
        .is_some_and(|s| !s.trim().is_empty());

    Ok(ParentalStatus {
        enabled: settings.parental_lock_enabled,
        unlocked: state.is_parental_unlocked(),
        active: state.db.is_parental_lock_active(),
        has_pin,
        relock_minutes: settings.parental_lock_relock_minutes,
    })
}

#[tauri::command]
pub async fn reset_app_data(state: State<'_, AppState>) -> Result<(), AppError> {
    state.stop_all_stalker_watchdogs();
    state.mpv.dispose_all();
    state.wgl.dispose_all();
    let _ = state.external_player.close_external_player(None);
    state.remote_server.stop().await;
    state.dvr_manager.shutdown().await;

    state
        .db
        .write("reset-app-data", |conn, _| {
            let tx = conn
                .transaction()
                .map_err(|e| AppError::database(e.to_string()))?;
            for table in [
                "vod_source_pins",
                "playback_positions",
                "favorites",
                "recently_viewed",
                "epg_channel_mappings",
                "epg_programs",
                "epg_channel_names",
                "epg_channel_sources",
                "epg_channels",
                "download_archive_finalizations",
                "downloads",
                "recordings",
                "tmdb_metadata",
                "m3u_search_index",
                "playlist_document_meta",
                "playlist_payloads",
                "content",
                "categories",
                "playlists",
                "app_state",
            ] {
                tx.execute(&format!("DELETE FROM {table}"), [])
                    .map_err(|e| AppError::database(e.to_string()))?;
            }
            let _ = tx.execute("DELETE FROM m3u_search_fts", []);
            tx.commit().map_err(|e| AppError::database(e.to_string()))
        })
        .await?;

    let art_dir = state.artwork_cache.directory().to_path_buf();
    if art_dir.exists() {
        let _ = std::fs::remove_dir_all(&art_dir);
    }
    let _ = state.artwork_cache.load_index();

    state.host_guard.clear();
    let defaults = Settings::default();
    state.apply_settings_side_effects(&defaults);
    state.set_parental_unlocked(true);
    Ok(())
}

/// Flushes SQLite WAL, stops media workers/child processes, and releases libmpv
/// handles before Windows executes a self-update installer.
#[tauri::command]
pub async fn prepare_for_update_restart(state: State<'_, AppState>) -> Result<(), AppError> {
    crate::shutdown_runtime_services(&state).await;
    Ok(())
}
