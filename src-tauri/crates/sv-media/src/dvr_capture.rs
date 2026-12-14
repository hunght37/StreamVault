use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sv_core::{
    assert_remote_url_allowed, AppError, ChannelDrm, MediaToolKind, RecordingItem,
    RecordingProgramSnapshot, RecordingSourceType, RecordingStatus, UrlSafetyPolicy,
};
use sv_db::DbHandle;

use crate::download_worker::MediaToolSettings;
use crate::dvr_ffmpeg::{run_ffmpeg_capture_with_policy, DvrFfmpegRequest};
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
            assert_remote_url_allowed(trimmed, policy)?;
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
            assert_remote_url_allowed(&probe, policy)?;
        }
        _ => {
            assert_remote_url_allowed(trimmed, policy)?;
        }
    }
    Ok(parsed)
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
    let lower_path = parsed.path().to_ascii_lowercase();
    let is_hls_or_dash = lower_path.ends_with(".m3u8") || lower_path.ends_with(".mpd");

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
                save_dir,
                tmp_dir: tmp_dir.clone(),
                save_name,
                ffmpeg_path: ffmpeg,
                headers,
                drm,
                url_policy: policy,
            };
            let res = run_live_capture(&n_m3u8dl, &req, cancel).await;
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return res;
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
