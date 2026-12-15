use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use sv_core::{
    configure_no_window, redact_error, sanitize_http_headers, AppError, ChannelDrm,
    UrlSafetyPolicy, WinJobGuard,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStdin};

use crate::dvr_capture::validate_dvr_stream_url;
use crate::reqwest_transfer::TransferCancelSignal;

pub const DEFAULT_FFMPEG_GRACE_STOP: Duration = Duration::from_millis(1500);
const DEFAULT_INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_STDERR_BYTES: usize = 8192;

#[derive(Debug, Clone)]
pub struct DvrFfmpegRequest {
    pub url: String,
    pub headers: Option<BTreeMap<String, String>>,
    pub drm: Option<ChannelDrm>,
    pub output_path: Option<PathBuf>,
}

pub fn extract_single_clearkey_hex(drm: Option<&ChannelDrm>) -> Option<String> {
    let drm = drm?;
    if !drm.supported || !drm.license_type.eq_ignore_ascii_case("clearkey") {
        return None;
    }
    let keys = drm.clear_keys.as_ref()?;
    let mut unique = std::collections::BTreeSet::new();
    for raw in keys.values() {
        let clean = raw.trim().to_ascii_lowercase();
        if clean.len() == 32 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
            unique.insert(clean);
        }
    }
    if unique.len() == 1 {
        unique.into_iter().next()
    } else {
        None
    }
}

pub fn is_hls_or_dash_url(parsed: &url::Url) -> bool {
    let lower_path = parsed.path().to_ascii_lowercase();
    if lower_path.ends_with(".m3u8") || lower_path.ends_with(".mpd") {
        return true;
    }
    if let Some(query) = parsed.query() {
        let lower_query = query.to_ascii_lowercase();
        if lower_query.contains(".m3u8")
            || lower_query.contains(".mpd")
            || parsed.query_pairs().any(|(k, v)| {
                let kl = k.to_ascii_lowercase();
                let vl = v.to_ascii_lowercase();
                (kl == "output" || kl == "type" || kl == "format")
                    && (vl == "m3u8" || vl == "hls" || vl == "mpd" || vl == "dash")
            })
        {
            return true;
        }
    }
    false
}

pub fn build_args(req: &DvrFfmpegRequest) -> Result<Vec<String>, AppError> {
    if req.url.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
        return Err(AppError::validation("Invalid stream URL"));
    }
    let parsed = url::Url::parse(req.url.trim())
        .map_err(|_| AppError::validation("Invalid stream URL for ffmpeg"))?;
    let scheme = parsed.scheme();
    if !matches!(scheme, "http" | "https" | "rtsp" | "rtsps" | "rtmp" | "rtmps") {
        return Err(AppError::validation(format!(
            "Unsupported stream scheme '{scheme}' for ffmpeg DVR"
        )));
    }

    if let Some(ref drm) = req.drm {
        if !drm.supported {
            return Err(AppError::validation(format!(
                "DRM ({}) is not supported for DVR recording",
                drm.license_type
            )));
        }
    }

    let mut args = vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-protocol_whitelist".to_string(),
        "hls,applehttp,http,https,httpproxy,tcp,tls,crypto,data,rtsp,rtsps,rtmp,rtmps".to_string(),
    ];

    if matches!(scheme, "http" | "https") {
        args.push("-rw_timeout".to_string());
        args.push("30000000".to_string());

        if !is_hls_or_dash_url(&parsed) {
            args.extend([
                "-reconnect".to_string(),
                "1".to_string(),
                "-reconnect_streamed".to_string(),
                "1".to_string(),
                "-reconnect_delay_max".to_string(),
                "5".to_string(),
            ]);
        }

        if let Some(ref raw_headers) = req.headers {
            let mut header_lines = Vec::new();
            for (name, value) in sanitize_http_headers(raw_headers) {
                if name.eq_ignore_ascii_case("user-agent") {
                    args.push("-user_agent".to_string());
                    args.push(value);
                } else {
                    header_lines.push(format!("{name}: {value}"));
                }
            }
            if !header_lines.is_empty() {
                args.push("-headers".to_string());
                args.push(format!("{}\r\n", header_lines.join("\r\n")));
            }
        }

        if let Some(hex_key) = extract_single_clearkey_hex(req.drm.as_ref()) {
            args.push("-cenc_decryption_key".to_string());
            args.push(hex_key);
        }
    } else if matches!(scheme, "rtsp" | "rtsps") {
        args.push("-rtsp_transport".to_string());
        args.push("tcp".to_string());
    }

    let output_target = req
        .output_path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "pipe:1".to_string());

    args.extend([
        "-fflags".to_string(),
        "+genpts".to_string(),
        "-i".to_string(),
        parsed.to_string(),
        "-c".to_string(),
        "copy".to_string(),
        "-map".to_string(),
        "0:v?".to_string(),
        "-map".to_string(),
        "0:a?".to_string(),
        "-avoid_negative_ts".to_string(),
        "make_zero".to_string(),
        "-f".to_string(),
        "mpegts".to_string(),
        output_target,
    ]);

    Ok(args)
}

/// Sends `q\n` to `ffmpeg` stdin and waits up to `grace_timeout` (`1500ms` default)
/// before forcefully killing the child process.
pub async fn stop_ffmpeg_gracefully(
    child: &mut Child,
    stdin: Option<ChildStdin>,
    grace_timeout: Duration,
) -> Result<Option<ExitStatus>, AppError> {
    if let Some(mut pipe_in) = stdin {
        let _ = pipe_in.write_all(b"q\n").await;
        let _ = pipe_in.flush().await;
        drop(pipe_in);
    }

    match tokio::time::timeout(grace_timeout, child.wait()).await {
        Ok(res) => Ok(Some(res.map_err(|e| AppError::io(redact_error(&e.to_string())))?)),
        Err(_) => {
            let _ = child.kill().await;
            let status = child.wait().await.ok();
            Ok(status)
        }
    }
}

pub async fn run_ffmpeg_capture(
    executable: &Path,
    req: &DvrFfmpegRequest,
    output_file: &Path,
    cancel: &TransferCancelSignal,
    grace_timeout: Option<Duration>,
    inactivity_timeout: Option<Duration>,
) -> Result<u64, AppError> {
    run_ffmpeg_capture_with_policy(
        executable,
        req,
        output_file,
        cancel,
        grace_timeout,
        inactivity_timeout,
        UrlSafetyPolicy::strict(),
    )
    .await
}

pub async fn run_ffmpeg_capture_with_policy(
    executable: &Path,
    req: &DvrFfmpegRequest,
    output_file: &Path,
    cancel: &TransferCancelSignal,
    grace_timeout: Option<Duration>,
    inactivity_timeout: Option<Duration>,
    url_policy: UrlSafetyPolicy,
) -> Result<u64, AppError> {
    validate_dvr_stream_url(&req.url, &url_policy)?;
    let mut pipe_req = req.clone();
    pipe_req.output_path = None;
    let args = build_args(&pipe_req)?;

    let mut std_cmd = Command::new(executable);
    std_cmd
        .args(&args)
        .stdin(Stdio::piped())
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

    let stdin = child.stdin.take();
    let mut stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let stderr_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(mut err_stream) = stderr {
            let mut chunk = [0u8; 1024];
            while buf.len() < MAX_STDERR_BYTES {
                match err_stream.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let take = n.min(MAX_STDERR_BYTES - buf.len());
                        buf.extend_from_slice(&chunk[..take]);
                    }
                }
            }
        }
        redact_error(&String::from_utf8_lossy(&buf))
    });

    let mut out_file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(output_file)?;
    let mut bytes_written = 0u64;
    let mut read_buf = [0u8; 32 * 1024];
    let idle = inactivity_timeout.unwrap_or(DEFAULT_INACTIVITY_TIMEOUT);
    let grace = grace_timeout.unwrap_or(DEFAULT_FFMPEG_GRACE_STOP);
    let mut stop_requested = false;
    let mut timed_out = false;

    if let Some(ref mut out_stream) = stdout {
        loop {
            tokio::select! {
                _ = cancel.wait_cancelled() => {
                    stop_requested = true;
                    break;
                }
                res = tokio::time::timeout(idle, out_stream.read(&mut read_buf)) => {
                    match res {
                        Ok(Ok(0)) => break,
                        Ok(Ok(n)) => {
                            out_file.write_all(&read_buf[..n])?;
                            bytes_written = bytes_written.saturating_add(n as u64);
                        }
                        Ok(Err(err)) => {
                            let _ = stop_ffmpeg_gracefully(&mut child, stdin, grace).await;
                            drop(job_guard);
                            return Err(AppError::io(redact_error(&err.to_string())));
                        }
                        Err(_) => {
                            timed_out = true;
                            break;
                        }
                    }
                }
            }
        }
    }

    out_file.flush()?;
    drop(out_file);

    let exit_status = if stop_requested || timed_out {
        stop_ffmpeg_gracefully(&mut child, stdin, grace).await?
    } else {
        drop(stdin);
        Some(
            child
                .wait()
                .await
                .map_err(|e| AppError::io(redact_error(&e.to_string())))?,
        )
    };

    let stderr_text = stderr_task.await.unwrap_or_default();
    drop(job_guard);

    if timed_out {
        return Err(AppError::network("FFmpeg DVR stream inactivity timeout"));
    }

    if stop_requested {
        return Ok(bytes_written);
    }

    if let Some(status) = exit_status {
        if !status.success() && bytes_written == 0 {
            let msg = if stderr_text.trim().is_empty() {
                format!("FFmpeg exited with status {}", status.code().unwrap_or(-1))
            } else {
                stderr_text
            };
            return Err(AppError::network(redact_error(&msg)));
        }
    }

    Ok(bytes_written)
}
