use sv_core::redact_error;
use sv_core::AppError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RemoteError {
    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("Unsafe URL blocked: {0}")]
    UnsafeUrl(String),

    #[error("HTTP bind/server error: {0}")]
    Server(String),

    #[error("Upstream request failed: {0}")]
    Upstream(String),
}

impl From<RemoteError> for AppError {
    fn from(err: RemoteError) -> Self {
        match err {
            RemoteError::InvalidUrl(msg) => AppError::validation(redact_error(&msg)),
            RemoteError::UnsafeUrl(msg) => AppError::unsafe_url(redact_error(&msg)),
            RemoteError::Server(msg) => AppError::io(redact_error(&msg)),
            RemoteError::Upstream(msg) => AppError::network(redact_error(&msg)),
        }
    }
}
