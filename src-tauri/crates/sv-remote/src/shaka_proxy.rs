use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use sv_core::models::sanitize_http_headers;
use sv_core::redact_error;
use sv_core::url_safety::{
    assert_redirect_url_allowed, assert_remote_url_allowed, UrlSafetyPolicy,
};
use tokio::net::TcpListener;
use tokio::sync::{oneshot, Mutex};
use tokio::task::JoinHandle;
use url::Url;

use crate::error::RemoteError;
use crate::proxy_registry::{
    apply_cors_headers, constant_time_eq, copy_safe_response_headers, generate_hex_token,
    StreamRegistry,
};

const MAX_REDIRECTS: usize = 5;
const UPSTREAM_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

struct ProxyState {
    session_token: String,
    url_policy: UrlSafetyPolicy,
    client: reqwest::Client,
    registry: RwLock<StreamRegistry>,
}

/// Loopback HTTP proxy for Shaka ClearKey / WebView2 media playback.
/// Always binds `127.0.0.1:0` with a cryptographic per-run `session_token`.
pub struct LoopbackProxy {
    addr: SocketAddr,
    state: Arc<ProxyState>,
    shutdown: Mutex<Option<(oneshot::Sender<()>, JoinHandle<()>)>>,
}

#[derive(Debug, Deserialize)]
struct StreamQuery {
    url: Option<String>,
    token: Option<String>,
    sid: Option<String>,
}

impl LoopbackProxy {
    /// Starts the loopback proxy on `127.0.0.1:0` using the strict SSRF policy.
    pub async fn start() -> Result<Self, RemoteError> {
        Self::start_with_policy(UrlSafetyPolicy::strict()).await
    }

    /// Starts the loopback proxy on `127.0.0.1:0` with an explicit `UrlSafetyPolicy`.
    pub async fn start_with_policy(url_policy: UrlSafetyPolicy) -> Result<Self, RemoteError> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(UPSTREAM_CONNECT_TIMEOUT)
            .build()
            .map_err(|err| RemoteError::Server(format!("Failed to build HTTP client: {err}")))?;

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|err| RemoteError::Server(format!("Failed to bind 127.0.0.1:0: {err}")))?;
        let addr = listener
            .local_addr()
            .map_err(|err| RemoteError::Server(format!("Failed to read local_addr: {err}")))?;

        let state = Arc::new(ProxyState {
            session_token: generate_hex_token(32),
            url_policy,
            client,
            registry: RwLock::new(StreamRegistry::default()),
        });

        let app = Router::new()
            .route(
                "/stream",
                get(handle_stream)
                    .head(handle_stream)
                    .options(handle_preflight),
            )
            .with_state(Arc::clone(&state));

        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let handle = tokio::spawn(async move {
            let server = axum::serve(listener, app).with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            });
            let _ = server.await;
        });

        Ok(Self {
            addr,
            state,
            shutdown: Mutex::new(Some((shutdown_tx, handle))),
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    pub fn session_token(&self) -> &str {
        &self.state.session_token
    }

    /// Registers allowlisted headers (`User-Agent`, `Referer`, `Origin`) for `target_url`
    /// and returns a stream-bound ID if headers are non-empty.
    pub fn register_stream_headers(
        &self,
        target_url: &str,
        headers: &BTreeMap<String, String>,
    ) -> Option<String> {
        let sanitized = sanitize_http_headers(headers);
        if sanitized.is_empty() {
            return None;
        }
        let mut guard = match self.state.registry.write() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        Some(guard.register(target_url, sanitized))
    }

    /// Builds a tokenized loopback proxy URL for `target_url` and registers any
    /// sanitized allowlisted headers so they are never placed in query params.
    pub fn build_proxy_url(
        &self,
        target_url: &str,
        headers: &BTreeMap<String, String>,
    ) -> String {
        let sid = self.register_stream_headers(target_url, headers);
        let base = format!("http://127.0.0.1:{}/stream", self.addr.port());
        match Url::parse(&base) {
            Ok(mut parsed) => {
                {
                    let mut pairs = parsed.query_pairs_mut();
                    pairs.append_pair("url", target_url);
                    pairs.append_pair("token", &self.state.session_token);
                    if let Some(stream_id) = sid {
                        pairs.append_pair("sid", &stream_id);
                    }
                }
                parsed.to_string()
            }
            Err(_) => base,
        }
    }

    pub async fn stop(&self) {
        let taken = {
            let mut guard = self.shutdown.lock().await;
            guard.take()
        };
        if let Some((tx, handle)) = taken {
            let _ = tx.send(());
            let _ = handle.await;
        }
    }
}

impl Drop for LoopbackProxy {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.shutdown.try_lock() {
            if let Some((tx, _)) = guard.take() {
                let _ = tx.send(());
            }
        }
    }
}

async fn handle_preflight(req_headers: HeaderMap) -> Response {
    let mut resp = StatusCode::NO_CONTENT.into_response();
    let origin = header_str(&req_headers, "origin");
    apply_cors_headers(resp.headers_mut(), origin.as_deref());
    resp
}

async fn handle_stream(
    State(state): State<Arc<ProxyState>>,
    method: Method,
    Query(query): Query<StreamQuery>,
    req_headers: HeaderMap,
) -> Response {
    let req_origin = header_str(&req_headers, "origin");
    let Some(token) = query.token.as_deref().filter(|t| !t.is_empty()) else {
        return json_error(
            StatusCode::UNAUTHORIZED,
            "Missing proxy session token",
            req_origin.as_deref(),
        );
    };
    if !constant_time_eq(token, &state.session_token) {
        return json_error(
            StatusCode::FORBIDDEN,
            "Invalid proxy session token",
            req_origin.as_deref(),
        );
    }

    let Some(raw_url) = query.url.as_deref().map(str::trim).filter(|u| !u.is_empty()) else {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Missing stream url parameter",
            req_origin.as_deref(),
        );
    };

    let raw_url_owned = raw_url.to_string();
    let policy = state.url_policy;
    let validated = tokio::task::spawn_blocking(move || {
        assert_remote_url_allowed(&raw_url_owned, &policy)
    })
    .await;

    let mut current_url = match validated {
        Ok(Ok(parsed)) => parsed,
        Ok(Err(err)) => {
            return json_error(
                StatusCode::FORBIDDEN,
                &err.to_string(),
                req_origin.as_deref(),
            );
        }
        Err(_) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "URL validation task failed",
                req_origin.as_deref(),
            );
        }
    };

    let registered_headers = {
        let guard = match state.registry.read() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.resolve(query.sid.as_deref(), raw_url)
    };

    let range_header = header_str(&req_headers, "range");
    let if_range_header = header_str(&req_headers, "if-range");
    let req_method = if method == Method::HEAD {
        reqwest::Method::HEAD
    } else {
        reqwest::Method::GET
    };

    let initial_origin = current_url.origin();
    let mut hops = 0usize;
    let upstream_resp = loop {
        let mut builder = state.client.request(req_method.clone(), current_url.clone());
        if current_url.origin() == initial_origin {
            for (name, value) in &registered_headers {
                builder = builder.header(name.as_str(), value.as_str());
            }
        }
        if let Some(range) = &range_header {
            builder = builder.header("Range", range.as_str());
        }
        if let Some(if_range) = &if_range_header {
            builder = builder.header("If-Range", if_range.as_str());
        }

        let resp = match builder.send().await {
            Ok(r) => r,
            Err(err) => {
                let msg = redact_error(&format!("Upstream stream request failed: {err}"));
                return json_error(StatusCode::BAD_GATEWAY, &msg, req_origin.as_deref());
            }
        };

        if resp.status().is_redirection() {
            if hops >= MAX_REDIRECTS {
                return json_error(
                    StatusCode::BAD_GATEWAY,
                    "Too many upstream redirects",
                    req_origin.as_deref(),
                );
            }
            let Some(location) = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .map(ToString::to_string)
            else {
                break resp;
            };
            let prev_url = current_url.clone();
            let redirect_check = tokio::task::spawn_blocking(move || {
                assert_redirect_url_allowed(&prev_url, &location, &policy)
            })
            .await;

            match redirect_check {
                Ok(Ok(next_url)) => {
                    current_url = next_url;
                    hops += 1;
                    continue;
                }
                Ok(Err(err)) => {
                    return json_error(
                        StatusCode::FORBIDDEN,
                        &err.to_string(),
                        req_origin.as_deref(),
                    );
                }
                Err(_) => {
                    return json_error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "Redirect validation task failed",
                        req_origin.as_deref(),
                    );
                }
            }
        }

        break resp;
    };

    let status = StatusCode::from_u16(upstream_resp.status().as_u16())
        .unwrap_or(StatusCode::BAD_GATEWAY);
    let upstream_headers = upstream_resp.headers().clone();
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        Body::from_stream(upstream_resp.bytes_stream())
    };

    let mut response = Response::new(body);
    *response.status_mut() = status;
    copy_safe_response_headers(&upstream_headers, response.headers_mut());
    apply_cors_headers(response.headers_mut(), req_origin.as_deref());
    response
}

fn header_str(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string)
}

fn json_error(status: StatusCode, message: &str, request_origin: Option<&str>) -> Response {
    let mut resp = (status, Json(json!({ "error": message }))).into_response();
    apply_cors_headers(resp.headers_mut(), request_origin);
    resp
}
