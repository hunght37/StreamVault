use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;
use sv_core::{assert_remote_url_allowed, AppError, UrlSafetyPolicy};
use sv_mpv::{
    CssBounds, ExternalPlayerKind, ExternalPlayerLaunchRequest, ExternalPlayerSessionInfo,
    LoadStreamRequest, MpvCommand, MpvSessionConfig, MpvSessionSnapshot, ParentHwnd,
};
use tauri::{ipc::Response as IpcResponse, State, WebviewWindow};

use crate::state::AppState;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvSessionConfigInput {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub initial_volume: Option<f64>,
    #[serde(default)]
    pub auto_reconnect: Option<bool>,
    #[serde(default)]
    pub extra_options: Option<String>,
    #[serde(default)]
    pub trusted_insecure_tls_hosts: Vec<String>,
    #[serde(default)]
    pub cacert_override: Option<PathBuf>,
    #[serde(default)]
    pub hwdec: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalPlayerLaunchInput {
    pub player: Option<ExternalPlayerKind>,
    #[serde(default)]
    pub executable_path: String,
    pub stream_url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub referer: Option<String>,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub extra_arguments: String,
    #[serde(default)]
    pub reuse_instance: Option<bool>,
    #[serde(default)]
    pub start_seconds: Option<f64>,
    #[serde(default)]
    pub hwdec: Option<String>,
}

fn merge_session_config(
    state: &AppState,
    config: Option<MpvSessionConfigInput>,
) -> MpvSessionConfig {
    let settings = state.current_settings();
    let input = config.unwrap_or_default();
    let mut cfg = MpvSessionConfig {
        title: input.title,
        initial_volume: input.initial_volume.unwrap_or(100.0),
        auto_reconnect: input
            .auto_reconnect
            .unwrap_or(settings.embedded_mpv_auto_reconnect),
        extra_options: input
            .extra_options
            .or_else(|| settings.embedded_mpv_extra_options.clone()),
        trusted_insecure_tls_hosts: input.trusted_insecure_tls_hosts,
        cacert_override: input.cacert_override.or_else(|| state.cacert_path.clone()),
        hwdec: input.hwdec,
    };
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
    config: Option<MpvSessionConfigInput>,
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
    config: Option<MpvSessionConfigInput>,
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
    request: ExternalPlayerLaunchInput,
) -> Result<ExternalPlayerSessionInfo, AppError> {
    let settings = state.current_settings();
    let is_vlc = matches!(request.player, Some(ExternalPlayerKind::Vlc));
    let executable_path = if request.executable_path.trim().is_empty() {
        if is_vlc {
            settings.vlc_player_path.clone()
        } else {
            settings.mpv_player_path.clone()
        }
    } else {
        request.executable_path
    };
    let extra_arguments = if request.extra_arguments.trim().is_empty() {
        if is_vlc {
            settings.vlc_player_arguments.clone()
        } else {
            settings.mpv_player_arguments.clone()
        }
    } else {
        request.extra_arguments
    };
    let reuse_instance = request.reuse_instance.unwrap_or(if is_vlc {
        settings.vlc_reuse_instance
    } else {
        settings.mpv_reuse_instance
    });
    let resolved_request = ExternalPlayerLaunchRequest {
        player: request.player,
        executable_path,
        stream_url: request.stream_url,
        title: request.title,
        headers: request.headers,
        user_agent: request.user_agent,
        referer: request.referer,
        origin: request.origin,
        extra_arguments,
        reuse_instance,
        start_seconds: request.start_seconds,
        hwdec: request.hwdec,
    };
    state
        .external_player
        .launch_external_player(resolved_request)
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
