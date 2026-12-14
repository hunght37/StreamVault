use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use sv_core::{
    assert_redirect_url_allowed, assert_remote_url_allowed, redact_url, AppError,
    HostConnectivityGuard, HostFailureKind, UrlSafetyPolicy,
};
use tokio::sync::Notify;
use url::Url;

const MAX_REDIRECTS: usize = 5;
pub const DEFAULT_PORTAL_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Default)]
pub struct PortalCancelToken {
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
    operation_id: Option<String>,
}

impl PortalCancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_operation_id(operation_id: impl Into<String>) -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            notify: Arc::new(Notify::new()),
            operation_id: Some(operation_id.into()),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn operation_id(&self) -> Option<&str> {
        self.operation_id.as_deref()
    }

    pub fn check(&self) -> Result<(), AppError> {
        if self.is_cancelled() {
            Err(AppError::Cancelled {
                operation_id: self.operation_id.clone(),
            })
        } else {
            Ok(())
        }
    }

    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        self.notify.notified().await;
    }
}

#[derive(Debug, Clone)]
pub struct PortalHttpResponse {
    pub status: u16,
    pub final_url: String,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct PortalHttpBytesResponse {
    pub status: u16,
    pub final_url: String,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

pub struct PortalHttpStream {
    pub status: u16,
    pub final_url: String,
    pub content_type: Option<String>,
    resp: reqwest::Response,
    cancel: Option<PortalCancelToken>,
}

impl PortalHttpStream {
    pub async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, AppError> {
        let chunk_res = match &self.cancel {
            Some(tok) => {
                tokio::select! {
                    biased;
                    _ = tok.cancelled() => {
                        return Err(AppError::Cancelled {
                            operation_id: tok.operation_id.clone(),
                        });
                    }
                    res = self.resp.chunk() => res,
                }
            }
            None => self.resp.chunk().await,
        };
        match chunk_res {
            Ok(Some(bytes)) => Ok(Some(bytes.to_vec())),
            Ok(None) => Ok(None),
            Err(err) => Err(AppError::network(format!(
                "Failed reading response stream from {}: {err}",
                redact_url(&self.final_url)
            ))),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PortalRequestOptions<'a> {
    pub headers: &'a BTreeMap<String, String>,
    pub timeout: Duration,
    pub skip_connection_guard: bool,
    pub policy_override: Option<UrlSafetyPolicy>,
}

impl<'a> PortalRequestOptions<'a> {
    pub fn with_headers(headers: &'a BTreeMap<String, String>) -> Self {
        Self {
            headers,
            timeout: DEFAULT_PORTAL_TIMEOUT,
            skip_connection_guard: false,
            policy_override: None,
        }
    }
}

#[derive(Clone)]
pub struct PortalHttpClient {
    client: reqwest::Client,
    guard: Arc<HostConnectivityGuard>,
    policy: UrlSafetyPolicy,
}

impl PortalHttpClient {
    pub fn new(guard: Arc<HostConnectivityGuard>, policy: UrlSafetyPolicy) -> Result<Self, AppError> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| AppError::internal(format!("Failed to initialize HTTP client: {e}")))?;
        Ok(Self {
            client,
            guard,
            policy,
        })
    }

    pub fn guard(&self) -> &Arc<HostConnectivityGuard> {
        &self.guard
    }

    pub fn policy(&self) -> UrlSafetyPolicy {
        self.policy
    }

    pub async fn get_text(
        &self,
        raw_url: &str,
        options: PortalRequestOptions<'_>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<PortalHttpResponse, AppError> {
        let (resp, current_url) = self.send_get(raw_url, options, cancel).await?;
        let status = resp.status();
        let body_fut = resp.text();
        let body = await_cancellable(body_fut, cancel)
            .await?
            .map_err(|err| {
                AppError::network(format!(
                    "Failed reading response from {}: {err}",
                    redact_url(current_url.as_str())
                ))
            })?;

        Ok(PortalHttpResponse {
            status: status.as_u16(),
            final_url: current_url.to_string(),
            body,
        })
    }

    pub async fn get_bytes(
        &self,
        raw_url: &str,
        options: PortalRequestOptions<'_>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<PortalHttpBytesResponse, AppError> {
        let (resp, current_url) = self.send_get(raw_url, options, cancel).await?;
        let status = resp.status();
        let content_type = extract_content_type(&resp);
        let body_fut = resp.bytes();
        let body = await_cancellable(body_fut, cancel)
            .await?
            .map_err(|err| {
                AppError::network(format!(
                    "Failed reading binary response from {}: {err}",
                    redact_url(current_url.as_str())
                ))
            })?;

        Ok(PortalHttpBytesResponse {
            status: status.as_u16(),
            final_url: current_url.to_string(),
            content_type,
            body: body.to_vec(),
        })
    }

    pub async fn open_stream(
        &self,
        raw_url: &str,
        options: PortalRequestOptions<'_>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<PortalHttpStream, AppError> {
        let (resp, current_url) = self.send_get(raw_url, options, cancel).await?;
        Ok(PortalHttpStream {
            status: resp.status().as_u16(),
            final_url: current_url.to_string(),
            content_type: extract_content_type(&resp),
            resp,
            cancel: cancel.cloned(),
        })
    }

    async fn send_get(
        &self,
        raw_url: &str,
        options: PortalRequestOptions<'_>,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<(reqwest::Response, Url), AppError> {
        if let Some(tok) = cancel {
            tok.check()?;
        }

        let initial_policy = options.policy_override.unwrap_or(self.policy);
        let mut current_url: Url = assert_remote_url_allowed(raw_url, &initial_policy)?;
        let initial_origin = current_url.origin();
        let mut active_policy = initial_policy;

        for _hop in 0..=MAX_REDIRECTS {
            if let Some(tok) = cancel {
                tok.check()?;
            }

            let guard_token = if options.skip_connection_guard {
                None
            } else {
                self.guard.begin_request(current_url.as_str())?
            };

            let same_origin = current_url.origin() == initial_origin;
            let header_map = build_header_map(options.headers, same_origin)?;

            let req = self
                .client
                .get(current_url.as_str())
                .headers(header_map)
                .timeout(options.timeout);

            let send_fut = req.send();
            let resp = match cancel {
                Some(tok) => {
                    tokio::select! {
                        biased;
                        _ = tok.cancelled() => {
                            if let Some(gt) = &guard_token {
                                self.guard.report_inconclusive(gt);
                            }
                            return Err(AppError::Cancelled {
                                operation_id: tok.operation_id.clone(),
                            });
                        }
                        res = send_fut => res,
                    }
                }
                None => send_fut.await,
            };

            let resp = match resp {
                Ok(r) => {
                    if let Some(gt) = &guard_token {
                        self.guard.report_success(gt);
                    }
                    r
                }
                Err(err) => {
                    if let Some(gt) = &guard_token {
                        self.guard.report_failure(gt, classify_reqwest_error(&err));
                    }
                    return Err(AppError::network(format!(
                        "Request to {} failed: {err}",
                        redact_url(current_url.as_str())
                    )));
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

            return Ok((resp, current_url));
        }

        Err(AppError::network(format!(
            "Too many redirects requesting {}",
            redact_url(raw_url)
        )))
    }
}

fn extract_content_type(resp: &reqwest::Response) -> Option<String> {
    resp.headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
}

async fn await_cancellable<F, T>(
    fut: F,
    cancel: Option<&PortalCancelToken>,
) -> Result<T, AppError>
where
    F: std::future::Future<Output = T>,
{
    match cancel {
        Some(tok) => {
            tokio::select! {
                biased;
                _ = tok.cancelled() => Err(AppError::Cancelled {
                    operation_id: tok.operation_id.clone(),
                }),
                res = fut => Ok(res),
            }
        }
        None => Ok(fut.await),
    }
}

fn build_header_map(
    headers: &BTreeMap<String, String>,
    same_origin: bool,
) -> Result<HeaderMap, AppError> {
    let mut map = HeaderMap::new();
    for (k, v) in headers {
        if !same_origin
            && (k.eq_ignore_ascii_case("cookie")
                || k.eq_ignore_ascii_case("authorization")
                || k.eq_ignore_ascii_case("sn"))
        {
            continue;
        }
        let Ok(name) = HeaderName::from_bytes(k.trim().as_bytes()) else {
            continue;
        };
        let cleaned: String = v
            .chars()
            .filter(|&c| {
                let code = c as u32;
                !(code <= 0x1F || code == 0x7F)
            })
            .collect();
        if let Ok(val) = HeaderValue::from_str(cleaned.trim()) {
            map.insert(name, val);
        }
    }
    Ok(map)
}

fn classify_reqwest_error(err: &reqwest::Error) -> HostFailureKind {
    if err.is_timeout() {
        return HostFailureKind::TimedOut;
    }
    if err.is_connect() {
        let msg = err.to_string().to_ascii_lowercase();
        if msg.contains("dns") || msg.contains("resolve") || msg.contains("lookup") {
            return HostFailureKind::DnsError;
        }
        if msg.contains("refused") {
            return HostFailureKind::ConnectRefused;
        }
        if msg.contains("unreachable") {
            return HostFailureKind::Unreachable;
        }
        return HostFailureKind::ConnectRefused;
    }
    if err.is_body() || err.is_decode() || err.is_status() {
        return HostFailureKind::Inconclusive;
    }
    HostFailureKind::Aborted
}
