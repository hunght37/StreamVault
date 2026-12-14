use std::io::Cursor;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sv_core::{
    assert_redirect_url_allowed, assert_remote_url_allowed, redact_url, AppError, EpgChannel,
    EpgNowPlayingEntry, EpgProgram, UrlSafetyPolicy,
};
use sv_db::epg::{
    delete_epg_mapping as db_delete_epg_mapping, get_epg_channels as db_get_epg_channels,
    search_epg_channels as db_search_epg_channels, upsert_epg_batch,
};
use sv_parsers::{parse_xmltv_stream_with_options, XmltvBatch, XmltvParseOptions};
use tauri::State;

use crate::commands::portals::XmltvImportResult;
use crate::state::AppState;

const XMLTV_MAX_REDIRECTS: usize = 5;

#[tauri::command]
pub async fn import_xmltv(
    state: State<'_, AppState>,
    url: String,
    operation_id: Option<String>,
) -> Result<XmltvImportResult, AppError> {
    let trimmed = url.trim().to_string();
    let op_id = operation_id.unwrap_or_else(|| "import-xmltv".to_string());
    let cancel = state.register_portal_cancel(&op_id);
    let policy = state.url_safety_policy_for(&trimmed);

    let fetch_res = fetch_xmltv_bytes(&trimmed, policy, &cancel).await;
    state.remove_portal_cancel(&op_id);
    let (bytes, content_type) = fetch_res?;

    let mut channels = Vec::new();
    let mut programs = Vec::new();
    let stats = parse_xmltv_stream_with_options(
        Cursor::new(bytes),
        XmltvParseOptions {
            source_url: Some(trimmed.clone()),
            content_type,
            ..Default::default()
        },
        |batch| {
            if cancel.is_cancelled() {
                return Err(AppError::Cancelled {
                    operation_id: Some(op_id.clone()),
                });
            }
            match batch {
                XmltvBatch::Channels(ch) => channels.extend(ch),
                XmltvBatch::Programs(pr) => programs.extend(pr),
            }
            Ok(())
        },
    )
    .map_err(|e| AppError::portal(format!("Failed to parse XMLTV: {e}")))?;

    let source_label = trimmed;
    state
        .db
        .write(op_id, move |conn, ctx| {
            upsert_epg_batch(conn, ctx, &source_label, &channels, &programs, true)?;
            Ok(())
        })
        .await?;

    Ok(XmltvImportResult {
        total_channels: stats.total_channels,
        total_programs: stats.total_programs,
    })
}

async fn fetch_xmltv_bytes(
    raw_url: &str,
    initial_policy: UrlSafetyPolicy,
    cancel: &sv_portals::PortalCancelToken,
) -> Result<(Vec<u8>, Option<String>), AppError> {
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
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| AppError::network(format!("Failed reading XMLTV body: {e}")))?;
        return Ok((bytes.to_vec(), content_type));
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
