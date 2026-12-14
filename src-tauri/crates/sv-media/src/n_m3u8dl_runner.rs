use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sv_core::{
    assert_remote_url_allowed, configure_no_window, redact_error, sanitize_http_headers, AppError,
    ChannelDrm, UrlSafetyPolicy, WinJobGuard,
};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::reqwest_transfer::TransferCancelSignal;

#[derive(Debug, Clone)]
pub struct NM3u8dlRequest {
    pub url: String,
    pub save_dir: PathBuf,
    pub tmp_dir: PathBuf,
    pub save_name: String,
    pub ffmpeg_path: Option<PathBuf>,
    pub headers: Option<BTreeMap<String, String>>,
    pub drm: Option<ChannelDrm>,
    pub url_policy: UrlSafetyPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NM3u8dlProgress {
    pub percent: Option<u8>,
    pub status_line: String,
}

pub fn build_args(req: &NM3u8dlRequest) -> Result<Vec<String>, AppError> {
    if req.url.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
        return Err(AppError::validation("Stream URL contains invalid control characters"));
    }
    let parsed = url::Url::parse(req.url.trim())
        .map_err(|_| AppError::validation("Invalid stream URL for N_m3u8DL-RE"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(AppError::validation(
            "N_m3u8DL-RE only supports http and https stream URLs",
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
                "DRM ({}) is not supported for download",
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

pub fn parse_progress_percent(line: &str) -> Option<u8> {
    for token in line.split_whitespace() {
        if let Some(prefix) = token.strip_suffix('%') {
            if let Ok(val) = prefix.trim().parse::<f32>() {
                if (0.0..=100.0).contains(&val) {
                    return Some(val.round() as u8);
                }
            }
        }
    }
    None
}

pub async fn run_n_m3u8dl<F>(
    executable: &Path,
    req: &NM3u8dlRequest,
    cancel: &TransferCancelSignal,
    mut on_progress: F,
) -> Result<PathBuf, AppError>
where
    F: FnMut(NM3u8dlProgress),
{
    assert_remote_url_allowed(&req.url, &req.url_policy)?;
    let args = build_args(req)?;
    std::fs::create_dir_all(&req.save_dir)?;
    std::fs::create_dir_all(&req.tmp_dir)?;

    let mut std_cmd = Command::new(executable);
    std_cmd
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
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

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let stderr_task = tokio::spawn(async move {
        let mut lines = Vec::new();
        if let Some(err_stream) = stderr {
            let mut reader = BufReader::new(err_stream).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if lines.len() < 32 {
                    lines.push(redact_error(&line));
                }
            }
        }
        lines.join(" | ")
    });

    if let Some(out_stream) = stdout {
        let mut reader = BufReader::new(out_stream).lines();
        loop {
            tokio::select! {
                _ = cancel.wait_cancelled() => {
                    let _ = child.kill().await;
                    drop(job_guard);
                    return Err(AppError::Cancelled { operation_id: None });
                }
                line_res = reader.next_line() => {
                    match line_res {
                        Ok(Some(line)) => {
                            let pct = parse_progress_percent(&line);
                            on_progress(NM3u8dlProgress {
                                percent: pct,
                                status_line: redact_error(&line),
                            });
                        }
                        Ok(None) => break,
                        Err(_) => break,
                    }
                }
            }
        }
    }

    let status = tokio::select! {
        _ = cancel.wait_cancelled() => {
            let _ = child.kill().await;
            drop(job_guard);
            return Err(AppError::Cancelled { operation_id: None });
        }
        res = child.wait() => res.map_err(|e| AppError::io(redact_error(&e.to_string())))?,
    };

    let stderr_summary = stderr_task.await.unwrap_or_default();
    drop(job_guard);

    if !status.success() {
        let msg = if stderr_summary.is_empty() {
            format!("N_m3u8DL-RE exited with status {}", status.code().unwrap_or(-1))
        } else {
            stderr_summary
        };
        return Err(AppError::network(redact_error(&msg)));
    }

    locate_output_file(&req.save_dir, &req.save_name)
        .ok_or_else(|| AppError::io("N_m3u8DL-RE finished but output file was not found"))
}

fn locate_output_file(save_dir: &Path, save_name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(save_dir).ok()?;
    let prefix = format!("{save_name}.");
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == save_name || name.starts_with(&prefix) {
            if !name.ends_with(".part") && !name.ends_with(".tmp") {
                return Some(path);
            }
        }
    }
    None
}
