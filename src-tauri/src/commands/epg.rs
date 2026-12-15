use std::io::BufReader;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sv_core::{
    assert_redirect_url_allowed, assert_remote_url_allowed, redact_url, AppError, EpgChannel,
    EpgNowPlayingEntry, EpgProgram, UrlSafetyPolicy,
};
use sv_db::epg::{
    delete_epg_mapping as db_delete_epg_mapping, get_epg_channels as db_get_epg_channels,
    search_epg_channels as db_search_epg_channels,
};
use sv_portals::PortalCancelToken;
use tauri::State;

#[path = "epg_ingest.rs"]
mod epg_ingest;

use epg_ingest::{
    import_xmltv_file_with_db, import_xmltv_text_with_db, ingest_xmltv_from_stream_reader,
    ChannelReader, PortalCancelGuard,
};
use crate::commands::portals::XmltvImportResult;
use crate::state::AppState;

const XMLTV_MAX_REDIRECTS: usize = 5;
const XMLTV_STREAM_CHUNK_QUEUE: usize = 8;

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

    let ingest_fut = ingest_xmltv_from_stream_reader(
        &state,
        op_id,
        trimmed,
        content_type,
        cancel,
        move || Ok(BufReader::new(ChannelReader::new(chunk_rx))),
    );

    let ((), result) = tokio::try_join!(fetch_fut, ingest_fut)?;
    Ok(result)
}

#[tauri::command]
pub async fn import_xmltv_text(
    state: State<'_, AppState>,
    text: String,
    source_label: Option<String>,
    operation_id: Option<String>,
) -> Result<XmltvImportResult, AppError> {
    let op_id = operation_id.unwrap_or_else(|| "import-xmltv-text".to_string());
    let cancel = state.register_portal_cancel(&op_id);
    let _cancel_guard = PortalCancelGuard {
        state: &state,
        op_id: op_id.clone(),
    };
    import_xmltv_text_with_db(&state.db, op_id, text, source_label, cancel).await
}

#[tauri::command]
pub async fn import_xmltv_file(
    state: State<'_, AppState>,
    file_path: String,
    operation_id: Option<String>,
) -> Result<XmltvImportResult, AppError> {
    let op_id = operation_id.unwrap_or_else(|| "import-xmltv-file".to_string());
    let cancel = state.register_portal_cancel(&op_id);
    let _cancel_guard = PortalCancelGuard {
        state: &state,
        op_id: op_id.clone(),
    };
    import_xmltv_file_with_db(&state.db, op_id, file_path, cancel).await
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use sv_core::AppError;
    use sv_db::epg::get_epg_channels;
    use sv_db::DbHandle;
    use sv_portals::PortalCancelToken;

    use super::epg_ingest::{
        import_xmltv_file_with_db, import_xmltv_text_with_db, MAX_XMLTV_TEXT_BYTES,
    };

    const SAMPLE_XMLTV: &str = concat!(
        r#"<?xml version="1.0" encoding="UTF-8"?>"#,
        r#"<tv><channel id="news.one"><display-name>News One</display-name></channel>"#,
        r#"<programme start="20261215120000 +0000" stop="20261215130000 +0000" channel="news.one">"#,
        r#"<title>Midday Report</title></programme></tv>"#
    );

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("sv_epg_{label}_{}_{}", std::process::id(), nanos));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn encode_gzip_stored(data: &[u8]) -> Vec<u8> {
        let mut crc = 0xffff_ffffu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xedb8_8320u32 & mask);
            }
        }
        let len = data.len() as u16;
        let mut out = Vec::with_capacity(23 + data.len());
        out.extend_from_slice(&[0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0x00, 0xff, 0x01]);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(data);
        out.extend_from_slice(&(!crc).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out
    }

    #[tokio::test]
    async fn import_xmltv_text_valid_and_validation_errors() {
        let root = temp_dir("text");
        let db = DbHandle::open(root.join("sv.db")).expect("open db");
        let cancel = PortalCancelToken::new();

        let empty = import_xmltv_text_with_db(&db, "op-1".into(), "   ".into(), None, cancel.clone()).await;
        assert!(matches!(empty, Err(AppError::Validation { .. })));

        let html = import_xmltv_text_with_db(&db, "op-2".into(), "<html></html>".into(), None, cancel.clone()).await;
        assert!(matches!(html, Err(AppError::Validation { .. })));

        let bad_xml = import_xmltv_text_with_db(&db, "op-3".into(), "<tv><channel id=\"a\"></tv>".into(), None, cancel.clone()).await;
        assert!(matches!(bad_xml, Err(AppError::Portal { .. })));

        let too_big = import_xmltv_text_with_db(&db, "op-4".into(), "a".repeat(MAX_XMLTV_TEXT_BYTES + 1), None, cancel.clone()).await;
        assert!(matches!(too_big, Err(AppError::Validation { .. })));

        let res = import_xmltv_text_with_db(&db, "op-5".into(), SAMPLE_XMLTV.into(), Some("My Guide".into()), cancel.clone())
            .await
            .expect("valid xmltv text");
        assert_eq!((res.total_channels, res.total_programs), (1, 1));

        // Non-XMLTV error must not wipe previously imported XMLTV data
        let bad_overwrite = import_xmltv_text_with_db(&db, "op-6".into(), "plain text".into(), Some("My Guide".into()), cancel).await;
        assert!(matches!(bad_overwrite, Err(AppError::Validation { .. })));

        let channels = db.read_epg(|conn| get_epg_channels(conn, 50, 0)).await.expect("channels");
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0].source_url.as_deref(), Some("pasted-xml://my-guide"));
        let progs = db.get_epg_programs("news.one".into(), None, None, 20).await.expect("progs");
        assert_eq!(progs.len(), 1);
        assert_eq!(progs[0].title, "Midday Report");

        let _ = db.drain_and_shutdown(Duration::from_secs(2)).await;
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn import_xmltv_file_supports_plain_xml_and_gzip() {
        let root = temp_dir("file");
        let db = DbHandle::open(root.join("sv.db")).expect("open db");
        let cancel = PortalCancelToken::new();

        assert!(matches!(import_xmltv_file_with_db(&db, "op-1".into(), " ".into(), cancel.clone()).await, Err(AppError::Validation { .. })));
        let missing = root.join("missing.xml").to_string_lossy().into_owned();
        assert!(matches!(import_xmltv_file_with_db(&db, "op-2".into(), missing, cancel.clone()).await, Err(AppError::Io { .. })));

        let empty_path = root.join("empty.xml");
        std::fs::write(&empty_path, b"").expect("write empty");
        assert!(matches!(
            import_xmltv_file_with_db(&db, "op-3".into(), empty_path.to_string_lossy().into_owned(), cancel.clone()).await,
            Err(AppError::Validation { .. })
        ));

        let xml_path = root.join("guide.xml");
        std::fs::write(&xml_path, SAMPLE_XMLTV).expect("write xml");
        let res_plain = import_xmltv_file_with_db(&db, "op-4".into(), xml_path.to_string_lossy().into_owned(), cancel.clone())
            .await
            .expect("plain xml import");
        assert_eq!((res_plain.total_channels, res_plain.total_programs), (1, 1));

        let gz_path = root.join("guide.xml.gz");
        std::fs::write(&gz_path, encode_gzip_stored(SAMPLE_XMLTV.as_bytes())).expect("write gz");
        let res_gz = import_xmltv_file_with_db(&db, "op-5".into(), gz_path.to_string_lossy().into_owned(), cancel)
            .await
            .expect("gz xml import");
        assert_eq!((res_gz.total_channels, res_gz.total_programs), (1, 1));

        let channels = db.read_epg(|conn| get_epg_channels(conn, 50, 0)).await.expect("channels");
        assert_eq!(channels.len(), 1);
        assert!(channels[0].source_url.as_deref().unwrap_or("").starts_with("local-file://"));

        let _ = db.drain_and_shutdown(Duration::from_secs(2)).await;
        let _ = std::fs::remove_dir_all(root);
    }
}
