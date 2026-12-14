use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use sv_core::{redact_error, redact_url, AppError};
use tokio::sync::Mutex;

use crate::http::{PortalCancelToken, PortalHttpClient, PortalHttpResponse, PortalRequestOptions};
use crate::stalker_discovery::{is_stalker_auth_failure_body_or_json, is_stalker_auth_failure_value};
use crate::stalker_identity::normalize_identity_value;
use crate::stalker_types::StalkerConfig;
use crate::stalker_wire::{build_stalker_identity_headers_and_params, build_stalker_request_url};

pub const STALKER_WATCHDOG_DEFAULT_SECONDS: u32 = 120;
const STALKER_WATCHDOG_MIN_SECONDS: u32 = 30;
const STALKER_WATCHDOG_MAX_SECONDS: u32 = 3600;
const CREATE_LINK_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct StalkerClient {
    pub(crate) config: Arc<Mutex<StalkerConfig>>,
    http: PortalHttpClient,
}

impl StalkerClient {
    pub fn new(config: StalkerConfig, http: PortalHttpClient) -> Self {
        Self {
            config: Arc::new(Mutex::new(config)),
            http,
        }
    }

    pub async fn snapshot_config(&self) -> StalkerConfig {
        self.config.lock().await.clone()
    }

    pub async fn request(
        &self,
        params: &BTreeMap<String, String>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Value, AppError> {
        let cfg = self.snapshot_config().await;
        let token = cfg.token.clone();
        match self.raw_json(&cfg, &cfg.portal_url, params, token.as_deref(), cancel).await {
            Ok(val) => check_stalker_js_error(val),
            Err(AppError::Auth { .. }) => {
                {
                    let mut guard = self.config.lock().await;
                    guard.token = None;
                    guard.is_full_portal = Some(true);
                }
                let auth = self.authenticate(cancel).await?;
                let updated = self.snapshot_config().await;
                let val = self
                    .raw_json(&updated, &updated.portal_url, params, Some(&auth.token), cancel)
                    .await?;
                check_stalker_js_error(val)
            }
            Err(other) => Err(other),
        }
    }

    pub async fn watchdog_ping(
        &self,
        init: bool,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<(), AppError> {
        let mut params = BTreeMap::new();
        params.insert("type".to_string(), "watchdog".to_string());
        params.insert("action".to_string(), "get_events".to_string());
        params.insert("event_active_id".to_string(), "0".to_string());
        params.insert("cur_play_type".to_string(), "0".to_string());
        params.insert("init".to_string(), if init { "1" } else { "0" }.to_string());
        let _ = self.request(&params, cancel).await?;
        Ok(())
    }

    pub(crate) async fn raw_request_at(
        &self,
        cfg: &StalkerConfig,
        endpoint: &str,
        params: &BTreeMap<String, String>,
        token: Option<&str>,
        skip_guard: bool,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<PortalHttpResponse, AppError> {
        let (req_params, mut headers) = build_stalker_identity_headers_and_params(
            &cfg.mac_address,
            params,
            token,
            cfg.identity.serial_number.as_deref(),
        );
        if let Some(ua) = normalize_identity_value(cfg.user_agent.as_deref()) {
            headers.insert("User-Agent".to_string(), ua);
        }
        let url = build_stalker_request_url(endpoint, &req_params)
            .ok_or_else(|| AppError::validation("Invalid Stalker portal URL"))?;
        let is_create_link = params.get("action").map(String::as_str) == Some("create_link");
        let opts = PortalRequestOptions {
            headers: &headers,
            timeout: if is_create_link {
                CREATE_LINK_TIMEOUT
            } else {
                crate::http::DEFAULT_PORTAL_TIMEOUT
            },
            skip_connection_guard: skip_guard,
            policy_override: None,
        };
        self.http.get_text(&url, opts, cancel).await
    }

    pub(crate) async fn raw_json(
        &self,
        cfg: &StalkerConfig,
        endpoint: &str,
        params: &BTreeMap<String, String>,
        token: Option<&str>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Value, AppError> {
        let resp = self
            .raw_request_at(cfg, endpoint, params, token, false, cancel)
            .await?;
        if resp.status == 401 || resp.status == 403 {
            return Err(AppError::auth("Authorization failed."));
        }
        if resp.status >= 400 {
            return Err(AppError::portal(format!(
                "Stalker endpoint {} returned HTTP {}",
                redact_url(&resp.final_url),
                resp.status
            )));
        }
        if is_stalker_auth_failure_body_or_json(&resp.body) {
            return Err(AppError::auth("Authorization failed."));
        }
        let val: Value = serde_json::from_str(&resp.body).map_err(|e| {
            AppError::portal(format!(
                "Invalid JSON from Stalker {}: {}",
                redact_url(&resp.final_url),
                redact_error(&e.to_string())
            ))
        })?;
        if is_stalker_auth_failure_value(&val) {
            return Err(AppError::auth("Authorization failed."));
        }
        Ok(val)
    }
}

pub fn normalize_watchdog_seconds(raw: Option<u32>) -> u32 {
    raw.unwrap_or(STALKER_WATCHDOG_DEFAULT_SECONDS)
        .clamp(STALKER_WATCHDOG_MIN_SECONDS, STALKER_WATCHDOG_MAX_SECONDS)
}

pub(crate) fn val_as_i64(val: &Value) -> Option<i64> {
    match val {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn check_stalker_js_error(val: Value) -> Result<Value, AppError> {
    if let Some(err_val) = val.get("js").and_then(|js| js.get("error")) {
        match err_val {
            Value::Null | Value::Bool(false) => {}
            Value::String(s) if s.trim().is_empty() => {}
            Value::String(s) => {
                return Err(AppError::portal(format!("Stalker error: {s}")));
            }
            other => {
                return Err(AppError::portal(format!("Stalker error: {other}")));
            }
        }
    }
    Ok(val)
}
