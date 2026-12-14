use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, CONTENT_TYPE};
use reqwest::Method;
use sv_core::{redact_error, AppError, UrlSafetyPolicy};

pub use crate::artwork_format::{
    artwork_key, artwork_local_url, is_valid_artwork_key, sniff_artwork_extension,
    validate_artwork_url, ArtworkExt, ARTWORK_DIRECTORY, ARTWORK_HOST, ARTWORK_MAX_CACHE_BYTES,
    ARTWORK_MAX_IMAGE_BYTES, ARTWORK_SCHEME,
};
use crate::http_client::{build_media_http_client, send_with_validated_redirects};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtworkEntry {
    pub ext: ArtworkExt,
    pub size: u64,
}

pub struct ArtworkCache {
    directory: PathBuf,
    max_cache_bytes: u64,
    entries: RwLock<HashMap<String, ArtworkEntry>>,
}

impl ArtworkCache {
    pub fn new(directory: PathBuf) -> Self {
        Self::with_max_cache_bytes(directory, ARTWORK_MAX_CACHE_BYTES)
    }

    pub fn with_max_cache_bytes(directory: PathBuf, max_cache_bytes: u64) -> Self {
        Self {
            directory,
            max_cache_bytes,
            entries: RwLock::new(HashMap::new()),
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn total_bytes(&self) -> u64 {
        self.entries
            .read()
            .map(|g| g.values().map(|e| e.size).sum())
            .unwrap_or(0)
    }

    pub fn load_index(&self) -> Result<(), AppError> {
        let mut map = HashMap::new();
        let read_dir = match fs::read_dir(&self.directory) {
            Ok(rd) => rd,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                if let Ok(mut guard) = self.entries.write() {
                    *guard = map;
                }
                return Ok(());
            }
            Err(err) => return Err(AppError::from(err)),
        };

        for entry in read_dir.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.ends_with(".tmp") {
                let _ = fs::remove_file(&path);
                continue;
            }
            let Some((stem, ext_str)) = name.split_once('.') else {
                continue;
            };
            if !is_valid_artwork_key(stem) {
                continue;
            }
            let Some(ext) = ArtworkExt::from_str(ext_str) else {
                continue;
            };
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_file() {
                continue;
            }
            if map.contains_key(stem) {
                let _ = fs::remove_file(&path);
                continue;
            }
            map.insert(
                stem.to_string(),
                ArtworkEntry {
                    ext,
                    size: meta.len(),
                },
            );
        }

        if let Ok(mut guard) = self.entries.write() {
            *guard = map;
        }
        Ok(())
    }

    pub fn lookup_by_key(&self, key: &str) -> Option<(PathBuf, &'static str)> {
        if !is_valid_artwork_key(key) {
            return None;
        }
        let entry = self.entries.read().ok()?.get(key).copied()?;
        let path = self.directory.join(format!("{key}.{}", entry.ext.as_str()));
        let meta = fs::symlink_metadata(&path).ok()?;
        if meta.file_type().is_symlink()
            || !meta.is_file()
            || meta.len() > ARTWORK_MAX_IMAGE_BYTES as u64
        {
            return None;
        }
        Some((path, entry.ext.content_type()))
    }

    pub fn store_validated_bytes(
        &self,
        url: &str,
        bytes: &[u8],
    ) -> Result<(String, PathBuf), AppError> {
        if bytes.is_empty() || bytes.len() > ARTWORK_MAX_IMAGE_BYTES {
            return Err(AppError::validation(
                "Artwork payload exceeds 5 MiB limit or is empty",
            ));
        }
        let ext = sniff_artwork_extension(bytes)
            .ok_or_else(|| AppError::validation("Artwork is not a supported raster image"))?;
        let key = artwork_key(url);
        let new_size = bytes.len() as u64;

        let current_used = self.total_bytes();
        let existing_size = self
            .entries
            .read()
            .ok()
            .and_then(|g| g.get(&key).map(|e| e.size))
            .unwrap_or(0);
        if current_used.saturating_sub(existing_size).saturating_add(new_size)
            > self.max_cache_bytes
        {
            return Err(AppError::validation(
                "Artwork cache reached 512 MiB capacity limit",
            ));
        }

        fs::create_dir_all(&self.directory)?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp_path = self
            .directory
            .join(format!("{key}.{}.{nonce}.tmp", std::process::id()));
        let final_path = self.directory.join(format!("{key}.{}", ext.as_str()));

        {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)?;
            file.write_all(bytes)?;
            file.flush()?;
        }
        if let Err(err) = fs::rename(&tmp_path, &final_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(AppError::from(err));
        }

        let prev = self
            .entries
            .write()
            .ok()
            .and_then(|mut g| g.insert(key.clone(), ArtworkEntry { ext, size: new_size }));
        if let Some(prev_entry) = prev {
            if prev_entry.ext != ext {
                let _ = fs::remove_file(
                    self.directory
                        .join(format!("{key}.{}", prev_entry.ext.as_str())),
                );
            }
        }
        Ok((key, final_path))
    }

    pub async fn fetch_and_cache(
        &self,
        url: &str,
        policy: UrlSafetyPolicy,
    ) -> Result<(String, PathBuf), AppError> {
        let parsed = validate_artwork_url(url, &policy)?;
        if self.total_bytes() >= self.max_cache_bytes {
            return Err(AppError::validation(
                "Artwork cache reached 512 MiB capacity limit",
            ));
        }

        let client = build_media_http_client(Duration::from_secs(15))?;
        let mut extra = HeaderMap::new();
        extra.insert(ACCEPT, HeaderValue::from_static("image/*"));

        let mut resp = send_with_validated_redirects(
            &client,
            Method::GET,
            parsed.as_str(),
            None,
            extra,
            policy,
        )
        .await?;

        if !resp.status().is_success() {
            return Err(AppError::network(format!(
                "Artwork fetch failed with HTTP {}",
                resp.status().as_u16()
            )));
        }

        if let Some(ct) = resp.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()) {
            let lower = ct.trim().to_ascii_lowercase();
            if !lower.starts_with("image/") || lower.contains("svg") {
                return Err(AppError::validation(
                    "Artwork response is not a supported raster image",
                ));
            }
        }

        if let Some(len) = resp.content_length() {
            if len == 0 || len > ARTWORK_MAX_IMAGE_BYTES as u64 {
                return Err(AppError::validation(
                    "Artwork response exceeds 5 MiB size limit",
                ));
            }
        }

        let mut buf = Vec::new();
        while let Some(chunk) = tokio::time::timeout(Duration::from_secs(15), resp.chunk())
            .await
            .map_err(|_| AppError::network("Artwork fetch timed out"))?
            .map_err(|e| AppError::network(redact_error(&e.to_string())))?
        {
            if buf.len().saturating_add(chunk.len()) > ARTWORK_MAX_IMAGE_BYTES {
                return Err(AppError::validation(
                    "Artwork response exceeds 5 MiB size limit",
                ));
            }
            buf.extend_from_slice(&chunk);
        }

        self.store_validated_bytes(url, &buf)
    }

    pub fn cleanup_orphans(&self, referenced_urls: &[String]) -> Result<usize, AppError> {
        self.load_index()?;
        let keep: HashSet<String> = referenced_urls.iter().map(|u| artwork_key(u)).collect();
        let keys: Vec<(String, ArtworkExt)> = self
            .entries
            .read()
            .map(|g| g.iter().map(|(k, v)| (k.clone(), v.ext)).collect())
            .unwrap_or_default();

        let mut removed = 0usize;
        for (key, ext) in keys {
            if keep.contains(&key) {
                continue;
            }
            let path = self.directory.join(format!("{key}.{}", ext.as_str()));
            if fs::remove_file(&path).is_ok() || !path.exists() {
                if let Ok(mut guard) = self.entries.write() {
                    guard.remove(&key);
                }
                removed += 1;
            }
        }
        Ok(removed)
    }
}
