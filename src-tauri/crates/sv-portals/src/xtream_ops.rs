use std::collections::BTreeMap;
use std::io::{BufReader, Read};
use std::time::Duration;

use serde_json::Value;
use sv_core::{AppError, StreamFormat};
use sv_db::{epg::upsert_epg_batch, DbHandle};
use sv_parsers::{
    parse_xmltv_stream_with_options, ParserError, XmltvBatch, XmltvParseOptions, XmltvParseStats,
};
use tokio::sync::mpsc;

use crate::http::{PortalCancelToken, PortalRequestOptions};
use crate::xtream::XtreamClient;
use crate::xtream_epg::{normalize_epg_listings, NormalizedXtreamEpgItem};
use crate::xtream_models::{resolve_xtream_vod_playback_source, XtreamCodeAction};
use crate::xtream_urls::{
    build_xtream_live_urls, build_xtream_request_headers, build_xtream_stream_url,
    build_xtream_timeshift_url, normalize_xtream_server_url,
};

impl XtreamClient {
    pub async fn get_live_categories(&self, cancel: Option<&PortalCancelToken>) -> Result<Vec<Value>, AppError> {
        self.request_array(XtreamCodeAction::GetLiveCategories, None, cancel).await
    }

    pub async fn get_vod_categories(&self, cancel: Option<&PortalCancelToken>) -> Result<Vec<Value>, AppError> {
        self.request_array(XtreamCodeAction::GetVodCategories, None, cancel).await
    }

    pub async fn get_series_categories(&self, cancel: Option<&PortalCancelToken>) -> Result<Vec<Value>, AppError> {
        self.request_array(XtreamCodeAction::GetSeriesCategories, None, cancel).await
    }

    pub async fn get_live_streams(
        &self,
        category_id: Option<&str>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        self.request_array(XtreamCodeAction::GetLiveStreams, category_id, cancel).await
    }

    pub async fn get_vod_streams(
        &self,
        category_id: Option<&str>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        self.request_array(XtreamCodeAction::GetVodStreams, category_id, cancel).await
    }

    pub async fn get_series(
        &self,
        category_id: Option<&str>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        self.request_array(XtreamCodeAction::GetSeries, category_id, cancel).await
    }

    pub async fn get_vod_info(&self, vod_id: i64, cancel: Option<&PortalCancelToken>) -> Result<Value, AppError> {
        let mut params = BTreeMap::new();
        params.insert("vod_id".to_string(), vod_id.to_string());
        self.request_action(XtreamCodeAction::GetVodInfo, &params, cancel).await
    }

    pub async fn get_series_info(&self, series_id: i64, cancel: Option<&PortalCancelToken>) -> Result<Value, AppError> {
        let mut params = BTreeMap::new();
        params.insert("series_id".to_string(), series_id.to_string());
        self.request_action(XtreamCodeAction::GetSeriesInfo, &params, cancel).await
    }

    pub async fn get_short_epg(
        &self,
        stream_id: i64,
        limit: Option<u32>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<NormalizedXtreamEpgItem>, AppError> {
        let mut params = BTreeMap::new();
        params.insert("stream_id".to_string(), stream_id.to_string());
        if let Some(l) = limit {
            params.insert("limit".to_string(), l.to_string());
        }
        let val = self.request_action(XtreamCodeAction::GetShortEpg, &params, cancel).await?;
        Ok(normalize_epg_listings(&val, self.server_timezone.as_deref(), false))
    }

    pub async fn get_simple_data_table(
        &self,
        stream_id: i64,
        use_date_alias: bool,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<NormalizedXtreamEpgItem>, AppError> {
        let mut params = BTreeMap::new();
        params.insert("stream_id".to_string(), stream_id.to_string());
        let action = if use_date_alias {
            XtreamCodeAction::GetSimpleDateTable
        } else {
            XtreamCodeAction::GetSimpleDataTable
        };
        let val = self.request_action(action, &params, cancel).await?;
        Ok(normalize_epg_listings(&val, self.server_timezone.as_deref(), true))
    }

    /// Fetches `<server_url>/xmltv.php` as a binary stream and flushes `XmltvBatch` items
    /// incrementally to `sv-db` as `sv_parsers::parse_xmltv_stream_with_options` emits them.
    pub async fn fetch_full_epg(
        &self,
        db: &DbHandle,
        source_url_label: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<XmltvParseStats, AppError> {
        let base = normalize_xtream_server_url(&self.connection.server_url)?;
        let mut url = reqwest::Url::parse(&format!("{base}/xmltv.php"))
            .map_err(|_| AppError::validation("Invalid Xtream XMLTV URL"))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("username", self.connection.username.trim());
            pairs.append_pair("password", self.connection.password.trim());
        }
        let headers = build_xtream_request_headers(&self.connection);
        let mut opts = PortalRequestOptions::with_headers(&headers);
        opts.timeout = Duration::from_secs(60);
        let mut stream = self.http.open_stream(url.as_str(), opts, cancel).await?;
        if stream.status >= 400 {
            return Err(AppError::portal(format!(
                "Xtream XMLTV endpoint returned HTTP {}",
                stream.status
            )));
        }

        let (chunk_tx, chunk_rx) = mpsc::channel::<Result<Vec<u8>, AppError>>(8);
        let (batch_tx, mut batch_rx) = mpsc::channel::<XmltvBatch>(8);

        let parse_source = source_url_label.to_string();
        let parse_content_type = stream.content_type.clone();
        let parse_cancel = cancel.cloned();

        let parse_handle = tokio::task::spawn_blocking(move || {
            let reader = BufReader::new(ChannelChunkReader::new(chunk_rx));
            let options = XmltvParseOptions {
                source_url: Some(parse_source),
                content_type: parse_content_type,
                ..Default::default()
            };
            parse_xmltv_stream_with_options(reader, options, move |batch| {
                if let Some(tok) = &parse_cancel {
                    tok.check()?;
                }
                batch_tx.blocking_send(batch).map_err(|_| AppError::Cancelled {
                    operation_id: parse_cancel
                        .as_ref()
                        .and_then(|t| t.operation_id().map(str::to_string)),
                })
            })
        });

        let pump_fut = async move {
            loop {
                tokio::select! {
                    biased;
                    _ = chunk_tx.closed() => break,
                    res = stream.next_chunk() => match res {
                        Ok(Some(chunk)) => {
                            if !chunk.is_empty() && chunk_tx.send(Ok(chunk)).await.is_err() {
                                break;
                            }
                        }
                        Ok(None) => break,
                        Err(err) => {
                            let _ = chunk_tx.send(Err(err.clone())).await;
                            return Err(err);
                        }
                    }
                }
            }
            Ok::<(), AppError>(())
        };

        let db_fut = async move {
            let mut did_refresh = false;
            while let Some(batch) = batch_rx.recv().await {
                let refresh_source = !did_refresh;
                did_refresh = true;
                let src = source_url_label.to_string();
                db.write("xtream-full-epg", move |conn, ctx| {
                    match batch {
                        XmltvBatch::Channels(ch) => {
                            upsert_epg_batch(conn, ctx, &src, &ch, &[], refresh_source)?;
                        }
                        XmltvBatch::Programs(pr) => {
                            upsert_epg_batch(conn, ctx, &src, &[], &pr, refresh_source)?;
                        }
                    }
                    Ok(())
                })
                .await?;
            }
            Ok::<bool, AppError>(did_refresh)
        };

        let (pump_res, db_res) = tokio::join!(pump_fut, db_fut);
        let join_res = parse_handle.await;

        pump_res?;
        let did_refresh = db_res?;
        let parse_res = join_res
            .map_err(|err| AppError::internal(format!("XMLTV parser task failed: {err}")))?;

        let stats = match parse_res {
            Ok(stats) => stats,
            Err(ParserError::Callback(app_err @ AppError::Cancelled { .. })) => {
                return Err(app_err);
            }
            Err(err) => {
                return Err(AppError::portal(format!("Failed to parse Xtream XMLTV: {err}")));
            }
        };

        if !did_refresh {
            let src = source_url_label.to_string();
            db.write("xtream-full-epg", move |conn, ctx| {
                upsert_epg_batch(conn, ctx, &src, &[], &[], true)?;
                Ok(())
            })
            .await?;
        }

        Ok(stats)
    }

    pub fn build_live_urls(&self, stream_id: i64, format: StreamFormat) -> Result<(String, Option<String>), AppError> {
        build_xtream_live_urls(
            &self.connection.server_url,
            &self.connection.username,
            &self.connection.password,
            stream_id,
            format,
        )
    }

    pub fn build_timeshift_url(
        &self,
        stream_id: i64,
        duration_minutes: u32,
        start_epoch_secs: i64,
    ) -> Result<String, AppError> {
        build_xtream_timeshift_url(
            &self.connection.server_url,
            &self.connection.username,
            &self.connection.password,
            stream_id,
            duration_minutes,
            start_epoch_secs,
            self.server_timezone.as_deref(),
        )
    }

    pub async fn resolve_vod_stream_url(
        &self,
        vod_id: i64,
        fallback_payload: Option<&Value>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<String, AppError> {
        if let Some(payload) = fallback_payload {
            if let Some(src) = resolve_xtream_vod_playback_source(payload) {
                return self.source_to_url(&src);
            }
        }
        let info = self.get_vod_info(vod_id, cancel).await?;
        let src = resolve_xtream_vod_playback_source(&info).ok_or_else(|| {
            AppError::portal("This movie has no complete stream ID and file extension or direct address.")
        })?;
        self.source_to_url(&src)
    }

    fn source_to_url(&self, src: &crate::xtream_models::XtreamVodPlaybackSource) -> Result<String, AppError> {
        if let Some(direct) = &src.direct_source {
            return Ok(direct.clone());
        }
        build_xtream_stream_url(
            &self.connection.server_url,
            &self.connection.username,
            &self.connection.password,
            "movie",
            src.stream_id,
            &src.container_extension,
        )
    }
}

struct ChannelChunkReader {
    rx: mpsc::Receiver<Result<Vec<u8>, AppError>>,
    current: Vec<u8>,
    offset: usize,
    eof: bool,
}

impl ChannelChunkReader {
    fn new(rx: mpsc::Receiver<Result<Vec<u8>, AppError>>) -> Self {
        Self {
            rx,
            current: Vec::new(),
            offset: 0,
            eof: false,
        }
    }
}

impl Read for ChannelChunkReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        while self.offset >= self.current.len() {
            if self.eof {
                return Ok(0);
            }
            match self.rx.blocking_recv() {
                Some(Ok(chunk)) => {
                    if chunk.is_empty() {
                        continue;
                    }
                    self.current = chunk;
                    self.offset = 0;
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
        let avail = &self.current[self.offset..];
        let n = avail.len().min(buf.len());
        buf[..n].copy_from_slice(&avail[..n]);
        self.offset += n;
        if self.offset >= self.current.len() {
            self.current.clear();
            self.offset = 0;
        }
        Ok(n)
    }
}
