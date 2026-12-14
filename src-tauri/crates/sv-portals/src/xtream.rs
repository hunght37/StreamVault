use std::collections::BTreeMap;

use serde_json::Value;
use sv_core::{redact_error, redact_url, AppError};

use crate::http::{PortalCancelToken, PortalHttpClient, PortalRequestOptions};
use crate::xtream_models::{
    resolve_xtream_portal_status, XtreamAccountResponse, XtreamCodeAction, XtreamConnection,
    XtreamPortalStatus,
};
use crate::xtream_timezone::resolve_xtream_server_timezone;
use crate::xtream_urls::{build_xtream_request_headers, normalize_xtream_server_url};

#[derive(Clone)]
pub struct XtreamClient {
    pub(crate) connection: XtreamConnection,
    pub(crate) http: PortalHttpClient,
    pub(crate) server_timezone: Option<String>,
    pub(crate) allowed_output_formats: Vec<String>,
}

impl XtreamClient {
    pub fn new(connection: XtreamConnection, http: PortalHttpClient) -> Self {
        Self {
            connection,
            http,
            server_timezone: None,
            allowed_output_formats: Vec::new(),
        }
    }

    pub fn connection(&self) -> &XtreamConnection {
        &self.connection
    }

    pub fn server_timezone(&self) -> Option<&str> {
        self.server_timezone.as_deref()
    }

    pub fn set_server_timezone(&mut self, tz: Option<String>) {
        self.server_timezone = tz;
    }

    pub fn allowed_output_formats(&self) -> &[String] {
        &self.allowed_output_formats
    }

    /// Probes `get_account_info`, empty action `""`, then `get_profile`, validates account status,
    /// and caches resolved `server_timezone` + `allowed_output_formats`.
    pub async fn get_account_info(
        &mut self,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<XtreamAccountResponse, AppError> {
        let mut last_err: Option<AppError> = None;
        for action in ["get_account_info", "", "get_profile"] {
            if let Some(tok) = cancel {
                tok.check()?;
            }
            let payload = match self.request_raw(action, &BTreeMap::new(), cancel).await {
                Ok(v) => v,
                Err(AppError::Cancelled { operation_id }) => {
                    return Err(AppError::Cancelled { operation_id });
                }
                Err(err) => {
                    last_err = Some(err);
                    continue;
                }
            };
            let parsed = match serde_json::from_value::<XtreamAccountResponse>(payload) {
                Ok(acc) if acc.user_info.is_some() => acc,
                _ => continue,
            };
            let now_secs = chrono::Utc::now().timestamp();
            match resolve_xtream_portal_status(&parsed, now_secs) {
                XtreamPortalStatus::Active => {}
                XtreamPortalStatus::Unavailable => {
                    return Err(AppError::portal("Xtream did not return valid account information."));
                }
                XtreamPortalStatus::Expired => {
                    return Err(AppError::auth("Xtream subscription has expired."));
                }
                XtreamPortalStatus::Inactive => {
                    let stated = parsed
                        .user_info
                        .as_ref()
                        .and_then(|u| u.status.as_deref())
                        .map(|s| s.trim().to_ascii_lowercase())
                        .unwrap_or_default();
                    return Err(AppError::auth(if !stated.is_empty() && stated != "active" {
                        "Xtream account is disabled."
                    } else {
                        "Xtream did not accept the username and password."
                    }));
                }
            }
            if let Some(info) = &parsed.server_info {
                self.server_timezone = resolve_xtream_server_timezone(&info.to_clock_info());
            }
            if let Some(user_info) = &parsed.user_info {
                if let Some(formats) = &user_info.allowed_output_formats {
                    self.allowed_output_formats = formats.clone();
                }
            }
            return Ok(parsed);
        }

        Err(last_err
            .unwrap_or_else(|| AppError::portal("Xtream did not return account information.")))
    }

    pub async fn request_action(
        &self,
        action: XtreamCodeAction,
        params: &BTreeMap<String, String>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Value, AppError> {
        self.request_raw(action.as_str(), params, cancel).await
    }

    pub async fn request_raw(
        &self,
        action: &str,
        params: &BTreeMap<String, String>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Value, AppError> {
        let base = normalize_xtream_server_url(&self.connection.server_url)?;
        let mut url = reqwest::Url::parse(&format!("{base}/player_api.php"))
            .map_err(|_| AppError::validation("Invalid Xtream server URL"))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("username", self.connection.username.trim());
            pairs.append_pair("password", self.connection.password.trim());
            if !action.is_empty() {
                pairs.append_pair("action", action);
            }
            for (k, v) in params {
                if !v.trim().is_empty() {
                    pairs.append_pair(k, v.trim());
                }
            }
        }
        let headers = build_xtream_request_headers(&self.connection);
        let resp = self
            .http
            .get_text(url.as_str(), PortalRequestOptions::with_headers(&headers), cancel)
            .await?;

        if resp.status >= 400 {
            return Err(AppError::portal(format!(
                "Xtream request {} returned HTTP {}",
                redact_url(&resp.final_url),
                resp.status
            )));
        }
        serde_json::from_str(&resp.body).map_err(|e| {
            AppError::portal(format!(
                "Invalid JSON from Xtream {}: {}",
                redact_url(&resp.final_url),
                redact_error(&e.to_string())
            ))
        })
    }

    pub(crate) async fn request_array(
        &self,
        action: XtreamCodeAction,
        category_id: Option<&str>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        let mut params = BTreeMap::new();
        if let Some(cat) = category_id.map(str::trim).filter(|s| !s.is_empty()) {
            params.insert("category_id".to_string(), cat.to_string());
        }
        let val = self.request_action(action, &params, cancel).await?;
        match val {
            Value::Array(items) => Ok(items),
            _ => Err(AppError::portal(format!(
                "Xtream {} did not return a JSON array",
                action.as_str()
            ))),
        }
    }
}
