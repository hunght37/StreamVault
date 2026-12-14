use std::io::{BufReader, Cursor, Read};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sv_core::{
    assert_redirect_url_allowed, assert_remote_url_allowed, redact_url, AppError, EpgChannel,
    EpgNowPlayingEntry, EpgProgram, UrlSafetyPolicy,
};
use sv_db::epg::{
    delete_epg_mapping as db_delete_epg_mapping, get_epg_channels as db_get_epg_channels,
    search_epg_channels as db_search_epg_channels,
};
use sv_parsers::{parse_xmltv_stream_with_options, XmltvBatch, XmltvParseOptions};
use sv_portals::PortalCancelToken;
use tauri::State;

use crate::commands::portals::XmltvImportResult;
use crate::state::AppState;

const XMLTV_MAX_REDIRECTS: usize = 5;
const XMLTV_STREAM_CHUNK_QUEUE: usize = 8;
const XMLTV_BATCH_WRITE_QUEUE: usize = 4;

struct PortalCancelGuard<'a> {
    state: &'a AppState,
    op_id: String,
}

impl Drop for PortalCancelGuard<'_> {
    fn drop(&mut self) {
        self.state.remove_portal_cancel(&self.op_id);
    }
}

struct ChannelReader {
    rx: tokio::sync::mpsc::Receiver<Result<Vec<u8>, AppError>>,
    current: Cursor<Vec<u8>>,
    eof: bool,
}

impl ChannelReader {
    fn new(rx: tokio::sync::mpsc::Receiver<Result<Vec<u8>, AppError>>) -> Self {
        Self {
            rx,
            current: Cursor::new(Vec::new()),
            eof: false,
        }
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
                Some(Ok(chunk)) => {
                    self.current = Cursor::new(chunk);
                }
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

#[tauri::command]
pub async fn import_xmltv(
    state: State<'_, AppState>,
    url: String,
    operation_id: Option<String>,
) -> Result<XmltvImportResult, AppError> {
    let trimmed = url.trim().to_string();
    let op_id = operation_id.unwrap_or_else(|| "import-xmltv".to_string());
    let cancel = state.register_portal_cancel(&op_id);
    let _cancel_guard = PortalCancelGuard {
        state: &state,
        op_id: op_id.clone(),
    };
    let policy = state.url_safety_policy_for(&trimmed);

    let (mut resp, content_type) = open_xmltv_response(&trimmed, policy, &cancel).await?;

    let (chunk_tx, chunk_rx) =
        tokio::sync::mpsc::channel::<Result<Vec<u8>, AppError>>(XMLTV_STREAM_CHUNK_QUEUE);
    let (batch_tx, mut batch_rx) = tokio::sync::mpsc::channel::<XmltvBatch>(XMLTV_BATCH_WRITE_QUEUE);

    let cancel_fetch = cancel.clone();
    let fetch_url = trimmed.clone();
    let fetch_fut = async move {
        loop {
            let chunk_res = tokio::select! {
                biased;
                _ = cancel_fetch.cancelled() => {
                    let err = match cancel_fetch.check() {
                        Err(err) => err,
                        Ok(()) => AppError::Cancelled { operation_id: None },
                    };
                    let _ = chunk_tx.send(Err(err.clone())).await;
                    return Err(err);
                }
                res = resp.chunk() => res,
            };
            match chunk_res {
                Ok(Some(bytes)) => {
                    if chunk_tx.send(Ok(bytes.to_vec())).await.is_err() {
                        return Ok(());
                    }
                }
                Ok(None) => return Ok(()),
                Err(e) => {
                    let err = AppError::network(format!(
                        "Failed reading XMLTV body {}: {e}",
                        redact_url(&fetch_url)
                    ));
                    let _ = chunk_tx.send(Err(err.clone())).await;
                    return Err(err);
                }
            }
        }
    };

    let cancel_parse = cancel.clone();
    let op_id_parse = op_id.clone();
    let source_parse = trimmed.clone();
    let parse_handle = tokio::task::spawn_blocking(move || {
        let reader = BufReader::new(ChannelReader::new(chunk_rx));
        parse_xmltv_stream_with_options(
            reader,
            XmltvParseOptions {
                source_url: Some(source_parse),
                content_type,
                ..Default::default()
            },
            |batch| {
                if cancel_parse.is_cancelled() {
                    return Err(AppError::Cancelled {
                        operation_id: Some(op_id_parse.clone()),
                    });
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

    let db = state.db.clone();
    let op_id_db = op_id.clone();
    let source_db = trimmed.clone();
    let write_fut = async move {
        let mut first_write = true;
        while let Some(batch) = batch_rx.recv().await {
            let refresh = first_write;
            first_write = false;
            let (channels, programs) = match batch {
                XmltvBatch::Channels(ch) => (ch, Vec::new()),
                XmltvBatch::Programs(pr) => (Vec::new(), pr),
            };
            db.upsert_epg_batch(
                op_id_db.clone(),
                source_db.clone(),
                channels,
                programs,
                refresh,
            )
            .await?;
        }
        Ok::<bool, AppError>(first_write)
    };

    let ((), stats, still_unflushed) = tokio::try_join!(fetch_fut, parse_fut, write_fut)?;

    if still_unflushed {
        state
            .db
            .upsert_epg_batch(op_id, trimmed, Vec::new(), Vec::new(), true)
            .await?;
    }

    Ok(XmltvImportResult {
        total_channels: stats.total_channels,
        total_programs: stats.total_programs,
    })
}

async fn open_xmltv_response(
    raw_url: &str,
    initial_policy: UrlSafetyPolicy,
    cancel: &PortalCancelToken,
) -> Result<(reqwest::Response, Option<String>), AppError> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| AppError::internal(format!("Failed to create HTTP client: {e}")))?;

    let mut current_url = assert_remote_url_allowed(raw_url, &initial_policy)?;
    let mut active_policy = initial_policy;

    for _hop in 0..=XMLTV_MAX_REDIRECTS {
        cancel.check()?;
        let resp = tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                return Err(AppError::Cancelled { operation_id: None });
            }
            res = client.get(current_url.as_str()).send() => {
                res.map_err(|e| AppError::network(format!("XMLTV fetch {} failed: {e}", redact_url(current_url.as_str()))))?
            }
        };

        if resp.status().is_redirection() {
            if let Some(loc) = resp.headers().get(reqwest::header::LOCATION) {
                if let Ok(loc_str) = loc.to_str() {
                    let next_url =
                        assert_redirect_url_allowed(&current_url, loc_str, &active_policy)?;
                    if next_url.origin() != current_url.origin() {
                        active_policy = UrlSafetyPolicy::strict();
                    }
                    current_url = next_url;
                    continue;
                }
            }
        }

        if !resp.status().is_success() {
            return Err(AppError::network(format!(
                "XMLTV endpoint {} returned HTTP {}",
                redact_url(current_url.as_str()),
                resp.status().as_u16()
            )));
        }

        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        return Ok((resp, content_type));
    }

    Err(AppError::network("Too many redirects fetching XMLTV feed"))
}

#[tauri::command]
pub async fn get_epg_channels(
    state: State<'_, AppState>,
    limit: Option<usize>,
    offset: Option<usize>,
    search: Option<String>,
) -> Result<Vec<EpgChannel>, AppError> {
    let lim = limit.unwrap_or(500);
    let off = offset.unwrap_or(0);
    if let Some(term) = search.filter(|s| !s.trim().is_empty()) {
        state
            .db
            .read_epg(move |conn| db_search_epg_channels(conn, &term, lim))
            .await
    } else {
        state
            .db
            .read_epg(move |conn| db_get_epg_channels(conn, lim, off))
            .await
    }
}

#[tauri::command]
pub async fn get_epg_programs(
    state: State<'_, AppState>,
    channel_id: String,
    from_epoch_secs: Option<f64>,
    to_epoch_secs: Option<f64>,
    limit: Option<usize>,
) -> Result<Vec<EpgProgram>, AppError> {
    state
        .db
        .get_epg_programs(channel_id, from_epoch_secs, to_epoch_secs, limit.unwrap_or(500))
        .await
}

#[tauri::command]
pub async fn get_now_playing_batch(
    state: State<'_, AppState>,
    channel_ids: Vec<String>,
    now_epoch_secs: Option<f64>,
) -> Result<Vec<EpgNowPlayingEntry>, AppError> {
    let now = now_epoch_secs.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0)
    });
    state.db.get_now_playing_batch(channel_ids, now).await
}

#[tauri::command]
pub async fn save_epg_mapping(
    state: State<'_, AppState>,
    channel_key: String,
    epg_channel_id: String,
    playlist_id: Option<String>,
) -> Result<(), AppError> {
    state
        .db
        .save_epg_mapping(channel_key, epg_channel_id, playlist_id)
        .await
}

#[tauri::command]
pub async fn delete_epg_mapping(
    state: State<'_, AppState>,
    channel_key: String,
) -> Result<(), AppError> {
    state
        .db
        .write("delete-epg-mapping", move |conn, _| {
            db_delete_epg_mapping(conn, &channel_key)
        })
        .await
}
