use std::collections::BTreeMap;

use sv_core::{assert_remote_url_allowed, AppError, UrlSafetyPolicy};
use sv_mpv::{
    CssBounds, ExternalPlayerLaunchRequest, ExternalPlayerSessionInfo, LoadStreamRequest,
    MpvCommand, MpvSessionConfig, MpvSessionSnapshot, ParentHwnd,
};
use tauri::{ipc::Response as IpcResponse, State, WebviewWindow};

use crate::state::AppState;

fn merge_session_config(state: &AppState, config: Option<MpvSessionConfig>) -> MpvSessionConfig {
    let settings = state.current_settings();
    let mut cfg = config.unwrap_or_default();
    if cfg.cacert_override.is_none() {
        cfg.cacert_override = state.cacert_path.clone();
    }
    if cfg.extra_options.is_none() {
        cfg.extra_options = settings.embedded_mpv_extra_options.clone();
    }
    if cfg.trusted_insecure_tls_hosts.is_empty() {
        cfg.trusted_insecure_tls_hosts = settings.trusted_insecure_tls_hosts;
    } else {
        for host in settings.trusted_insecure_tls_hosts {
            if !cfg.trusted_insecure_tls_hosts.contains(&host) {
                cfg.trusted_insecure_tls_hosts.push(host);
            }
        }
    }
    cfg
}

fn is_wgl_session(session_id: &str) -> bool {
    session_id.starts_with("wgl-")
}

#[tauri::command]
pub async fn mpv_create_hwnd_session(
    window: WebviewWindow,
    state: State<'_, AppState>,
    css_bounds: CssBounds,
    zoom_factor: f64,
    display_scale_factor: f64,
    config: Option<MpvSessionConfig>,
) -> Result<MpvSessionSnapshot, AppError> {
    let parent = ParentHwnd::from_window_handle(&window)?;
    let cfg = merge_session_config(&state, config);
    state.mpv.create_hwnd_session(
        parent,
        css_bounds,
        zoom_factor,
        display_scale_factor,
        cfg,
    )
}

#[tauri::command]
pub async fn mpv_create_wgl_session(
    state: State<'_, AppState>,
    css_bounds: CssBounds,
    zoom_factor: f64,
    display_scale_factor: f64,
    config: Option<MpvSessionConfig>,
    multiview_slot: Option<u8>,
) -> Result<MpvSessionSnapshot, AppError> {
    let cfg = merge_session_config(&state, config);
    state.wgl.create_wgl_session(
        css_bounds,
        zoom_factor,
        display_scale_factor,
        cfg,
        multiview_slot,
    )
}

#[tauri::command]
pub async fn mpv_load_stream(
    state: State<'_, AppState>,
    session_id: String,
    mut request: LoadStreamRequest,
) -> Result<(), AppError> {
    let trusted = state.current_settings().trusted_insecure_tls_hosts;
    for host in trusted {
        if !request.trusted_insecure_tls_hosts.contains(&host) {
            request.trusted_insecure_tls_hosts.push(host);
        }
    }
    if is_wgl_session(&session_id) {
        state.wgl.load_stream(&session_id, &request)
    } else {
        state.mpv.load_stream(&session_id, request)
    }
}

#[tauri::command]
pub async fn mpv_set_bounds(
    state: State<'_, AppState>,
    session_id: String,
    css_bounds: CssBounds,
    zoom_factor: f64,
    display_scale_factor: f64,
) -> Result<Option<u64>, AppError> {
    if is_wgl_session(&session_id) {
        let gen = state
            .wgl
            .set_bounds(&session_id, css_bounds, zoom_factor, display_scale_factor)?;
        Ok(Some(gen))
    } else {
        state
            .mpv
            .set_bounds(&session_id, css_bounds, zoom_factor, display_scale_factor)?;
        Ok(None)
    }
}

#[tauri::command]
pub async fn mpv_set_hidden(
    state: State<'_, AppState>,
    session_id: String,
    hidden: bool,
) -> Result<(), AppError> {
    if is_wgl_session(&session_id) {
        state.wgl.set_hidden(&session_id, hidden)
    } else {
        state.mpv.set_hidden(&session_id, hidden)
    }
}

#[tauri::command]
pub async fn mpv_command(
    state: State<'_, AppState>,
    session_id: String,
    command: MpvCommand,
) -> Result<MpvSessionSnapshot, AppError> {
    if is_wgl_session(&session_id) {
        state.wgl.command(&session_id, &command)
    } else {
        state.mpv.command(&session_id, command)
    }
}

#[tauri::command]
pub async fn mpv_get_frame(
    state: State<'_, AppState>,
    session_id: String,
    after_seq: Option<u64>,
) -> Result<IpcResponse, AppError> {
    let Some(frame) = state.wgl.latest_frame(&session_id)? else {
        return Ok(IpcResponse::new(Vec::new()));
    };
    if after_seq.is_some_and(|s| frame.seq <= s) {
        return Ok(IpcResponse::new(Vec::new()));
    }
    let mut payload = Vec::with_capacity(24 + frame.bgra.len());
    payload.extend_from_slice(&frame.width.to_le_bytes());
    payload.extend_from_slice(&frame.height.to_le_bytes());
    payload.extend_from_slice(&frame.generation.to_le_bytes());
    payload.extend_from_slice(&frame.seq.to_le_bytes());
    payload.extend_from_slice(&frame.bgra);
    Ok(IpcResponse::new(payload))
}

#[tauri::command]
pub async fn mpv_dispose_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), AppError> {
    if is_wgl_session(&session_id) {
        state.wgl.dispose_session(&session_id)
    } else {
        state.mpv.dispose_session(&session_id)
    }
}

#[tauri::command]
pub async fn mpv_multiview_set_audio_slot(
    state: State<'_, AppState>,
    slot: Option<u8>,
) -> Result<(), AppError> {
    state.wgl.set_audio_slot(slot)
}

#[tauri::command]
pub async fn launch_external_player(
    state: State<'_, AppState>,
    mut request: ExternalPlayerLaunchRequest,
) -> Result<ExternalPlayerSessionInfo, AppError> {
    let settings = state.current_settings();
    if request.executable_path.trim().is_empty() {
        request.executable_path = match request.player {
            Some(sv_mpv::ExternalPlayerKind::Vlc) => settings.vlc_player_path.clone(),
            _ => settings.mpv_player_path.clone(),
        };
    }
    if request.extra_arguments.trim().is_empty() {
        request.extra_arguments = match request.player {
            Some(sv_mpv::ExternalPlayerKind::Vlc) => settings.vlc_player_arguments.clone(),
            _ => settings.mpv_player_arguments.clone(),
        };
    }
    state.external_player.launch_external_player(request)
}

#[tauri::command]
pub async fn close_external_player(
    state: State<'_, AppState>,
    session_id: Option<String>,
) -> Result<(), AppError> {
    state
        .external_player
        .close_external_player(session_id.as_deref())
}

#[tauri::command]
pub async fn get_shaka_proxy_url(
    state: State<'_, AppState>,
    stream_url: String,
    headers: Option<BTreeMap<String, String>>,
) -> Result<String, AppError> {
    assert_remote_url_allowed(&stream_url, &UrlSafetyPolicy::strict())?;
    let hdrs = headers.unwrap_or_default();
    Ok(state.loopback_proxy.build_proxy_url(&stream_url, &hdrs))
}
