use std::path::{Path, PathBuf};
use std::sync::Arc;

use sv_core::{
    AppError, ChannelDrm, DownloadContentType, DownloadItem, DownloadStatus, MediaToolKind,
    UrlSafetyPolicy,
};
use sv_db::DbHandle;

use crate::catchup_ts::{download_catchup_ts, CatchupTransferRequest};
use crate::file_reservation::{partial_download_path, reserve_download_part, sanitize_filename_stem};
use crate::locator::resolve_media_tool;
use crate::n_m3u8dl_runner::{run_n_m3u8dl, NM3u8dlRequest};
use crate::reqwest_transfer::{transfer_direct_file, DirectTransferRequest, TransferCancelSignal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadRoute {
    NM3u8dlRe,
    ReqwestDirect,
    CatchupTs,
}

#[derive(Debug, Clone, Default)]
pub struct MediaToolSettings {
    pub n_m3u8dl_re_path: Option<String>,
    pub ffmpeg_path: Option<String>,
    pub resource_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub id: i64,
    pub status: DownloadStatus,
    pub bytes_downloaded: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

pub fn select_download_route(
    url: &str,
    content_type: DownloadContentType,
    drm: Option<&ChannelDrm>,
) -> DownloadRoute {
    let lower_path = url::Url::parse(url.trim())
        .map(|u| u.path().to_ascii_lowercase())
        .unwrap_or_else(|_| url.to_ascii_lowercase());
    let is_manifest = lower_path.ends_with(".m3u8")
        || lower_path.ends_with(".m3u")
        || lower_path.ends_with(".mpd");
    let has_clearkey = drm.is_some_and(|d| {
        d.supported
            && d.license_type.eq_ignore_ascii_case("clearkey")
            && d.clear_keys.as_ref().is_some_and(|k| !k.is_empty())
    });

    if is_manifest || has_clearkey {
        return DownloadRoute::NM3u8dlRe;
    }
    if content_type == DownloadContentType::Catchup {
        return DownloadRoute::CatchupTs;
    }
    DownloadRoute::ReqwestDirect
}

pub async fn execute_download_item(
    db: &DbHandle,
    item: &DownloadItem,
    download_dir: &Path,
    tools: &MediaToolSettings,
    url_policy: UrlSafetyPolicy,
    cancel: &TransferCancelSignal,
    emit: Arc<dyn Fn(DownloadProgressEvent) + Send + Sync>,
) -> Result<(PathBuf, u64, Option<u64>, Option<String>), AppError> {
    let route = select_download_route(&item.url, item.content_type, item.drm.as_ref());
    let (file_path, part_path) = match item.file_path.as_deref() {
        Some(existing) if !existing.trim().is_empty() => {
            let final_p = PathBuf::from(existing);
            let part_p = partial_download_path(&final_p);
            (final_p, part_p)
        }
        _ => {
            let fallback_ext = match route {
                DownloadRoute::CatchupTs => "ts",
                DownloadRoute::NM3u8dlRe | DownloadRoute::ReqwestDirect => "mp4",
            };
            let req_name = item
                .file_name
                .clone()
                .unwrap_or_else(|| format!("{}.{fallback_ext}", sanitize_filename_stem(&item.title)));
            let reserved = reserve_download_part(download_dir, &req_name)?;
            let id = item.id;
            let fp_str = reserved.file_path.to_string_lossy().into_owned();
            db.write(format!("dl-reserve-{id}"), move |conn, _| {
                sv_db::repos::downloads::update_download_status(
                    conn,
                    id,
                    DownloadStatus::Downloading,
                    Some(&fp_str),
                    None,
                )
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))?;
            (reserved.file_path, reserved.part_path)
        }
    };

    match route {
        DownloadRoute::NM3u8dlRe => {
            let n_m3u8dl = resolve_media_tool(
                MediaToolKind::NM3u8dlRe,
                tools.n_m3u8dl_re_path.as_deref(),
                tools.resource_dir.as_deref(),
            )?;
            let ffmpeg = resolve_media_tool(
                MediaToolKind::Ffmpeg,
                tools.ffmpeg_path.as_deref(),
                tools.resource_dir.as_deref(),
            )
            .ok();
            let save_dir = file_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| download_dir.to_path_buf());
            let tmp_dir = save_dir.join(".sv-tmp").join(item.id.to_string());
            let save_name = file_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("download")
                .to_string();

            let req = NM3u8dlRequest {
                url: item.url.clone(),
                save_dir,
                tmp_dir: tmp_dir.clone(),
                save_name,
                ffmpeg_path: ffmpeg,
                headers: item.request_headers.clone(),
                drm: item.drm.clone(),
                url_policy,
            };
            let id = item.id;
            let out_path = run_n_m3u8dl(&n_m3u8dl, &req, cancel, |prog| {
                let pct = prog.percent.unwrap_or(0) as u64;
                emit(DownloadProgressEvent {
                    id,
                    status: DownloadStatus::Downloading,
                    bytes_downloaded: pct,
                    total_bytes: Some(100),
                    file_path: None,
                    error_message: None,
                });
            })
            .await?;
            let _ = std::fs::remove_dir_all(&tmp_dir);
            let _ = std::fs::remove_file(&part_path);
            let final_bytes = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
            Ok((out_path, final_bytes, Some(final_bytes), None))
        }
        DownloadRoute::CatchupTs => {
            let duration_secs = parse_catchup_duration(&item.catchup);
            let req = CatchupTransferRequest {
                download_id: item.id,
                url: item.url.clone(),
                headers: item.request_headers.clone(),
                directory: download_dir.to_path_buf(),
                part_path,
                final_path: file_path,
                duration_seconds: duration_secs,
                url_policy,
                idle_timeout: None,
            };
            let id = item.id;
            let db_clone = db.clone();
            let outcome = download_catchup_ts(Some(db), &req, cancel, |upd| {
                emit(DownloadProgressEvent {
                    id,
                    status: DownloadStatus::Downloading,
                    bytes_downloaded: upd.bytes_downloaded,
                    total_bytes: upd.total_bytes,
                    file_path: None,
                    error_message: None,
                });
                let db_inner = db_clone.clone();
                let bytes = upd.bytes_downloaded;
                let total = upd.total_bytes;
                tokio::spawn(async move {
                    let _ = db_inner
                        .write(format!("dl-prog-{id}"), move |conn, _| {
                            sv_db::repos::downloads::update_download_progress(
                                conn, id, bytes, total, None,
                            )
                        })
                        .await;
                });
            })
            .await?;
            Ok((
                outcome.final_path,
                outcome.bytes_downloaded,
                Some(outcome.bytes_downloaded),
                None,
            ))
        }
        DownloadRoute::ReqwestDirect => {
            let req = DirectTransferRequest {
                url: item.url.clone(),
                headers: item.request_headers.clone(),
                part_path,
                final_path: file_path,
                resume_validator: item.resume_validator.clone(),
                url_policy,
                idle_timeout: None,
            };
            let id = item.id;
            let db_clone = db.clone();
            let outcome = transfer_direct_file(&req, cancel, |upd| {
                emit(DownloadProgressEvent {
                    id,
                    status: DownloadStatus::Downloading,
                    bytes_downloaded: upd.bytes_downloaded,
                    total_bytes: upd.total_bytes,
                    file_path: None,
                    error_message: None,
                });
                let db_inner = db_clone.clone();
                let bytes = upd.bytes_downloaded;
                let total = upd.total_bytes;
                let validator = upd.resume_validator.clone();
                tokio::spawn(async move {
                    let _ = db_inner
                        .write(format!("dl-prog-{id}"), move |conn, _| {
                            sv_db::repos::downloads::update_download_progress(
                                conn,
                                id,
                                bytes,
                                total,
                                validator.as_deref(),
                            )
                        })
                        .await;
                });
            })
            .await?;
            Ok((
                outcome.final_path,
                outcome.bytes_downloaded,
                Some(outcome.total_bytes),
                outcome.resume_validator,
            ))
        }
    }
}

fn parse_catchup_duration(catchup_json: &Option<String>) -> u64 {
    let Some(raw) = catchup_json.as_deref() else {
        return 3600;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return 3600;
    };
    let start = val.get("startTimestamp").and_then(|v| v.as_i64()).unwrap_or(0);
    let stop = val.get("stopTimestamp").and_then(|v| v.as_i64()).unwrap_or(0);
    if stop > start {
        (stop - start) as u64
    } else {
        3600
    }
}
