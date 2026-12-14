use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};
use sv_core::AppError;
use thiserror::Error;

/// Bytes re-requested before the retained partial's end when resuming without
/// an `ETag`/`Last-Modified` validator.
pub const OVERLAP_VERIFICATION_BYTES: usize = 262_144;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("Retained partial does not match the server content")]
pub struct OverlapMismatchError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RangeNotSatisfiableAction {
    Complete,
    Restart,
    Retain,
}

#[derive(Debug, Clone)]
pub struct OverlapVerifier {
    expected: Vec<u8>,
    verified_bytes: usize,
}

impl OverlapVerifier {
    pub fn new(expected: Vec<u8>) -> Self {
        Self {
            expected,
            verified_bytes: 0,
        }
    }

    pub fn is_complete(&self) -> bool {
        self.verified_bytes >= self.expected.len()
    }

    pub fn verified_bytes(&self) -> usize {
        self.verified_bytes
    }

    pub fn expected_len(&self) -> usize {
        self.expected.len()
    }

    /// Compares leading bytes against the remaining expected overlap window and
    /// returns the subslice of post-overlap bytes ready to append to `.part`.
    pub fn verify_chunk<'a>(&mut self, chunk: &'a [u8]) -> Result<&'a [u8], OverlapMismatchError> {
        if self.verified_bytes >= self.expected.len() {
            return Ok(chunk);
        }
        let remaining = self.expected.len() - self.verified_bytes;
        let overlap_len = remaining.min(chunk.len());
        let incoming = &chunk[..overlap_len];
        let expected_slice = &self.expected[self.verified_bytes..self.verified_bytes + overlap_len];
        if incoming != expected_slice {
            return Err(OverlapMismatchError);
        }
        self.verified_bytes += overlap_len;
        Ok(&chunk[overlap_len..])
    }
}

pub fn read_partial_tail(partial_path: &Path, start: u64, len: usize) -> Result<Vec<u8>, AppError> {
    let mut file = File::open(partial_path)?;
    file.seek(SeekFrom::Start(start))?;
    let mut buf = vec![0u8; len];
    let mut filled = 0usize;
    while filled < len {
        let read = file.read(&mut buf[filled..])?;
        if read == 0 {
            return Err(AppError::io("Partial download shrank during resume"));
        }
        filled += read;
    }
    Ok(buf)
}

pub fn classify_range_not_satisfiable(
    confirmed_total: Option<u64>,
    identity_proven: bool,
    resume_offset: u64,
    retained_offset: u64,
) -> RangeNotSatisfiableAction {
    let at_exact_eof = resume_offset == retained_offset;
    if at_exact_eof && identity_proven && confirmed_total == Some(retained_offset) {
        return RangeNotSatisfiableAction::Complete;
    }
    let Some(total) = confirmed_total else {
        return RangeNotSatisfiableAction::Retain;
    };
    if total < resume_offset || (total == resume_offset && !at_exact_eof) {
        return RangeNotSatisfiableAction::Restart;
    }
    RangeNotSatisfiableAction::Retain
}

pub fn extract_strong_validator(headers: &HeaderMap) -> Option<String> {
    if let Some(etag) = headers
        .get(reqwest::header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with("W/"))
    {
        return Some(etag.to_string());
    }
    headers
        .get(reqwest::header::LAST_MODIFIED)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn parse_content_range_start(headers: &HeaderMap) -> Option<u64> {
    let raw = headers
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())?;
    let rest = raw.trim().strip_prefix("bytes ")?.trim_start();
    let start_str = rest.split('-').next()?;
    start_str.trim().parse::<u64>().ok()
}

pub fn parse_content_range_total(headers: &HeaderMap) -> Option<u64> {
    let raw = headers
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())?;
    let total_str = raw.trim().rsplit('/').next()?.trim();
    if total_str == "*" {
        return None;
    }
    total_str.parse::<u64>().ok()
}

pub fn parse_unsatisfied_range_total(headers: &HeaderMap) -> Option<u64> {
    let raw = headers
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())?;
    let rest = raw.trim().strip_prefix("bytes */")?;
    rest.trim().parse::<u64>().ok()
}
