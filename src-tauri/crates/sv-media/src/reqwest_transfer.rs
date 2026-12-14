use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, HeaderValue, ACCEPT_ENCODING, IF_RANGE, RANGE};
use reqwest::{Method, StatusCode};
use sv_core::{redact_error, AppError};

use crate::file_reservation::{find_available_final_path, partial_file_size};
use crate::http_client::{build_media_http_client, send_with_validated_redirects};
use crate::overlap_verifier::{
    classify_range_not_satisfiable, extract_strong_validator, parse_content_range_start,
    parse_content_range_total, parse_unsatisfied_range_total, read_partial_tail,
    OverlapMismatchError, OverlapVerifier, RangeNotSatisfiableAction, OVERLAP_VERIFICATION_BYTES,
};
pub use crate::transfer_types::{
    DirectTransferOutcome, DirectTransferRequest, TransferCancelSignal, TransferProgressUpdate,
};

const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(250);

enum AttemptResult {
    Completed(DirectTransferOutcome),
    RestartFromZero,
}

pub async fn transfer_direct_file<F>(
    request: &DirectTransferRequest,
    cancel: &TransferCancelSignal,
    mut on_progress: F,
) -> Result<DirectTransferOutcome, AppError>
where
    F: FnMut(TransferProgressUpdate),
{
    let client = build_media_http_client(Duration::from_secs(15))?;
    let mut current_validator = request.resume_validator.clone();
    let mut force_restart_from_zero = false;

    for attempt in 0..=1 {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled { operation_id: None });
        }
        let retained_bytes = if force_restart_from_zero {
            truncate_part_file(&request.part_path)?;
            current_validator = None;
            0
        } else {
            partial_file_size(&request.part_path)?
        };

        match run_single_attempt(
            &client,
            request,
            retained_bytes,
            current_validator.as_deref(),
            cancel,
            &mut on_progress,
        )
        .await?
        {
            AttemptResult::Completed(outcome) => return Ok(outcome),
            AttemptResult::RestartFromZero if attempt == 0 => {
                force_restart_from_zero = true;
                continue;
            }
            AttemptResult::RestartFromZero => {
                return Err(AppError::network(
                    "Remote file changed during transfer; restart failed",
                ));
            }
        }
    }

    Err(AppError::network("Direct transfer failed"))
}

async fn run_single_attempt<F>(
    client: &reqwest::Client,
    request: &DirectTransferRequest,
    retained_bytes: u64,
    stored_validator: Option<&str>,
    cancel: &TransferCancelSignal,
    on_progress: &mut F,
) -> Result<AttemptResult, AppError>
where
    F: FnMut(TransferProgressUpdate),
{
    let mut extra = HeaderMap::new();
    extra.insert(ACCEPT_ENCODING, HeaderValue::from_static("identity"));

    let mut requested_offset = 0u64;
    let mut overlap_expected: Option<Vec<u8>> = None;

    if retained_bytes > 0 {
        if let Some(validator) = stored_validator {
            requested_offset = retained_bytes;
            extra.insert(
                RANGE,
                HeaderValue::from_str(&format!("bytes={requested_offset}-"))
                    .map_err(|_| AppError::validation("Invalid Range offset"))?,
            );
            if let Ok(val) = HeaderValue::from_str(validator) {
                extra.insert(IF_RANGE, val);
            }
        } else {
            let overlap_len = (retained_bytes as usize).min(OVERLAP_VERIFICATION_BYTES);
            requested_offset = retained_bytes - overlap_len as u64;
            let tail = read_partial_tail(&request.part_path, requested_offset, overlap_len)?;
            overlap_expected = Some(tail);
            extra.insert(
                RANGE,
                HeaderValue::from_str(&format!("bytes={requested_offset}-"))
                    .map_err(|_| AppError::validation("Invalid Range offset"))?,
            );
        }
    }

    let mut resp = send_with_validated_redirects(
        client,
        Method::GET,
        &request.url,
        request.headers.as_ref(),
        extra,
        request.url_policy,
    )
    .await?;

    let status = resp.status();
    if status == StatusCode::RANGE_NOT_SATISFIABLE {
        let confirmed_total = parse_unsatisfied_range_total(resp.headers());
        return match classify_range_not_satisfiable(
            confirmed_total,
            stored_validator.is_some(),
            requested_offset,
            retained_bytes,
        ) {
            RangeNotSatisfiableAction::Complete => {
                let final_path = promote_part_file(&request.part_path, &request.final_path)?;
                Ok(AttemptResult::Completed(DirectTransferOutcome {
                    final_path,
                    bytes_downloaded: retained_bytes,
                    total_bytes: retained_bytes,
                    resume_validator: stored_validator.map(str::to_string),
                }))
            }
            RangeNotSatisfiableAction::Restart => Ok(AttemptResult::RestartFromZero),
            RangeNotSatisfiableAction::Retain => Err(AppError::network(
                "Resume range not satisfiable; partial download retained",
            )),
        };
    }

    if !status.is_success() {
        return Err(AppError::network(format!(
            "Download request failed with HTTP {}",
            status.as_u16()
        )));
    }

    let response_validator = extract_strong_validator(resp.headers());
    let (append_offset, mut verifier, total_bytes) = if retained_bytes > 0
        && status == StatusCode::PARTIAL_CONTENT
    {
        if let (Some(expected_val), Some(actual_val)) =
            (stored_validator, response_validator.as_deref())
        {
            if actual_val != expected_val {
                return Ok(AttemptResult::RestartFromZero);
            }
        }
        let start = parse_content_range_start(resp.headers())
            .ok_or_else(|| AppError::network("Missing Content-Range start on 206 response"))?;
        if start != requested_offset {
            return Err(AppError::network("Server returned an invalid resume range"));
        }
        let total = parse_content_range_total(resp.headers()).or_else(|| {
            resp.content_length().map(|len| start.saturating_add(len))
        });
        if total.is_some_and(|t| t < retained_bytes) {
            return Ok(AttemptResult::RestartFromZero);
        }
        (retained_bytes, overlap_expected.map(OverlapVerifier::new), total)
    } else {
        if retained_bytes > 0 {
            truncate_part_file(&request.part_path)?;
        }
        (0u64, None, resp.content_length())
    };

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .open(&request.part_path)?;
    if append_offset == 0 {
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
    } else {
        file.seek(SeekFrom::Start(append_offset))?;
    }

    let mut bytes_written = append_offset;
    let idle_timeout = request.idle_timeout.unwrap_or(DEFAULT_IDLE_TIMEOUT);
    let mut last_emit = Instant::now() - PROGRESS_EMIT_INTERVAL;
    let initial_validator = if verifier.as_ref().is_none_or(OverlapVerifier::is_complete) {
        response_validator.clone()
    } else {
        None
    };

    on_progress(TransferProgressUpdate {
        bytes_downloaded: bytes_written,
        total_bytes,
        resume_validator: initial_validator,
    });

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
                        return Err(AppError::network("Download stalled (30s idle timeout)"));
                    }
                }
            }
        };

        let Some(chunk) = next_chunk else {
            break;
        };

        let to_write: &[u8] = if let Some(ref mut v) = verifier {
            match v.verify_chunk(&chunk) {
                Ok(slice) => slice,
                Err(OverlapMismatchError) => {
                    drop(file);
                    return Ok(AttemptResult::RestartFromZero);
                }
            }
        } else {
            &chunk
        };

        if !to_write.is_empty() {
            file.write_all(to_write)?;
            bytes_written = bytes_written.saturating_add(to_write.len() as u64);
        }

        if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL {
            last_emit = Instant::now();
            let promoted_validator = if verifier.as_ref().is_none_or(OverlapVerifier::is_complete) {
                response_validator.clone()
            } else {
                None
            };
            on_progress(TransferProgressUpdate {
                bytes_downloaded: bytes_written,
                total_bytes,
                resume_validator: promoted_validator,
            });
        }
    }

    file.flush()?;
    drop(file);

    if let Some(ref v) = verifier {
        if !v.is_complete() {
            if total_bytes.is_some_and(|t| t < retained_bytes) {
                return Ok(AttemptResult::RestartFromZero);
            }
            return Err(AppError::network(
                "Resume response ended before overlap window completed",
            ));
        }
    }

    if let Some(expected_total) = total_bytes {
        if bytes_written < expected_total {
            return Err(AppError::network(format!(
                "Transfer ended early at {bytes_written} of {expected_total} bytes"
            )));
        }
    }

    let final_path = promote_part_file(&request.part_path, &request.final_path)?;
    on_progress(TransferProgressUpdate {
        bytes_downloaded: bytes_written,
        total_bytes: total_bytes.or(Some(bytes_written)),
        resume_validator: response_validator.clone(),
    });

    Ok(AttemptResult::Completed(DirectTransferOutcome {
        final_path,
        bytes_downloaded: bytes_written,
        total_bytes: total_bytes.unwrap_or(bytes_written),
        resume_validator: response_validator,
    }))
}

fn truncate_part_file(part_path: &PathBuf) -> Result<(), AppError> {
    let file = OpenOptions::new().create(true).write(true).open(part_path)?;
    file.set_len(0)?;
    Ok(())
}

fn promote_part_file(part_path: &PathBuf, target_path: &PathBuf) -> Result<PathBuf, AppError> {
    let dest = if target_path.exists() {
        find_available_final_path(target_path)
    } else {
        target_path.clone()
    };
    fs::rename(part_path, &dest)?;
    Ok(dest)
}
