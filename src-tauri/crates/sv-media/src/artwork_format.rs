use sha2::{Digest, Sha256};
use sv_core::{assert_remote_url_allowed, AppError, UrlSafetyPolicy};

pub const ARTWORK_SCHEME: &str = "streamvault-artwork";
pub const ARTWORK_HOST: &str = "image";
pub const ARTWORK_DIRECTORY: &str = "download-artwork";
pub const ARTWORK_MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const ARTWORK_MAX_CACHE_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtworkExt {
    Avif,
    Bmp,
    Gif,
    Jpg,
    Png,
    Webp,
}

impl ArtworkExt {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Avif => "avif",
            Self::Bmp => "bmp",
            Self::Gif => "gif",
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Avif => "image/avif",
            Self::Bmp => "image/bmp",
            Self::Gif => "image/gif",
            Self::Jpg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }

    pub(crate) fn from_str(ext: &str) -> Option<Self> {
        match ext {
            "avif" => Some(Self::Avif),
            "bmp" => Some(Self::Bmp),
            "gif" => Some(Self::Gif),
            "jpg" => Some(Self::Jpg),
            "png" => Some(Self::Png),
            "webp" => Some(Self::Webp),
            _ => None,
        }
    }
}

pub fn artwork_key(url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn is_valid_artwork_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn artwork_local_url(key: &str) -> String {
    format!("{ARTWORK_SCHEME}://{ARTWORK_HOST}/{key}")
}

/// Sniffs supported raster image formats from magic bytes.
/// Explicitly rejects SVG and all markup/scriptable payloads.
pub fn sniff_artwork_extension(bytes: &[u8]) -> Option<ArtworkExt> {
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(ArtworkExt::Jpg);
    }
    if bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some(ArtworkExt::Png);
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some(ArtworkExt::Gif);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(ArtworkExt::Webp);
    }
    if bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && (&bytes[8..12] == b"avif" || &bytes[8..12] == b"avis")
    {
        return Some(ArtworkExt::Avif);
    }
    if bytes.len() > 26 && bytes.starts_with(b"BM") {
        return Some(ArtworkExt::Bmp);
    }
    None
}

pub fn validate_artwork_url(raw_url: &str, policy: &UrlSafetyPolicy) -> Result<url::Url, AppError> {
    let parsed = assert_remote_url_allowed(raw_url, policy)?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::unsafe_url(
            "Artwork URL must not contain embedded credentials",
        ));
    }
    Ok(parsed)
}
