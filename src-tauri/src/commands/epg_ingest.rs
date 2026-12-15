use std::io::{BufRead, BufReader, Cursor, Read};
use std::path::PathBuf;

use sv_core::AppError;
use sv_db::DbHandle;
use sv_parsers::{parse_xmltv_stream_with_options, XmltvBatch, XmltvParseOptions, XmltvParseStats};
use sv_portals::PortalCancelToken;

use crate::commands::portals::XmltvImportResult;
use crate::state::AppState;

pub(crate) const MAX_XMLTV_TEXT_BYTES: usize = 64 * 1024 * 1024;
const XMLTV_BATCH_WRITE_QUEUE: usize = 4;

pub(crate) struct PortalCancelGuard<'a> {
    pub state: &'a AppState,
    pub op_id: String,
}

impl Drop for PortalCancelGuard<'_> {
    fn drop(&mut self) {
        self.state.remove_portal_cancel(&self.op_id);
    }
}

pub(crate) struct ChannelReader {
    rx: tokio::sync::mpsc::Receiver<Result<Vec<u8>, AppError>>,
    current: Cursor<Vec<u8>>,
    eof: bool,
}

impl ChannelReader {
    pub(crate) fn new(rx: tokio::sync::mpsc::Receiver<Result<Vec<u8>, AppError>>) -> Self {
        Self { rx, current: Cursor::new(Vec::new()), eof: false }
    }
}

impl Read for ChannelReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let n = self.current.read(buf)?;
            if n > 0 {
                return Ok(n);
            }
            if self.eof {
                return Ok(0);
            }
            match self.rx.blocking_recv() {
                Some(Ok(chunk)) => self.current = Cursor::new(chunk),
                Some(Err(err)) => {
                    self.eof = true;
                    return Err(std::io::Error::other(err.to_string()));
                }
                None => {
                    self.eof = true;
                    return Ok(0);
                }
            }
        }
    }
}

pub(crate) async fn ingest_xmltv_from_stream_reader<R, F>(
    state: &AppState,
    op_id: String,
    source_key: String,
    content_type: Option<String>,
    cancel: PortalCancelToken,
    make_reader: F,
) -> Result<XmltvImportResult, AppError>
where
    R: BufRead + 'static,
    F: FnOnce() -> Result<R, AppError> + Send + 'static,
{
    let _guard = PortalCancelGuard { state, op_id: op_id.clone() };
    let (stats, still_unflushed) = ingest_xmltv_stream_with_db(
        &state.db,
        op_id.clone(),
        source_key.clone(),
        content_type,
        cancel,
        make_reader,
    )
    .await?;
    finalize_xmltv_import(&state.db, op_id, source_key, stats, still_unflushed).await
}

pub(crate) async fn ingest_xmltv_stream_with_db<R, F>(
    db: &DbHandle,
    op_id: String,
    source_key: String,
    content_type: Option<String>,
    cancel: PortalCancelToken,
    make_reader: F,
) -> Result<(XmltvParseStats, bool), AppError>
where
    R: BufRead + 'static,
    F: FnOnce() -> Result<R, AppError> + Send + 'static,
{
    let (batch_tx, mut batch_rx) = tokio::sync::mpsc::channel::<XmltvBatch>(XMLTV_BATCH_WRITE_QUEUE);
    let cancel_parse = cancel.clone();
    let op_id_parse = op_id.clone();
    let source_parse = source_key.clone();
    let parse_handle = tokio::task::spawn_blocking(move || {
        let reader = make_reader()?;
        parse_xmltv_stream_with_options(
            reader,
            XmltvParseOptions { source_url: Some(source_parse), content_type, ..Default::default() },
            |batch| {
                if cancel_parse.is_cancelled() {
                    return Err(AppError::Cancelled { operation_id: Some(op_id_parse.clone()) });
                }
                batch_tx
                    .blocking_send(batch)
                    .map_err(|_| AppError::internal("XMLTV DB batch writer stopped"))
            },
        )
        .map_err(|e| AppError::portal(format!("Failed to parse XMLTV: {e}")))
    });

    let parse_fut = async move {
        parse_handle
            .await
            .map_err(|e| AppError::internal(format!("XMLTV parser task failed: {e}")))?
    };

    let db_writer = db.clone();
    let write_fut = async move {
        let mut first_write = true;
        while let Some(batch) = batch_rx.recv().await {
            let refresh = first_write;
            first_write = false;
            let (channels, programs) = match batch {
                XmltvBatch::Channels(ch) => (ch, Vec::new()),
                XmltvBatch::Programs(pr) => (Vec::new(), pr),
            };
            db_writer
                .upsert_epg_batch(op_id.clone(), source_key.clone(), channels, programs, refresh)
                .await?;
        }
        Ok::<bool, AppError>(first_write)
    };

    tokio::try_join!(parse_fut, write_fut)
}

async fn finalize_xmltv_import(
    db: &DbHandle,
    op_id: String,
    source_key: String,
    stats: XmltvParseStats,
    still_unflushed: bool,
) -> Result<XmltvImportResult, AppError> {
    if still_unflushed {
        db.upsert_epg_batch(op_id, source_key, Vec::new(), Vec::new(), true).await?;
    }
    Ok(XmltvImportResult {
        total_channels: stats.total_channels,
        total_programs: stats.total_programs,
    })
}

pub(crate) async fn import_xmltv_text_with_db(
    db: &DbHandle,
    op_id: String,
    text: String,
    source_label: Option<String>,
    cancel: PortalCancelToken,
) -> Result<XmltvImportResult, AppError> {
    if text.len() > MAX_XMLTV_TEXT_BYTES {
        return Err(AppError::validation("XMLTV text exceeds maximum size of 64 MiB"));
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("XMLTV content cannot be empty"));
    }
    let has_tv_tag = contains_tv_tag(trimmed);
    let source_key = normalize_pasted_xmltv_source_key(source_label.as_deref());
    let payload = trimmed.as_bytes().to_vec();

    let (stats, still_unflushed) = ingest_xmltv_stream_with_db(
        db,
        op_id.clone(),
        source_key.clone(),
        None,
        cancel,
        move || Ok(BufReader::new(Cursor::new(payload))),
    )
    .await?;

    if stats.total_channels == 0 && stats.total_programs == 0 && !has_tv_tag {
        return Err(AppError::validation(
            "XMLTV content does not contain any <tv> channels or programmes",
        ));
    }

    finalize_xmltv_import(db, op_id, source_key, stats, still_unflushed).await
}

pub(crate) async fn import_xmltv_file_with_db(
    db: &DbHandle,
    op_id: String,
    file_path: String,
    cancel: PortalCancelToken,
) -> Result<XmltvImportResult, AppError> {
    let trimmed = file_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err(AppError::validation("XMLTV file path is invalid"));
    }
    let path = PathBuf::from(trimmed);
    let source_key = normalize_file_xmltv_source_key(trimmed);

    let (stats, still_unflushed) = ingest_xmltv_stream_with_db(
        db,
        op_id.clone(),
        source_key.clone(),
        None,
        cancel,
        move || {
            let file = std::fs::File::open(&path)
                .map_err(|e| AppError::io(format!("Failed to open XMLTV file: {e}")))?;
            let meta = file
                .metadata()
                .map_err(|e| AppError::io(format!("Failed to inspect XMLTV file: {e}")))?;
            if !meta.is_file() {
                return Err(AppError::validation("XMLTV path is not a regular file"));
            }
            if meta.len() == 0 {
                return Err(AppError::validation("XMLTV file is empty"));
            }
            Ok(BufReader::new(file))
        },
    )
    .await?;

    finalize_xmltv_import(db, op_id, source_key, stats, still_unflushed).await
}

fn contains_tv_tag(raw: &str) -> bool {
    raw.as_bytes().windows(3).any(|w| w.eq_ignore_ascii_case(b"<tv"))
}

pub(crate) fn normalize_pasted_xmltv_source_key(source_label: Option<&str>) -> String {
    let raw = source_label.unwrap_or("").trim();
    let mut sanitized = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.') {
            sanitized.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !sanitized.is_empty() {
            sanitized.push('-');
            prev_dash = true;
        }
    }
    while sanitized.ends_with('-') {
        sanitized.pop();
    }
    if sanitized.is_empty() {
        "pasted-xml://manual".to_string()
    } else {
        format!("pasted-xml://{sanitized}")
    }
}

pub(crate) fn normalize_file_xmltv_source_key(file_path: &str) -> String {
    let normalized = file_path.trim().replace('\\', "/");
    let trimmed = normalized.trim_start_matches('/');
    if trimmed.is_empty() {
        "local-file://unknown.xml".to_string()
    } else {
        format!("local-file://{trimmed}")
    }
}
