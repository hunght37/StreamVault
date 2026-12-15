use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sv_core::{
    assert_remote_url_allowed, AppError, ChannelDrm, MediaToolKind, RecordingItem,
    RecordingProgramSnapshot, RecordingSourceType, RecordingStatus, UrlSafetyPolicy,
};
use sv_db::DbHandle;

use crate::download_worker::MediaToolSettings;
use crate::dvr_ffmpeg::{is_hls_or_dash_url, run_ffmpeg_capture_with_policy, DvrFfmpegRequest};
use crate::dvr_n_m3u8dl::{run_live_capture, DvrNM3u8dlRequest};
use crate::file_reservation::sanitize_filename_stem;
use crate::locator::resolve_media_tool;
use crate::reqwest_transfer::TransferCancelSignal;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DvrStatusEvent {
    pub id: i64,
    pub status: RecordingStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    pub file_size_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DvrStartManualRequest {
    pub stream_url: String,
    pub fallback_stream_url: Option<String>,
    pub headers: Option<BTreeMap<String, String>>,
    pub drm: Option<ChannelDrm>,
    pub channel_name: String,
    pub channel_logo_url: Option<String>,
    pub playlist_id: Option<String>,
    pub playlist_name: Option<String>,
    pub source_type: Option<RecordingSourceType>,
    pub epg_channel_id: Option<String>,
    pub program_title: Option<String>,
    pub program_description: Option<String>,
    pub program_start: Option<String>,
    pub program_stop: Option<String>,
    pub recording_directory: Option<PathBuf>,
    pub source_item_key: Option<String>,
}

fn guard_dvr_url_error(err: AppError, policy: &UrlSafetyPolicy) -> AppError {
    match err {
        AppError::UnsafeUrl { message }
            if !policy.allow_private_networks
                && (message.contains("private")
                    || message.contains("local")
                    || message.contains("loopback")
                    || message.contains("reserved")) =>
        {
            AppError::unsafe_url(format!(
                "{message}. Blocked by DVR private-network guard; enable Private/LAN DVR or trust the host in Settings"
            ))
        }
        other => other,
    }
}

pub fn validate_dvr_stream_url(
    stream_url: &str,
    policy: &UrlSafetyPolicy,
) -> Result<url::Url, AppError> {
    let trimmed = stream_url.trim();
    if trimmed.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
        return Err(AppError::validation("Invalid stream URL"));
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| AppError::validation("Invalid stream URL for DVR"))?;
    match parsed.scheme() {
        "http" | "https" => {
            assert_remote_url_allowed(trimmed, policy)
                .map_err(|e| guard_dvr_url_error(e, policy))?;
        }
        "rtsp" | "rtsps" | "rtmp" | "rtmps" => {
            let host = parsed
                .host_str()
                .filter(|h| !h.is_empty())
                .ok_or_else(|| AppError::validation("DVR stream URL is missing host"))?;
            let default_port = match parsed.scheme() {
                "rtsp" => 554,
                "rtsps" => 322,
                "rtmp" => 1935,
                "rtmps" => 443,
                _ => 80,
            };
            let port = parsed.port().unwrap_or(default_port);
            let probe = format!("http://{host}:{port}/");
            assert_remote_url_allowed(&probe, policy)
                .map_err(|e| guard_dvr_url_error(e, policy))?;
        }
        _ => {
            assert_remote_url_allowed(trimmed, policy)
                .map_err(|e| guard_dvr_url_error(e, policy))?;
        }
    }
    Ok(parsed)
}

fn has_non_empty_capture_output(save_dir: &Path, save_name: &str) -> bool {
    let prefix = format!("{save_name}.");
    let Ok(entries) = std::fs::read_dir(save_dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if !path.is_file() {
            return false;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        (name == save_name || name.starts_with(&prefix))
            && !name.ends_with(".part")
            && !name.ends_with(".tmp")
            && std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false)
    })
}

pub async fn execute_capture(
    stream_url: &str,
    headers: Option<BTreeMap<String, String>>,
    drm: Option<ChannelDrm>,
    output_path: &Path,
    tools: &MediaToolSettings,
    policy: UrlSafetyPolicy,
    cancel: &TransferCancelSignal,
) -> Result<PathBuf, AppError> {
    let parsed = validate_dvr_stream_url(stream_url, &policy)?;
    let is_hls_or_dash = is_hls_or_dash_url(&parsed);

    if is_hls_or_dash {
        if let Ok(n_m3u8dl) = resolve_media_tool(
            MediaToolKind::NM3u8dlRe,
            tools.n_m3u8dl_re_path.as_deref(),
            tools.resource_dir.as_deref(),
        ) {
            let ffmpeg = resolve_media_tool(
                MediaToolKind::Ffmpeg,
                tools.ffmpeg_path.as_deref(),
                tools.resource_dir.as_deref(),
            )
            .ok();
            let save_dir = output_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            let save_name = output_path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(sanitize_filename_stem)
                .unwrap_or_else(|| "recording".to_string());
            let tmp_dir = save_dir.join(".sv-dvr-tmp").join(&save_name);
            let _ = std::fs::remove_file(output_path);
            let req = DvrNM3u8dlRequest {
                url: stream_url.to_string(),
                save_dir: save_dir.clone(),
                tmp_dir: tmp_dir.clone(),
                save_name: save_name.clone(),
                ffmpeg_path: ffmpeg,
                headers: headers.clone(),
                drm: drm.clone(),
                url_policy: policy,
            };
            let res = run_live_capture(&n_m3u8dl, &req, cancel).await;
            let _ = std::fs::remove_dir_all(&tmp_dir);
            match res {
                Ok(out) => return Ok(out),
                Err(err) => {
                    let unsupported_drm = drm.as_ref().is_some_and(|d| !d.supported)
                        || matches!(err, AppError::Validation { .. });
                    let cancelled =
                        cancel.is_cancelled() || matches!(err, AppError::Cancelled { .. });
                    let produced_bytes = has_non_empty_capture_output(&save_dir, &save_name);
                    if cancelled
                        || unsupported_drm
                        || matches!(err, AppError::UnsafeUrl { .. })
                        || produced_bytes
                    {
                        return Err(err);
                    }
                }
            }
        }
    }

    let ffmpeg = resolve_media_tool(
        MediaToolKind::Ffmpeg,
        tools.ffmpeg_path.as_deref(),
        tools.resource_dir.as_deref(),
    )?;
    let req = DvrFfmpegRequest {
        url: stream_url.to_string(),
        headers,
        drm,
        output_path: Some(output_path.to_path_buf()),
    };
    run_ffmpeg_capture_with_policy(&ffmpeg, &req, output_path, cancel, None, None, policy).await?;
    Ok(output_path.to_path_buf())
}

pub async fn enrich_programs_json(
    db: &DbHandle,
    row: &RecordingItem,
    ended_at: &str,
) -> Option<String> {
    let channel_key = row
        .epg_channel_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&row.channel_name)
        .to_string();
    let start_epoch = row
        .started_at
        .as_deref()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.timestamp() as f64);
    let end_epoch = chrono::DateTime::parse_from_rfc3339(ended_at)
        .ok()
        .map(|dt| dt.timestamp() as f64);

    let progs = db
        .read_epg(move |conn| {
            sv_db::repos::epg::get_epg_programs(conn, &channel_key, start_epoch, end_epoch, 50)
        })
        .await
        .ok()?;
    if progs.is_empty() {
        return None;
    }
    let snapshots: Vec<RecordingProgramSnapshot> = progs
        .into_iter()
        .map(|p| RecordingProgramSnapshot {
            title: p.title,
            description: p.desc,
            start: p.start,
            stop: p.stop,
        })
        .collect();
    serde_json::to_string(&snapshots).ok()
}
