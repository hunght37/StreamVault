use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sv_core::{
    configure_no_window, headers_from_parts, redact_url, AppError, WinJobGuard,
};

use crate::options::format_http_header_fields;

pub const STREAMVAULT_MPV_PIPE_NAME: &str = r"\\.\pipe\streamvault-mpv";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExternalPlayerKind {
    Mpv,
    Vlc,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalPlayerLaunchRequest {
    pub player: Option<ExternalPlayerKind>,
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
    pub reuse_instance: bool,
    #[serde(default)]
    pub start_seconds: Option<f64>,
    #[serde(default)]
    pub hwdec: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalPlayerSessionInfo {
    pub session_id: String,
    pub player: ExternalPlayerKind,
    pub pid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pipe_name: Option<String>,
    pub reused: bool,
    pub stream_url: String,
    pub title: String,
}

struct ActiveExternalPlayer {
    info: ExternalPlayerSessionInfo,
    child: Option<Child>,
    _job: Option<WinJobGuard>,
}

pub struct ExternalPlayerManager {
    active: Mutex<Option<ActiveExternalPlayer>>,
    next_id: AtomicU64,
}

impl ExternalPlayerManager {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(None),
            next_id: AtomicU64::new(1),
        }
    }

    pub fn launch_external_player(
        &self,
        req: ExternalPlayerLaunchRequest,
    ) -> Result<ExternalPlayerSessionInfo, AppError> {
        let player = req.player.unwrap_or(ExternalPlayerKind::Mpv);
        validate_stream_url(&req.stream_url)?;

        let headers = headers_from_parts(
            req.user_agent.as_deref(),
            req.referer.as_deref(),
            req.origin.as_deref(),
            Some(&req.headers),
        );

        let id_num = self.next_id.fetch_add(1, Ordering::Relaxed);
        let session_id = format!("ext-{id_num}");

        if player == ExternalPlayerKind::Mpv && req.reuse_instance {
            if try_send_mpv_pipe_loadfile(
                STREAMVAULT_MPV_PIPE_NAME,
                req.stream_url.trim(),
                req.start_seconds,
                &headers,
            )? {
                let info = ExternalPlayerSessionInfo {
                    session_id,
                    player,
                    pid: None,
                    pipe_name: Some(STREAMVAULT_MPV_PIPE_NAME.to_string()),
                    reused: true,
                    stream_url: redact_url(req.stream_url.trim()),
                    title: req.title.clone(),
                };
                if let Ok(mut guard) = self.active.lock() {
                    if let Some(existing) = guard.as_mut() {
                        existing.info.stream_url = info.stream_url.clone();
                        existing.info.title = info.title.clone();
                        existing.info.reused = true;
                        return Ok(existing.info.clone());
                    }
                    *guard = Some(ActiveExternalPlayer {
                        info: info.clone(),
                        child: None,
                        _job: None,
                    });
                }
                return Ok(info);
            }
        }

        let exe = validate_executable(&req.executable_path, player)?;
        let args = match player {
            ExternalPlayerKind::Mpv => build_mpv_args(&req, &headers),
            ExternalPlayerKind::Vlc => build_vlc_args(&req, &headers),
        };

        let mut cmd = Command::new(&exe);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        configure_no_window(&mut cmd);

        let job = WinJobGuard::new()?;
        let child = cmd
            .spawn()
            .map_err(|e| AppError::io(format!("Failed to launch external player: {e}")))?;
        let pid = child.id();
        job.assign_child(&child)?;

        let info = ExternalPlayerSessionInfo {
            session_id,
            player,
            pid: Some(pid),
            pipe_name: (player == ExternalPlayerKind::Mpv && req.reuse_instance)
                .then(|| STREAMVAULT_MPV_PIPE_NAME.to_string()),
            reused: false,
            stream_url: redact_url(req.stream_url.trim()),
            title: req.title,
        };

        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::internal("ExternalPlayerManager lock poisoned"))?;
        if let Some(mut prev) = guard.take() {
            terminate_active(&mut prev);
        }
        *guard = Some(ActiveExternalPlayer {
            info: info.clone(),
            child: Some(child),
            _job: Some(job),
        });
        Ok(info)
    }

    pub fn close_external_player(&self, session_id: Option<&str>) -> Result<(), AppError> {
        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::internal("ExternalPlayerManager lock poisoned"))?;
        if let Some(target_id) = session_id {
            let matches = guard
                .as_ref()
                .is_some_and(|a| a.info.session_id == target_id);
            if !matches {
                return Ok(());
            }
        }
        if let Some(mut active) = guard.take() {
            terminate_active(&mut active);
        }
        Ok(())
    }

    pub fn active_session(&self) -> Option<ExternalPlayerSessionInfo> {
        self.active.lock().ok()?.as_ref().map(|a| a.info.clone())
    }
}

impl Default for ExternalPlayerManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ExternalPlayerManager {
    fn drop(&mut self) {
        let _ = self.close_external_player(None);
    }
}

fn terminate_active(active: &mut ActiveExternalPlayer) {
    if active.info.player == ExternalPlayerKind::Mpv {
        if let Some(pipe) = &active.info.pipe_name {
            let _ = send_mpv_pipe_command(pipe, serde_json::json!({ "command": ["quit"] }));
        }
    }
    if let Some(child) = active.child.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

pub fn sanitize_cli_arguments(raw: &str) -> Vec<String> {
    raw.split(['\r', '\n'])
        .map(|line| line.replace('\0', "").trim().to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

pub fn build_mpv_args(
    req: &ExternalPlayerLaunchRequest,
    headers: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut args = vec!["--force-window=immediate".to_string()];
    if !req.title.trim().is_empty() {
        args.push(format!("--title={}", req.title.trim()));
    }
    if let Some(hwdec) = req.hwdec.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        args.push(format!("--hwdec={hwdec}"));
    }
    if let Some(ua) = headers.get("User-Agent") {
        args.push(format!("--user-agent={ua}"));
    }
    if let Some(referer) = headers.get("Referer") {
        args.push(format!("--referrer={referer}"));
    }
    if let Some(fields) = format_http_header_fields(headers) {
        args.push(format!("--http-header-fields={fields}"));
    }
    if let Some(start) = req.start_seconds.filter(|s| s.is_finite() && *s > 0.0) {
        args.push(format!("--start={start:.3}"));
    }
    if req.reuse_instance {
        args.push(format!("--input-ipc-server={STREAMVAULT_MPV_PIPE_NAME}"));
    }
    args.extend(sanitize_cli_arguments(&req.extra_arguments));
    args.push("--".to_string());
    args.push(req.stream_url.trim().to_string());
    args
}

pub fn build_vlc_args(
    req: &ExternalPlayerLaunchRequest,
    headers: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut args = vec!["--no-video-title-show".to_string()];
    if !req.title.trim().is_empty() {
        args.push(format!("--meta-title={}", req.title.trim()));
    }
    if let Some(ua) = headers.get("User-Agent") {
        args.push(format!("--http-user-agent={ua}"));
    }
    if let Some(referer) = headers.get("Referer") {
        args.push(format!("--http-referrer={referer}"));
    }
    if let Some(start) = req.start_seconds.filter(|s| s.is_finite() && *s > 0.0) {
        args.push(format!("--start-time={}", start.round() as u64));
    }
    if req.reuse_instance {
        args.push("--one-instance".to_string());
    }
    args.extend(sanitize_cli_arguments(&req.extra_arguments));
    args.push(req.stream_url.trim().to_string());
    args
}

fn validate_stream_url(raw: &str) -> Result<(), AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return Err(AppError::validation("Invalid external player stream URL"));
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(AppError::unsafe_url(
            "External player only accepts http:// or https:// stream URLs",
        ));
    }
    Ok(())
}

fn validate_executable(raw: &str, player: ExternalPlayerKind) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        let name = match player {
            ExternalPlayerKind::Mpv => "mpv.exe",
            ExternalPlayerKind::Vlc => "vlc.exe",
        };
        return Err(AppError::validation(format!(
            "External player executable path for {name} is empty"
        )));
    }
    let p = Path::new(trimmed);
    if p.is_dir() {
        return Err(AppError::validation(
            "External player path must point to an executable, not a directory",
        ));
    }
    Ok(trimmed.to_string())
}

pub fn try_send_mpv_pipe_loadfile(
    pipe_name: &str,
    stream_url: &str,
    start_seconds: Option<f64>,
    headers: &BTreeMap<String, String>,
) -> Result<bool, AppError> {
    if let Some(ua) = headers.get("User-Agent") {
        if !send_mpv_pipe_command(
            pipe_name,
            serde_json::json!({ "command": ["set_property", "options/user-agent", ua] }),
        )? {
            return Ok(false);
        }
    }
    if let Some(fields) = format_http_header_fields(headers) {
        let _ = send_mpv_pipe_command(
            pipe_name,
            serde_json::json!({ "command": ["set_property", "options/http-header-fields", fields] }),
        );
    }
    let mut cmd = vec![
        serde_json::Value::String("loadfile".to_string()),
        serde_json::Value::String(stream_url.to_string()),
        serde_json::Value::String("replace".to_string()),
    ];
    if let Some(start) = start_seconds.filter(|s| s.is_finite() && *s > 0.0) {
        cmd.push(serde_json::Value::Number(serde_json::Number::from(-1)));
        cmd.push(serde_json::Value::String(format!("start={start:.3}")));
    }
    send_mpv_pipe_command(pipe_name, serde_json::json!({ "command": cmd }))
}

fn send_mpv_pipe_command(pipe_name: &str, payload: serde_json::Value) -> Result<bool, AppError> {
    let mut file = match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_name)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Ok(false),
    };
    let line = format!("{payload}\n");
    file.write_all(line.as_bytes())?;
    file.flush()?;
    let mut reader = BufReader::new(file);
    let mut reply = String::new();
    let _ = reader.read_line(&mut reply);
    Ok(true)
}
