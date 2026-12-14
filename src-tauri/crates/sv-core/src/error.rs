use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::redact::redact_error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaToolKind {
    #[serde(rename = "n-m3u8dl-re", alias = "N_m3u8DL-RE", alias = "n_m3u8dl_re")]
    NM3u8dlRe,
    #[serde(rename = "ffmpeg")]
    Ffmpeg,
}

impl std::fmt::Display for MediaToolKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NM3u8dlRe => f.write_str("N_m3u8DL-RE.exe"),
            Self::Ffmpeg => f.write_str("ffmpeg.exe"),
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "details", rename_all = "camelCase")]
pub enum MediaToolError {
    #[error("Required media tool {tool} is missing: {guidance}")]
    Missing {
        tool: MediaToolKind,
        guidance: String,
    },
    #[error("Media tool {tool} failed: {message}")]
    ExecutionFailed {
        tool: MediaToolKind,
        message: String,
    },
    #[error("Invalid media tool configuration: {message}")]
    InvalidConfig { message: String },
}

#[derive(Debug, Error, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", content = "details", rename_all = "camelCase")]
pub enum AppError {
    #[error("{message}")]
    Validation { message: String },

    #[error("{message}")]
    NotFound { message: String },

    #[error("{message}")]
    UnsafeUrl { message: String },

    #[error("{message}")]
    #[serde(rename_all = "camelCase")]
    HostUnavailable {
        endpoint: String,
        retry_after_ms: u64,
        message: String,
    },

    #[error("{0}")]
    MediaTool(#[from] MediaToolError),

    #[error("{message}")]
    Database { message: String },

    #[error("{message}")]
    Network { message: String },

    #[error("{message}")]
    Portal { message: String },

    #[error("{message}")]
    Auth { message: String },

    #[error("{message}")]
    Io { message: String },

    #[error("Operation cancelled")]
    #[serde(rename_all = "camelCase")]
    Cancelled { operation_id: Option<String> },

    #[error("{message}")]
    Internal { message: String },
}

impl AppError {
    pub fn validation(msg: impl AsRef<str>) -> Self {
        Self::Validation {
            message: redact_error(msg.as_ref()),
        }
    }

    pub fn not_found(msg: impl AsRef<str>) -> Self {
        Self::NotFound {
            message: redact_error(msg.as_ref()),
        }
    }

    pub fn unsafe_url(msg: impl AsRef<str>) -> Self {
        Self::UnsafeUrl {
            message: redact_error(msg.as_ref()),
        }
    }

    pub fn database(msg: impl AsRef<str>) -> Self {
        Self::Database {
            message: redact_error(msg.as_ref()),
        }
    }

    pub fn network(msg: impl AsRef<str>) -> Self {
        Self::Network {
            message: redact_error(msg.as_ref()),
        }
    }

    pub fn portal(msg: impl AsRef<str>) -> Self {
        Self::Portal {
            message: redact_error(msg.as_ref()),
        }
    }

    pub fn auth(msg: impl AsRef<str>) -> Self {
        Self::Auth {
            message: redact_error(msg.as_ref()),
        }
    }

    pub fn io(msg: impl AsRef<str>) -> Self {
        Self::Io {
            message: redact_error(msg.as_ref()),
        }
    }

    pub fn internal(msg: impl AsRef<str>) -> Self {
        Self::Internal {
            message: redact_error(msg.as_ref()),
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        Self::io(err.to_string())
    }
}
