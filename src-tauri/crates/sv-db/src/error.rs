use sv_core::AppError;

pub type DbResult<T> = Result<T, AppError>;

pub(crate) fn map_sqlite_err(err: rusqlite::Error) -> AppError {
    AppError::database(err.to_string())
}

pub(crate) fn is_duplicate_column_error(err: &rusqlite::Error) -> bool {
    err.to_string()
        .to_ascii_lowercase()
        .contains("duplicate column name")
}

pub(crate) fn is_busy_or_locked_error(err: &rusqlite::Error) -> bool {
    matches!(
        err,
        rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error {
                code: rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked,
                ..
            },
            _
        )
    )
}
