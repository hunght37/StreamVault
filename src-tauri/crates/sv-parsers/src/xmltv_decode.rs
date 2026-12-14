use std::io::{BufRead, BufReader, Cursor, Read};

use flate2::bufread::MultiGzDecoder;
use xz2::bufread::XzDecoder;

use crate::error::ParserError;

pub const DEFAULT_XMLTV_CHANNEL_BATCH_SIZE: usize = 100;
pub const DEFAULT_XMLTV_PROGRAM_BATCH_SIZE: usize = 1000;
pub const DEFAULT_XMLTV_MAX_DECOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];
const XZ_MAGIC: [u8; 6] = [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00];

#[derive(Debug)]
pub(crate) struct DecompressionLimitError {
    pub limit: u64,
}

impl std::fmt::Display for DecompressionLimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "XMLTV stream exceeded maximum decompressed size of {} bytes",
            self.limit
        )
    }
}

impl std::error::Error for DecompressionLimitError {}

struct BoundedReader<R> {
    inner: R,
    limit: u64,
    bytes_read: u64,
    exceeded: bool,
}

impl<R> BoundedReader<R> {
    fn new(inner: R, limit: u64) -> Self {
        Self {
            inner,
            limit,
            bytes_read: 0,
            exceeded: false,
        }
    }
}

impl<R: Read> Read for BoundedReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.exceeded {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                DecompressionLimitError { limit: self.limit },
            ));
        }

        // Read up to (limit + 1) total bytes so overflow is detected rather than truncated.
        let max_total = self.limit.saturating_add(1);
        let remaining_with_probe = max_total.saturating_sub(self.bytes_read).max(1);
        let to_read = (buf.len() as u64).min(remaining_with_probe) as usize;
        let n = self.inner.read(&mut buf[..to_read])?;
        if n == 0 {
            return Ok(0);
        }

        let next_total = self.bytes_read.saturating_add(n as u64);
        if next_total > self.limit {
            self.bytes_read = next_total;
            self.exceeded = true;
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                DecompressionLimitError { limit: self.limit },
            ));
        }

        self.bytes_read = next_total;
        Ok(n)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum XmltvCompression {
    #[default]
    Auto,
    None,
    Gzip,
    Xz,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmltvParseOptions {
    pub source_url: Option<String>,
    pub content_type: Option<String>,
    pub compression: XmltvCompression,
    pub channel_batch_size: usize,
    pub program_batch_size: usize,
    pub max_decompressed_bytes: Option<u64>,
}

impl Default for XmltvParseOptions {
    fn default() -> Self {
        Self {
            source_url: None,
            content_type: None,
            compression: XmltvCompression::Auto,
            channel_batch_size: DEFAULT_XMLTV_CHANNEL_BATCH_SIZE,
            program_batch_size: DEFAULT_XMLTV_PROGRAM_BATCH_SIZE,
            max_decompressed_bytes: Some(DEFAULT_XMLTV_MAX_DECOMPRESSED_BYTES),
        }
    }
}

pub(crate) fn open_xmltv_decoder<'a, R: BufRead + 'a>(
    mut reader: R,
    options: &XmltvParseOptions,
) -> Result<Box<dyn BufRead + 'a>, ParserError> {
    let mut prefix = [0u8; 6];
    let mut prefix_len = 0usize;
    while prefix_len < prefix.len() {
        let n = reader.read(&mut prefix[prefix_len..])?;
        if n == 0 {
            break;
        }
        prefix_len += n;
    }

    let head = &prefix[..prefix_len];
    let replay = BufReader::new(Cursor::new(head.to_vec()).chain(reader));
    let detected = detect_compression(head, options);

    Ok(match detected {
        XmltvCompression::Gzip => {
            wrap_bounded(MultiGzDecoder::new(replay), options.max_decompressed_bytes)
        }
        XmltvCompression::Xz => {
            wrap_bounded(XzDecoder::new(replay), options.max_decompressed_bytes)
        }
        XmltvCompression::None | XmltvCompression::Auto => match options.max_decompressed_bytes {
            Some(limit) => Box::new(BufReader::new(BoundedReader::new(replay, limit))),
            None => Box::new(replay),
        },
    })
}

fn wrap_bounded<'a, R: Read + 'a>(
    inner: R,
    max_decompressed_bytes: Option<u64>,
) -> Box<dyn BufRead + 'a> {
    match max_decompressed_bytes {
        Some(limit) => Box::new(BufReader::new(BoundedReader::new(inner, limit))),
        None => Box::new(BufReader::new(inner)),
    }
}

fn detect_compression(prefix: &[u8], options: &XmltvParseOptions) -> XmltvCompression {
    if prefix.len() >= GZIP_MAGIC.len() && prefix[..GZIP_MAGIC.len()] == GZIP_MAGIC {
        return XmltvCompression::Gzip;
    }
    if prefix.len() >= XZ_MAGIC.len() && prefix[..XZ_MAGIC.len()] == XZ_MAGIC {
        return XmltvCompression::Xz;
    }
    match options.compression {
        XmltvCompression::Auto => {
            if looks_like_xml(prefix) {
                XmltvCompression::None
            } else {
                hint_from_metadata(options).unwrap_or(XmltvCompression::None)
            }
        }
        other => other,
    }
}

fn looks_like_xml(prefix: &[u8]) -> bool {
    let without_bom = prefix.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(prefix);
    let trimmed = without_bom
        .iter()
        .copied()
        .find(|b| !b.is_ascii_whitespace());
    trimmed == Some(b'<')
}

fn hint_from_metadata(options: &XmltvParseOptions) -> Option<XmltvCompression> {
    if let Some(ct) = options.content_type.as_deref() {
        let lower = ct.to_ascii_lowercase();
        if lower.contains("gzip") || lower.contains("x-gzip") {
            return Some(XmltvCompression::Gzip);
        }
        if lower.contains("x-xz") || lower.contains("xz") {
            return Some(XmltvCompression::Xz);
        }
    }
    if let Some(url) = options.source_url.as_deref() {
        let path = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase();
        if path.ends_with(".gz") || path.ends_with(".gzip") {
            return Some(XmltvCompression::Gzip);
        }
        if path.ends_with(".xz") {
            return Some(XmltvCompression::Xz);
        }
    }
    None
}
