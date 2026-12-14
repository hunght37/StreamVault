use std::io::{BufRead, BufReader, Cursor, Read};

use flate2::bufread::MultiGzDecoder;
use xz2::bufread::XzDecoder;

use crate::error::ParserError;

pub const DEFAULT_XMLTV_CHANNEL_BATCH_SIZE: usize = 100;
pub const DEFAULT_XMLTV_PROGRAM_BATCH_SIZE: usize = 1000;

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];
const XZ_MAGIC: [u8; 6] = [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00];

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
}

impl Default for XmltvParseOptions {
    fn default() -> Self {
        Self {
            source_url: None,
            content_type: None,
            compression: XmltvCompression::Auto,
            channel_batch_size: DEFAULT_XMLTV_CHANNEL_BATCH_SIZE,
            program_batch_size: DEFAULT_XMLTV_PROGRAM_BATCH_SIZE,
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
        XmltvCompression::Gzip => Box::new(BufReader::new(MultiGzDecoder::new(replay))),
        XmltvCompression::Xz => Box::new(BufReader::new(XzDecoder::new(replay))),
        XmltvCompression::None | XmltvCompression::Auto => Box::new(replay),
    })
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
