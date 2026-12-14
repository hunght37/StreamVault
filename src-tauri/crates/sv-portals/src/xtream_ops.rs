use std::collections::BTreeMap;
use std::io::Cursor;

use serde_json::Value;
use sv_core::{AppError, StreamFormat};
use sv_db::{epg::upsert_epg_batch, DbHandle};
use sv_parsers::{parse_xmltv_stream, XmltvBatch, XmltvParseStats};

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

    /// Fetches `<server_url>/xmltv.php` and streams it through `sv_parsers::parse_xmltv_stream` into `sv-db`.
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
        let resp = self
            .http
            .get_text(url.as_str(), PortalRequestOptions::with_headers(&headers), cancel)
            .await?;
        if resp.status >= 400 {
            return Err(AppError::portal(format!("Xtream XMLTV endpoint returned HTTP {}", resp.status)));
        }

        let mut channels = Vec::new();
        let mut programs = Vec::new();
        let stats = parse_xmltv_stream(
            Cursor::new(resp.body.into_bytes()),
            Some(source_url_label),
            |batch| {
                match batch {
                    XmltvBatch::Channels(ch) => channels.extend(ch),
                    XmltvBatch::Programs(pr) => programs.extend(pr),
                }
                Ok(())
            },
        )
        .map_err(|e| AppError::portal(format!("Failed to parse Xtream XMLTV: {e}")))?;

        let src = source_url_label.to_string();
        db.write("xtream-full-epg", move |conn, ctx| {
            upsert_epg_batch(conn, ctx, &src, &channels, &programs, true)?;
            Ok(())
        })
        .await?;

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
