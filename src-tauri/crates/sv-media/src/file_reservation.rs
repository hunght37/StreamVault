use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use chrono::Utc;
use sv_core::AppError;

const MAX_STEM_LEN: usize = 120;
const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReservedDownloadPaths {
    pub file_name: String,
    pub file_path: PathBuf,
    pub part_path: PathBuf,
}

pub fn partial_download_path(final_path: &Path) -> PathBuf {
    let mut os = final_path.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}

pub fn sanitize_filename_stem(raw: &str) -> String {
    let mut cleaned: String = raw
        .chars()
        .map(|ch| {
            if ch.is_control() || "<>:\"/\\|?*".contains(ch) {
                '_'
            } else {
                ch
            }
        })
        .collect();
    cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = cleaned.trim_matches(|c| c == '.' || c == ' ' || c == '_');
    let mut stem = if trimmed.is_empty() {
        "download".to_string()
    } else {
        trimmed.chars().take(MAX_STEM_LEN).collect()
    };
    let upper = stem.to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&upper.as_str()) {
        stem.push('_');
    }
    stem
}

pub fn sanitize_filename(raw: &str, fallback_ext: &str) -> String {
    let p = Path::new(raw.trim());
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>())
        .filter(|e| !e.is_empty() && e.len() <= 10)
        .unwrap_or_else(|| fallback_ext.trim_start_matches('.').to_string());
    let raw_stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(raw);
    let stem = sanitize_filename_stem(raw_stem);
    if ext.is_empty() {
        stem
    } else {
        format!("{stem}.{ext}")
    }
}

pub fn reserve_download_part(
    directory: &Path,
    requested_filename: &str,
) -> Result<ReservedDownloadPaths, AppError> {
    fs::create_dir_all(directory)?;
    let sanitized = sanitize_filename(requested_filename, "mp4");
    let path = Path::new(&sanitized);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");

    for suffix in 0usize.. {
        let candidate_name = if suffix == 0 {
            sanitized.clone()
        } else if ext.is_empty() {
            format!("{stem} ({suffix})")
        } else {
            format!("{stem} ({suffix}).{ext}")
        };
        let final_path = directory.join(&candidate_name);
        let part_path = partial_download_path(&final_path);
        if final_path.exists() || part_path.exists() {
            continue;
        }
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part_path)
        {
            Ok(_file) => {
                return Ok(ReservedDownloadPaths {
                    file_name: candidate_name,
                    file_path: final_path,
                    part_path,
                });
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(AppError::from(err)),
        }
    }
    Err(AppError::io("Unable to reserve unique download filename"))
}

pub fn find_available_final_path(target_path: &Path) -> PathBuf {
    if !target_path.exists() && !partial_download_path(target_path).exists() {
        return target_path.to_path_buf();
    }
    let dir = target_path.parent().unwrap_or_else(|| Path::new("."));
    let ext = target_path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let stem = target_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    for suffix in 1usize.. {
        let candidate_name = if ext.is_empty() {
            format!("{stem} ({suffix})")
        } else {
            format!("{stem} ({suffix}).{ext}")
        };
        let candidate = dir.join(candidate_name);
        if !candidate.exists() && !partial_download_path(&candidate).exists() {
            return candidate;
        }
    }
    target_path.to_path_buf()
}

pub fn reserve_recording_path(
    directory: &Path,
    channel_name: &str,
    program_title: Option<&str>,
    ext: &str,
) -> Result<PathBuf, AppError> {
    fs::create_dir_all(directory)?;
    let ch_stem = sanitize_filename_stem(channel_name);
    let ts = Utc::now().format("%Y%m%d-%H%M%S");
    let base_stem = match program_title.map(str::trim).filter(|s| !s.is_empty()) {
        Some(title) => format!("{ch_stem} - {} - {ts}", sanitize_filename_stem(title)),
        None => format!("{ch_stem} - {ts}"),
    };
    let clean_ext = ext.trim_start_matches('.');
    for suffix in 0usize.. {
        let file_name = if suffix == 0 {
            format!("{base_stem}.{clean_ext}")
        } else {
            format!("{base_stem} ({suffix}).{clean_ext}")
        };
        let candidate = directory.join(file_name);
        if candidate.exists() {
            continue;
        }
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(_) => return Ok(candidate),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(AppError::from(err)),
        }
    }
    Err(AppError::io("Unable to reserve unique recording filename"))
}

pub fn partial_file_size(part_path: &Path) -> Result<u64, AppError> {
    match fs::symlink_metadata(part_path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(AppError::validation(
                    "Partial download target is not a regular file",
                ));
            }
            Ok(meta.len())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(err) => Err(AppError::from(err)),
    }
}

pub fn available_disk_bytes(directory: &Path) -> Result<u64, AppError> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "kernel32")]
        extern "system" {
            fn GetDiskFreeSpaceExW(
                lp_directory_name: *const u16,
                lp_free_bytes_available_to_caller: *mut u64,
                lp_total_number_of_bytes: *mut u64,
                lp_total_number_of_free_bytes: *mut u64,
            ) -> i32;
        }

        let wide: Vec<u16> = directory
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut free_available: u64 = 0;
        let mut total_bytes: u64 = 0;
        let mut total_free: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &raw mut free_available,
                &raw mut total_bytes,
                &raw mut total_free,
            )
        };
        if ok == 0 {
            return Err(AppError::from(std::io::Error::last_os_error()));
        }
        Ok(free_available)
    }
    #[cfg(not(windows))]
    {
        let _ = directory;
        Ok(64 * 1024 * 1024 * 1024)
    }
}
