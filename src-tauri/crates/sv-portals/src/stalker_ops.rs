use std::collections::BTreeMap;

use serde_json::Value;
use sv_core::AppError;

use crate::http::PortalCancelToken;
use crate::stalker::{val_as_i64, StalkerClient};
use crate::stalker_types::{StalkerConfig, StalkerResolvedStream};
use crate::stalker_identity::{
    normalize_identity_value, STALKER_MAG_USER_AGENT, STALKER_STREAM_USER_AGENT,
};
use crate::stalker_series::load_stalker_series_catalog;
use crate::stalker_series_playback::{
    resolve_stalker_episode_command, resolve_stalker_playback_url,
    resolve_stalker_static_playback_url, should_resolve_movie_file_id,
};
use crate::stalker_series_types::{
    unwrap_stalker_js_data, StalkerResolvedEpisode, StalkerSeriesCatalog,
};
use crate::stalker_wire::{
    build_stalker_identity_headers_and_params, is_stalker_stream_credential_safe,
};

impl StalkerClient {
    pub async fn get_categories(
        &self,
        media_type: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        let mut params = BTreeMap::new();
        params.insert("type".to_string(), media_type.to_string());
        params.insert(
            "action".to_string(),
            if media_type == "itv" { "get_genres" } else { "get_categories" }.to_string(),
        );
        let resp = self.request(&params, cancel).await?;
        Ok(unwrap_stalker_js_data(&resp)
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default())
    }

    pub async fn get_ordered_list(
        &self,
        media_type: &str,
        category: &str,
        page: u32,
        query: Option<&str>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Value, AppError> {
        let mut params = BTreeMap::new();
        params.insert("type".to_string(), media_type.to_string());
        params.insert("action".to_string(), "get_ordered_list".to_string());
        params.insert("category".to_string(), category.to_string());
        params.insert(
            "genre".to_string(),
            if media_type == "vod" { "0" } else { category }.to_string(),
        );
        params.insert("p".to_string(), page.max(1).to_string());
        if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
            params.insert("search".to_string(), q.to_string());
        }
        self.request(&params, cancel).await
    }

    pub async fn get_series_catalog(
        &self,
        item_id: &str,
        title: &str,
        raw_item: &Value,
        fallback_poster: Option<&str>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<StalkerSeriesCatalog, AppError> {
        load_stalker_series_catalog(item_id, title, raw_item, fallback_poster, |params| async move {
            self.request(&params, cancel).await
        })
        .await
    }

    pub async fn resolve_episode_command(
        &self,
        episode: &StalkerResolvedEpisode,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<String, AppError> {
        resolve_stalker_episode_command(episode, |params| async move {
            self.request(&params, cancel).await
        })
        .await
    }

    pub async fn create_link(
        &self,
        media_type: &str,
        cmd: &str,
        series_num: Option<i32>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<StalkerResolvedStream, AppError> {
        let cfg = self.snapshot_config().await;
        let mut params = BTreeMap::new();
        params.insert("type".to_string(), media_type.to_string());
        params.insert("action".to_string(), "create_link".to_string());
        params.insert("cmd".to_string(), cmd.to_string());
        params.insert("disable_ad".to_string(), "0".to_string());
        params.insert("download".to_string(), "0".to_string());
        if let Some(s) = series_num {
            params.insert("series".to_string(), s.to_string());
        }

        let resp = self.request(&params, cancel).await?;
        let resp_cmd = resp
            .get("js")
            .and_then(|j| j.get("cmd"))
            .and_then(|c| c.as_str())
            .unwrap_or("");
        let resolved_url = resolve_stalker_playback_url(&cfg.portal_url, cmd, resp_cmd);
        if resolved_url.is_empty() {
            return Err(AppError::portal("Stalker create_link returned no stream URL"));
        }

        let updated = self.snapshot_config().await;
        let headers = build_stream_headers(&updated, &resolved_url);
        Ok(StalkerResolvedStream {
            stream_url: resolved_url,
            headers,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn resolve_movie_or_live_stream(
        &self,
        media_type: &str,
        movie_id: &str,
        cmd: &str,
        has_files: Option<&Value>,
        use_http_tmp_link: Option<&Value>,
        use_load_balancing: Option<&Value>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<StalkerResolvedStream, AppError> {
        let mut effective_cmd = cmd.to_string();
        if should_resolve_movie_file_id(has_files, &effective_cmd) {
            let mut params = BTreeMap::new();
            params.insert("type".to_string(), "vod".to_string());
            params.insert("action".to_string(), "get_ordered_list".to_string());
            params.insert("movie_id".to_string(), movie_id.to_string());
            params.insert("p".to_string(), "1".to_string());
            let files_resp = self.request(&params, cancel).await?;
            let files = unwrap_stalker_js_data(&files_resp)
                .and_then(|v| v.as_array())
                .ok_or_else(|| AppError::portal("Movie has no playable file."))?;
            let file_id = files
                .first()
                .and_then(|f| f.get("id"))
                .and_then(val_as_i64)
                .filter(|&id| id > 0)
                .ok_or_else(|| AppError::portal("Movie has no playable file."))?;
            effective_cmd = format!("/media/file_{file_id}.mpg");
        }

        let cfg = self.snapshot_config().await;
        if let Some(static_url) =
            resolve_stalker_static_playback_url(use_http_tmp_link, use_load_balancing, &effective_cmd)
        {
            if cfg.is_full_portal.unwrap_or(false)
                && is_stalker_stream_credential_safe(&cfg.portal_url, &static_url)
                && cfg.token.is_none()
            {
                let _ = self.authenticate(cancel).await;
            }
            let updated = self.snapshot_config().await;
            let headers = build_stream_headers(&updated, &static_url);
            return Ok(StalkerResolvedStream {
                stream_url: static_url,
                headers,
            });
        }

        self.create_link(media_type, &effective_cmd, None, cancel).await
    }

    pub async fn get_short_epg(
        &self,
        channel_id: &str,
        size: u32,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        let mut params = BTreeMap::new();
        params.insert("type".to_string(), "itv".to_string());
        params.insert("action".to_string(), "get_short_epg".to_string());
        params.insert("ch_id".to_string(), channel_id.to_string());
        params.insert("size".to_string(), size.max(1).to_string());
        let resp = self.request(&params, cancel).await?;
        Ok(unwrap_stalker_js_data(&resp)
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default())
    }

    pub async fn get_epg_info(
        &self,
        period_hours: u32,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Value, AppError> {
        let mut params = BTreeMap::new();
        params.insert("type".to_string(), "itv".to_string());
        params.insert("action".to_string(), "get_epg_info".to_string());
        params.insert("period".to_string(), period_hours.max(1).to_string());
        let resp = self.request(&params, cancel).await?;
        Ok(unwrap_stalker_js_data(&resp)
            .cloned()
            .unwrap_or_else(|| Value::Object(Default::default())))
    }
}

pub fn build_stream_headers(cfg: &StalkerConfig, stream_url: &str) -> BTreeMap<String, String> {
    if !is_stalker_stream_credential_safe(&cfg.portal_url, stream_url) {
        let mut h = BTreeMap::new();
        h.insert("User-Agent".to_string(), STALKER_STREAM_USER_AGENT.to_string());
        h.insert("Accept".to_string(), "*/*".to_string());
        h.insert("Connection".to_string(), "keep-alive".to_string());
        return h;
    }
    let (_, mut headers) = build_stalker_identity_headers_and_params(
        &cfg.mac_address,
        &BTreeMap::new(),
        cfg.token.as_deref(),
        cfg.identity.serial_number.as_deref(),
    );
    if let Some(ua) = normalize_identity_value(cfg.user_agent.as_deref()) {
        headers.insert("User-Agent".to_string(), ua);
    } else {
        headers.insert("User-Agent".to_string(), STALKER_MAG_USER_AGENT.to_string());
    }
    if let Some(origin) = normalize_identity_value(cfg.origin.as_deref()) {
        headers.insert("Origin".to_string(), origin);
    }
    if let Some(referer) = normalize_identity_value(cfg.referrer.as_deref()) {
        headers.insert("Referer".to_string(), referer);
    }
    headers
}
