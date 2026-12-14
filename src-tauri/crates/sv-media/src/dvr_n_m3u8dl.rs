use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sv_core::{
    assert_remote_url_allowed, configure_no_window, redact_error, sanitize_http_headers, AppError,
    ChannelDrm, UrlSafetyPolicy, WinJobGuard,
};

use crate::reqwest_transfer::TransferCancelSignal;

#[derive(Debug, Clone)]
pub struct DvrNM3u8dlRequest {
    pub url: String,
    pub save_dir: PathBuf,
    pub tmp_dir: PathBuf,
    pub save_name: String,
    pub ffmpeg_path: Option<PathBuf>,
    pub headers: Option<BTreeMap<String, String>>,
    pub drm: Option<ChannelDrm>,
    pub url_policy: UrlSafetyPolicy,
}

pub fn build_live_args(req: &DvrNM3u8dlRequest) -> Result<Vec<String>, AppError> {
    if req.url.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
        return Err(AppError::validation("Stream URL contains invalid control characters"));
    }
    let parsed = url::Url::parse(req.url.trim())
        .map_err(|_| AppError::validation("Invalid live stream URL for N_m3u8DL-RE"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(AppError::validation(
            "N_m3u8DL-RE live DVR only supports http and https URLs",
        ));
    }

    let mut args = vec![
        "--save-dir".to_string(),
        req.save_dir.to_string_lossy().into_owned(),
        "--tmp-dir".to_string(),
        req.tmp_dir.to_string_lossy().into_owned(),
        "--save-name".to_string(),
        req.save_name.clone(),
        "--no-ansi-color".to_string(),
        "--live-real-time-merge".to_string(),
        "--live-keep-segments".to_string(),
        "false".to_string(),
    ];

    if let Some(ref ffmpeg) = req.ffmpeg_path {
        args.push("--ffmpeg-binary-path".to_string());
        args.push(ffmpeg.to_string_lossy().into_owned());
    }

    if let Some(ref raw_headers) = req.headers {
        for (key, value) in sanitize_http_headers(raw_headers) {
            args.push("-H".to_string());
            args.push(format!("{key}: {value}"));
        }
    }

    if let Some(ref drm) = req.drm {
        if !drm.supported {
            return Err(AppError::validation(format!(
                "DRM ({}) is not supported for DVR recording",
                drm.license_type
            )));
        }
        if drm.license_type.eq_ignore_ascii_case("clearkey") {
            if let Some(ref keys) = drm.clear_keys {
                for (kid, key) in keys {
                    let clean_kid: String = kid.chars().filter(|c| c.is_ascii_hexdigit()).collect();
                    let clean_key: String = key.chars().filter(|c| c.is_ascii_hexdigit()).collect();
                    if clean_kid.len() == 32 && clean_key.len() == 32 {
                        args.push("--key".to_string());
                        args.push(format!(
                            "{}:{}",
                            clean_kid.to_ascii_lowercase(),
                            clean_key.to_ascii_lowercase()
                        ));
                    }
                }
            }
        }
    }

    args.push(parsed.to_string());
    Ok(args)
}

pub async fn run_live_capture(
    executable: &Path,
    req: &DvrNM3u8dlRequest,
    cancel: &TransferCancelSignal,
) -> Result<PathBuf, AppError> {
    assert_remote_url_allowed(&req.url, &req.url_policy)?;
    let args = build_live_args(req)?;
    std::fs::create_dir_all(&req.save_dir)?;
    std::fs::create_dir_all(&req.tmp_dir)?;

    let mut std_cmd = Command::new(executable);
    std_cmd
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    configure_no_window(&mut std_cmd);

    let mut tokio_cmd = tokio::process::Command::from(std_cmd);
    let mut child = tokio_cmd
        .spawn()
        .map_err(|e| AppError::io(redact_error(&e.to_string())))?;

    let job_guard = WinJobGuard::new()?;
    if let Some(pid) = child.id() {
        job_guard.assign_pid(pid)?;
    }

    let stop_requested = tokio::select! {
        _ = cancel.wait_cancelled() => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            true
        }
        res = child.wait() => {
            let status = res.map_err(|e| AppError::io(redact_error(&e.to_string())))?;
            if !status.success() {
                drop(job_guard);
                return Err(AppError::network(format!(
                    "N_m3u8DL-RE live capture exited with status {}",
                    status.code().unwrap_or(-1)
                )));
            }
            false
        }
    };

    drop(job_guard);

    if let Some(out) = find_live_output(&req.save_dir, &req.save_name) {
        return Ok(out);
    }
    if stop_requested {
        return Err(AppError::Cancelled { operation_id: None });
    }
    Err(AppError::io(
        "Live DVR capture finished without producing an output file",
    ))
}

fn find_live_output(save_dir: &Path, save_name: &str) -> Option<PathBuf> {
    let prefix = format!("{save_name}.");
    let entries = std::fs::read_dir(save_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if (name == save_name || name.starts_with(&prefix))
            && !name.ends_with(".part")
            && !name.ends_with(".tmp")
            && std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false)
        {
            return Some(path);
        }
    }
    None
}
