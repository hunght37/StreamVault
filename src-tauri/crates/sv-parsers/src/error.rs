use sv_core::AppError;
use thiserror::Error;

/// Typed errors emitted by `sv-parsers`, convertible into `sv_core::AppError`.
#[derive(Debug, Error)]
pub enum ParserError {
    #[error("I/O error while reading stream: {0}")]
    Io(#[from] std::io::Error),

    #[error("Malformed playlist or XMLTV input: {0}")]
    Malformed(String),

    #[error("Decompression error: {0}")]
    Decompression(String),

    #[error("{0}")]
    Callback(#[from] AppError),
}

impl From<ParserError> for AppError {
    fn from(err: ParserError) -> Self {
        match err {
            ParserError::Io(io_err) => AppError::io(io_err.to_string()),
            ParserError::Malformed(msg) => AppError::validation(msg),
            ParserError::Decompression(msg) => AppError::io(msg),
            ParserError::Callback(app_err) => app_err,
        }
    }
}
