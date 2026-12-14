use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, HeaderValue, ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_TYPE};
use reqwest::Method;
use sv_core::{redact_error, AppError, UrlSafetyPolicy};
use sv_db::DbHandle;

use crate::file_reservation::{available_disk_bytes, find_available_final_path};
use crate::http_client::{build_media_http_client, send_with_validated_redirects};
use crate::reqwest_transfer::{TransferCancelSignal, TransferProgressUpdate};

pub const TS_PACKET_SIZE: usize = 188;
pub const TS_SYNC_BYTE: u8 = 0x47;
pub const TS_MIN_PACKETS: usize = 3;
pub const ARCHIVE_DISK_RESERVE_BYTES: u64 = 1024 * 1024 * 1024;
pub const ARCHIVE_MAX_BYTES: u64 = 64 * 1024 * 1024 * 1024;
pub const ARCHIVE_BITRATE_CAP_BPS: u64 = 12_500_000;
const DISK_CHECK_INTERVAL_BYTES: u64 = 16 * 1024 * 1024;
const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(250);

/// Verifies every 188-byte MPEG-TS packet starts with sync byte `0x47` across chunk boundaries.
#[derive(Debug, Default)]
pub struct TsSyncValidator {
    bytes_seen: u64,
}

impl TsSyncValidator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bytes_seen(&self) -> u64 {
        self.bytes_seen
    }

    pub fn feed(&mut self, chunk: &[u8]) -> Result<(), AppError> {
        let mut offset = (TS_PACKET_SIZE - (self.bytes_seen as usize % TS_PACKET_SIZE)) % TS_PACKET_SIZE;
        while offset < chunk.len() {
            if chunk[offset] != TS_SYNC_BYTE {
                return Err(AppError::validation(
                    "The provider did not return a valid TS archive (missing 0x47 sync byte)",
                ));
            }
            offset += TS_PACKET_SIZE;
        }
        self.bytes_seen = self.bytes_seen.saturating_add(chunk.len() as u64);
        Ok(())
    }

    pub fn finish(&self) -> Result<(), AppError> {
        let min_bytes = (TS_PACKET_SIZE * TS_MIN_PACKETS) as u64;
        if self.bytes_seen < min_bytes || (self.bytes_seen as usize) % TS_PACKET_SIZE != 0 {
            return Err(AppError::validation(
                "The TS archive stream is empty or incomplete",
            ));
        }
        Ok(())
    }
}

pub fn compute_archive_byte_limit(
    directory: &Path,
    duration_seconds: u64,
    declared_bytes: Option<u64>,
) -> Result<u64, AppError> {
    let available = available_disk_bytes(directory)?.saturating_sub(ARCHIVE_DISK_RESERVE_BYTES);
    let bitrate_cap = duration_seconds
        .saturating_add(60)
        .saturating_mul(ARCHIVE_BITRATE_CAP_BPS);
    let limit = bitrate_cap.min(ARCHIVE_MAX_BYTES).min(available / 2);
    let min_bytes = (TS_PACKET_SIZE * TS_MIN_PACKETS) as u64;
    if limit < min_bytes || declared_bytes.is_some_and(|declared| declared > limit) {
        return Err(AppError::validation(
            "Archive download exceeds the size or free-space limit",
        ));
    }
    Ok(limit)
}

#[derive(Debug, Clone)]
pub struct CatchupTransferRequest {
    pub download_id: i64,
    pub url: String,
    pub headers: Option<BTreeMap<String, String>>,
    pub directory: PathBuf,
    pub part_path: PathBuf,
    pub final_path: PathBuf,
    pub duration_seconds: u64,
    pub url_policy: UrlSafetyPolicy,
    pub idle_timeout: Option<Duration>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatchupTransferOutcome {
    pub final_path: PathBuf,
    pub bytes_downloaded: u64,
}

pub async fn download_catchup_ts<F>(
    db: Option<&DbHandle>,
    req: &CatchupTransferRequest,
    cancel: &TransferCancelSignal,
    mut on_progress: F,
) -> Result<CatchupTransferOutcome, AppError>
where
    F: FnMut(TransferProgressUpdate),
{
    if cancel.is_cancelled() {
        return Err(AppError::Cancelled { operation_id: None });
    }

    let client = build_media_http_client(Duration::from_secs(15))?;
    let mut extra = HeaderMap::new();
    extra.insert(ACCEPT_ENCODING, HeaderValue::from_static("identity"));

    let mut resp = send_with_validated_redirects(
        &client,
        Method::GET,
        &req.url,
        req.headers.as_ref(),
        extra,
        req.url_policy,
    )
    .await?;

    if !resp.status().is_success() {
        return Err(AppError::network(format!(
            "Catch-up archive returned HTTP {}",
            resp.status().as_u16()
        )));
    }

    validate_catchup_response_headers(resp.headers())?;
    let declared_len = resp.content_length().filter(|&v| v > 0);
    let byte_limit = compute_archive_byte_limit(&req.directory, req.duration_seconds, declared_len)?;

    if let Some(db_handle) = db {
        let dl_id = req.download_id;
        let proof = serde_json::json!({
            "kind": "catchup-ts-start",
            "partPath": req.part_path.to_string_lossy(),
            "byteLimit": byte_limit,
        })
        .to_string();
        db_handle
            .write(format!("catchup-proof-{dl_id}"), move |conn, _| {
                sv_db::repos::downloads::record_archive_finalization(conn, dl_id, &proof)
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))?;
    }

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&req.part_path)?;
    let mut validator = TsSyncValidator::new();
    let mut bytes_written = 0u64;
    let mut since_disk_check = 0u64;
    let idle_timeout = req.idle_timeout.unwrap_or(DEFAULT_IDLE_TIMEOUT);
    let mut last_emit = Instant::now() - PROGRESS_EMIT_INTERVAL;

    loop {
        let next_chunk = tokio::select! {
            _ = cancel.wait_cancelled() => {
                file.flush()?;
                return Err(AppError::Cancelled { operation_id: None });
            }
            res = tokio::time::timeout(idle_timeout, resp.chunk()) => {
                match res {
                    Ok(Ok(opt)) => opt,
                    Ok(Err(err)) => {
                        file.flush()?;
                        return Err(AppError::network(redact_error(&err.to_string())));
                    }
                    Err(_) => {
                        file.flush()?;
                        return Err(AppError::network("Catch-up download stalled (30s idle timeout)"));
                    }
                }
            }
        };

        let Some(chunk) = next_chunk else {
            break;
        };

        let next_total = bytes_written.saturating_add(chunk.len() as u64);
        if next_total > byte_limit {
            return Err(AppError::validation(
                "Archive download exceeded allowed size or free-space budget",
            ));
        }

        since_disk_check = since_disk_check.saturating_add(chunk.len() as u64);
        if since_disk_check >= DISK_CHECK_INTERVAL_BYTES {
            since_disk_check = 0;
            let avail =
                available_disk_bytes(&req.directory)?.saturating_sub(ARCHIVE_DISK_RESERVE_BYTES);
            if avail < next_total {
                return Err(AppError::validation(
                    "Insufficient free disk space to continue archive download",
                ));
            }
        }

        validator.feed(&chunk)?;
        file.write_all(&chunk)?;
        bytes_written = next_total;

        if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL {
            last_emit = Instant::now();
            on_progress(TransferProgressUpdate {
                bytes_downloaded: bytes_written,
                total_bytes: declared_len,
                resume_validator: None,
            });
        }
    }

    file.flush()?;
    drop(file);

    validator.finish()?;
    if let Some(expected) = declared_len {
        if bytes_written != expected {
            return Err(AppError::network(
                "The catch-up archive stream ended before it was complete",
            ));
        }
    }

    let post_avail = available_disk_bytes(&req.directory)?.saturating_sub(ARCHIVE_DISK_RESERVE_BYTES);
    if post_avail < bytes_written {
        return Err(AppError::validation(
            "Insufficient free disk space after archive capture",
        ));
    }

    let final_path = if req.final_path.exists() {
        find_available_final_path(&req.final_path)
    } else {
        req.final_path.clone()
    };
    fs::rename(&req.part_path, &final_path)?;

    on_progress(TransferProgressUpdate {
        bytes_downloaded: bytes_written,
        total_bytes: Some(bytes_written),
        resume_validator: None,
    });

    Ok(CatchupTransferOutcome {
        final_path,
        bytes_downloaded: bytes_written,
    })
}

fn validate_catchup_response_headers(headers: &HeaderMap) -> Result<(), AppError> {
    if let Some(ct) = headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok()) {
        let lower = ct.to_ascii_lowercase();
        if lower.contains("mpegurl")
            || lower.contains("html")
            || lower.contains("json")
            || lower.contains("xml")
            || lower.contains("text/plain")
        {
            return Err(AppError::validation(
                "The provider did not return a TS archive",
            ));
        }
    }
    if let Some(enc) = headers.get(CONTENT_ENCODING).and_then(|v| v.to_str().ok()) {
        if !enc.trim().eq_ignore_ascii_case("identity") && !enc.trim().is_empty() {
            return Err(AppError::validation(
                "Archive download requires unencoded TS response",
            ));
        }
    }
    Ok(())
}
