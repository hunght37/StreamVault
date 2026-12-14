use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sv_core::{MediaToolError, MediaToolKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolSource {
    Settings,
    Sidecar,
    Path,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedMediaTool {
    pub kind: MediaToolKind,
    pub path: PathBuf,
    pub source: ToolSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaToolReport {
    pub kind: MediaToolKind,
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ToolSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guidance: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaToolsStatus {
    pub n_m3u8dl_re: MediaToolReport,
    pub ffmpeg: MediaToolReport,
}

fn binary_names(kind: MediaToolKind) -> (&'static str, &'static str) {
    match kind {
        MediaToolKind::NM3u8dlRe => (
            "N_m3u8DL-RE.exe",
            "N_m3u8DL-RE-x86_64-pc-windows-msvc.exe",
        ),
        MediaToolKind::Ffmpeg => ("ffmpeg.exe", "ffmpeg-x86_64-pc-windows-msvc.exe"),
    }
}

fn missing_guidance(kind: MediaToolKind, configured_override: Option<&str>) -> String {
    let label = kind.to_string();
    match configured_override {
        Some(path) if !path.trim().is_empty() => format!(
            "Configured {label} path was not found. Update the path in Settings -> Playback/Downloads or clear it to auto-detect from sidecar/PATH."
        ),
        _ => match kind {
            MediaToolKind::NM3u8dlRe => format!(
                "{label} is not installed. Configure its path in Settings -> Playback/Downloads, stage it in the StreamVault binaries folder, or add it to Windows PATH."
            ),
            MediaToolKind::Ffmpeg => format!(
                "{label} is not installed. Configure its path in Settings -> Playback/Downloads, stage it in the StreamVault binaries folder, or add it to Windows PATH."
            ),
        },
    }
}

fn is_valid_executable_file(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file())
        .unwrap_or(false)
}

fn probe_directory(dir: &Path, kind: MediaToolKind) -> Option<PathBuf> {
    let (primary, sidecar) = binary_names(kind);
    let candidates = [
        dir.join(primary),
        dir.join(sidecar),
        dir.join("binaries").join(primary),
        dir.join("binaries").join(sidecar),
    ];
    candidates.into_iter().find(|p| is_valid_executable_file(p))
}

fn resolve_explicit_override(
    kind: MediaToolKind,
    raw: &str,
    path_env: Option<&OsStr>,
) -> Result<PathBuf, MediaToolError> {
    if raw.contains('\0') {
        return Err(MediaToolError::InvalidConfig {
            message: format!("Configured {kind} path contains invalid null character"),
        });
    }
    let trimmed = raw.trim();
    let candidate = Path::new(trimmed);
    let has_separator = trimmed.contains('\\') || trimmed.contains('/');

    if candidate.is_absolute() || has_separator {
        if is_valid_executable_file(candidate) {
            return Ok(candidate.to_path_buf());
        }
        if candidate.is_dir() {
            if let Some(found) = probe_directory(candidate, kind) {
                return Ok(found);
            }
        }
        if !trimmed.to_ascii_lowercase().ends_with(".exe") {
            let with_exe = PathBuf::from(format!("{trimmed}.exe"));
            if is_valid_executable_file(&with_exe) {
                return Ok(with_exe);
            }
        }
        return Err(MediaToolError::Missing {
            tool: kind,
            guidance: missing_guidance(kind, Some(trimmed)),
        });
    }

    if let Some(paths) = path_env {
        for dir in std::env::split_paths(paths) {
            let direct = dir.join(trimmed);
            if is_valid_executable_file(&direct) {
                return Ok(direct);
            }
            if !trimmed.to_ascii_lowercase().ends_with(".exe") {
                let with_exe = dir.join(format!("{trimmed}.exe"));
                if is_valid_executable_file(&with_exe) {
                    return Ok(with_exe);
                }
            }
        }
    }

    Err(MediaToolError::Missing {
        tool: kind,
        guidance: missing_guidance(kind, Some(trimmed)),
    })
}

/// Resolves a media tool binary (`N_m3u8DL-RE.exe` or `ffmpeg.exe`) following strict precedence:
/// 1. Settings override path
/// 2. Sidecar / executable directory (`exe_dir`) or `resource_dir`
/// 3. Windows `PATH`
pub fn resolve_media_tool(
    kind: MediaToolKind,
    settings_override: Option<&str>,
    resource_dir: Option<&Path>,
) -> Result<PathBuf, MediaToolError> {
    resolve_media_tool_detailed(kind, settings_override, resource_dir).map(|r| r.path)
}

pub fn resolve_media_tool_detailed(
    kind: MediaToolKind,
    settings_override: Option<&str>,
    resource_dir: Option<&Path>,
) -> Result<ResolvedMediaTool, MediaToolError> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let path_env = std::env::var_os("PATH");
    resolve_media_tool_with_env(
        kind,
        settings_override,
        resource_dir,
        exe_dir.as_deref(),
        path_env.as_deref(),
    )
}

pub fn resolve_media_tool_with_env(
    kind: MediaToolKind,
    settings_override: Option<&str>,
    resource_dir: Option<&Path>,
    exe_dir: Option<&Path>,
    path_env: Option<&OsStr>,
) -> Result<ResolvedMediaTool, MediaToolError> {
    if let Some(override_str) = settings_override.map(str::trim).filter(|s| !s.is_empty()) {
        let path = resolve_explicit_override(kind, override_str, path_env)?;
        return Ok(ResolvedMediaTool {
            kind,
            path,
            source: ToolSource::Settings,
        });
    }

    if let Some(dir) = exe_dir {
        if let Some(path) = probe_directory(dir, kind) {
            return Ok(ResolvedMediaTool {
                kind,
                path,
                source: ToolSource::Sidecar,
            });
        }
    }

    if let Some(dir) = resource_dir {
        if let Some(path) = probe_directory(dir, kind) {
            return Ok(ResolvedMediaTool {
                kind,
                path,
                source: ToolSource::Sidecar,
            });
        }
    }

    if let Some(paths) = path_env {
        let (primary, _) = binary_names(kind);
        for dir in std::env::split_paths(paths) {
            let candidate = dir.join(primary);
            if is_valid_executable_file(&candidate) {
                return Ok(ResolvedMediaTool {
                    kind,
                    path: candidate,
                    source: ToolSource::Path,
                });
            }
        }
    }

    Err(MediaToolError::Missing {
        tool: kind,
        guidance: missing_guidance(kind, None),
    })
}

pub fn resolve_media_tools_status(
    n_m3u8dl_override: Option<&str>,
    ffmpeg_override: Option<&str>,
    resource_dir: Option<&Path>,
) -> MediaToolsStatus {
    MediaToolsStatus {
        n_m3u8dl_re: report_for(MediaToolKind::NM3u8dlRe, n_m3u8dl_override, resource_dir),
        ffmpeg: report_for(MediaToolKind::Ffmpeg, ffmpeg_override, resource_dir),
    }
}

fn report_for(
    kind: MediaToolKind,
    override_path: Option<&str>,
    resource_dir: Option<&Path>,
) -> MediaToolReport {
    match resolve_media_tool_detailed(kind, override_path, resource_dir) {
        Ok(found) => MediaToolReport {
            kind,
            available: true,
            path: Some(found.path.to_string_lossy().into_owned()),
            source: Some(found.source),
            guidance: None,
        },
        Err(err) => MediaToolReport {
            kind,
            available: false,
            path: None,
            source: None,
            guidance: Some(err.to_string()),
        },
    }
}
