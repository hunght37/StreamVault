use serde::{Deserialize, Serialize};
use sv_core::AppError;
use sv_remote::{RemoteControlStatus, RemoteControlStatusUpdate};
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteServerState {
    pub running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    pub status: RemoteControlStatus,
}

#[tauri::command]
pub async fn remote_get_status(
    state: State<'_, AppState>,
) -> Result<RemoteServerState, AppError> {
    let running = state.remote_server.is_running().await;
    let port = state.remote_server.bound_addr().await.map(|a| a.port());
    let status = state.remote_server.get_status();
    Ok(RemoteServerState {
        running,
        port,
        status,
    })
}

#[tauri::command]
pub async fn remote_update_status(
    state: State<'_, AppState>,
    update: RemoteControlStatusUpdate,
) -> Result<RemoteControlStatus, AppError> {
    Ok(state.remote_server.update_status(update))
}

#[tauri::command]
pub async fn remote_start_server(
    state: State<'_, AppState>,
    port: Option<u16>,
) -> Result<u16, AppError> {
    let target_port = port.unwrap_or_else(|| state.current_settings().remote_control_port);
    state
        .remote_server
        .start(target_port, state.remote_cmd_tx.clone())
        .await
        .map_err(|e| AppError::internal(format!("Failed to start remote control server: {e}")))
}

#[tauri::command]
pub async fn remote_stop_server(state: State<'_, AppState>) -> Result<(), AppError> {
    state.remote_server.stop().await;
    Ok(())
}
