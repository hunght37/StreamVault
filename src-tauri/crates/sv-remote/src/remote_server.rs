use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, RwLock};

use axum::body::{to_bytes, Body};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::{broadcast, oneshot, Mutex};
use tokio::task::JoinHandle;
use url::{Host, Url};

use crate::error::RemoteError;
use crate::remote_types::{RemoteCommand, RemoteControlStatus, RemoteControlStatusUpdate};

pub const MAX_REMOTE_BODY_BYTES: usize = 10 * 1024;
const REMOTE_UI_HTML: &str = include_str!("remote_ui.html");

struct RunningListener {
    bound_addr: SocketAddr,
    shutdown_tx: oneshot::Sender<()>,
    handle: JoinHandle<()>,
}

struct ServerState {
    status: Arc<RwLock<RemoteControlStatus>>,
    command_tx: broadcast::Sender<RemoteCommand>,
    bound_port: u16,
}

/// LAN remote control HTTP server.
/// Remains unbound until `start(port, command_tx)` is called.
pub struct RemoteControlServer {
    status: Arc<RwLock<RemoteControlStatus>>,
    running: Mutex<Option<RunningListener>>,
}

#[derive(Debug, Deserialize)]
struct SelectNumberPayload {
    number: u32,
}

impl Default for RemoteControlServer {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteControlServer {
    pub fn new() -> Self {
        Self {
            status: Arc::new(RwLock::new(RemoteControlStatus::default())),
            running: Mutex::new(None),
        }
    }

    pub fn get_status(&self) -> RemoteControlStatus {
        match self.status.read() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    pub fn update_status(&self, update: RemoteControlStatusUpdate) -> RemoteControlStatus {
        let mut guard = match self.status.write() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.apply_update(update);
        guard.clone()
    }

    /// Starts the LAN HTTP server on `0.0.0.0:<port>`, emitting `RemoteCommand`s over `command_tx`.
    /// Returns the actual bound TCP port (useful when `port == 0` in tests).
    pub async fn start(
        &self,
        port: u16,
        command_tx: broadcast::Sender<RemoteCommand>,
    ) -> Result<u16, RemoteError> {
        self.stop().await;

        let bind_addr = SocketAddr::from(([0, 0, 0, 0], port));
        let listener = TcpListener::bind(bind_addr).await.map_err(|err| {
            RemoteError::Server(format!("Failed to bind remote server on {bind_addr}: {err}"))
        })?;
        let bound_addr = listener.local_addr().map_err(|err| {
            RemoteError::Server(format!("Failed to read remote server address: {err}"))
        })?;

        let state = Arc::new(ServerState {
            status: Arc::clone(&self.status),
            command_tx,
            bound_port: bound_addr.port(),
        });

        let app = build_router(state);
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let handle = tokio::spawn(async move {
            let server = axum::serve(listener, app).with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            });
            let _ = server.await;
        });

        let mut guard = self.running.lock().await;
        *guard = Some(RunningListener {
            bound_addr,
            shutdown_tx,
            handle,
        });
        Ok(bound_addr.port())
    }

    pub async fn stop(&self) {
        let taken = {
            let mut guard = self.running.lock().await;
            guard.take()
        };
        if let Some(listener) = taken {
            let _ = listener.shutdown_tx.send(());
            let _ = listener.handle.await;
        }
    }

    pub async fn bound_addr(&self) -> Option<SocketAddr> {
        let guard = self.running.lock().await;
        guard.as_ref().map(|r| r.bound_addr)
    }

    pub async fn is_running(&self) -> bool {
        let guard = self.running.lock().await;
        guard.is_some()
    }
}

impl Drop for RemoteControlServer {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.running.try_lock() {
            if let Some(listener) = guard.take() {
                let _ = listener.shutdown_tx.send(());
            }
        }
    }
}

fn build_router(state: Arc<ServerState>) -> Router {
    Router::new()
        .route("/", get(handle_ui))
        .route("/api/remote-control/status", get(handle_status))
        .route("/api/remote-control/channel/up", post(handle_channel_up))
        .route(
            "/api/remote-control/channel/down",
            post(handle_channel_down),
        )
        .route(
            "/api/remote-control/channel/select-number",
            post(handle_select_number),
        )
        .route("/api/remote-control/volume/up", post(handle_volume_up))
        .route("/api/remote-control/volume/down", post(handle_volume_down))
        .route(
            "/api/remote-control/volume/toggle-mute",
            post(handle_toggle_mute),
        )
        .route_layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            csrf_middleware,
        ))
        .method_not_allowed_fallback(handle_method_not_allowed)
        .fallback(handle_not_found)
        .with_state(state)
}

async fn csrf_middleware(
    State(state): State<Arc<ServerState>>,
    req: Request,
    next: Next,
) -> Response {
    if matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::DELETE | Method::PATCH
    ) && is_cross_site_or_cross_origin(req.headers(), state.bound_port)
    {
        return json_error(StatusCode::FORBIDDEN, "Cross-site remote request denied");
    }
    next.run(req).await
}

async fn handle_ui() -> Html<&'static str> {
    Html(REMOTE_UI_HTML)
}

async fn handle_status(State(state): State<Arc<ServerState>>) -> Response {
    let snapshot = match state.status.read() {
        Ok(guard) => guard.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };
    (StatusCode::OK, Json(snapshot)).into_response()
}

async fn handle_channel_up(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    handle_simple_command(state, headers, body, RemoteCommand::ChannelUp).await
}

async fn handle_channel_down(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    handle_simple_command(state, headers, body, RemoteCommand::ChannelDown).await
}

async fn handle_volume_up(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    handle_simple_command(state, headers, body, RemoteCommand::VolumeUp).await
}

async fn handle_volume_down(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    handle_simple_command(state, headers, body, RemoteCommand::VolumeDown).await
}

async fn handle_toggle_mute(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    handle_simple_command(state, headers, body, RemoteCommand::VolumeToggleMute).await
}

async fn handle_select_number(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if is_cross_site_or_cross_origin(&headers, state.bound_port) {
        return json_error(StatusCode::FORBIDDEN, "Cross-site remote request denied");
    }
    let bytes = match read_capped_body(&headers, body).await {
        Ok(b) => b,
        Err(resp) => return resp,
    };
    let parsed: SelectNumberPayload = match serde_json::from_slice(&bytes) {
        Ok(p) => p,
        Err(_) => return json_error(StatusCode::BAD_REQUEST, "Invalid JSON payload"),
    };
    if parsed.number < 1 {
        return json_error(StatusCode::BAD_REQUEST, "Invalid channel number");
    }

    let _ = state
        .command_tx
        .send(RemoteCommand::ChannelSelectNumber {
            number: parsed.number,
        });
    (StatusCode::OK, Json(json!({ "success": true }))).into_response()
}

async fn handle_simple_command(
    state: Arc<ServerState>,
    headers: HeaderMap,
    body: Body,
    command: RemoteCommand,
) -> Response {
    if is_cross_site_or_cross_origin(&headers, state.bound_port) {
        return json_error(StatusCode::FORBIDDEN, "Cross-site remote request denied");
    }
    if let Err(resp) = read_capped_body(&headers, body).await {
        return resp;
    }
    let _ = state.command_tx.send(command);
    (StatusCode::OK, Json(json!({ "success": true }))).into_response()
}

async fn read_capped_body(headers: &HeaderMap, body: Body) -> Result<Vec<u8>, Response> {
    if let Some(len) = headers
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<usize>().ok())
    {
        if len > MAX_REMOTE_BODY_BYTES {
            return Err(json_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Payload too large",
            ));
        }
    }

    match to_bytes(body, MAX_REMOTE_BODY_BYTES).await {
        Ok(bytes) => Ok(bytes.to_vec()),
        Err(_) => Err(json_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Payload too large",
        )),
    }
}

fn is_cross_site_or_cross_origin(headers: &HeaderMap, bound_port: u16) -> bool {
    if headers
        .get("sec-fetch-site")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("cross-site"))
    {
        return true;
    }

    let Some(origin_header) = headers.get("origin") else {
        return false;
    };
    let Ok(origin_raw) = origin_header.to_str() else {
        return true;
    };
    let host_raw = headers.get("host").and_then(|v| v.to_str().ok());
    !is_allowed_same_origin(origin_raw, host_raw, bound_port)
}

fn is_allowed_same_origin(origin_raw: &str, host_raw: Option<&str>, bound_port: u16) -> bool {
    let trimmed = origin_raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
        return false;
    }
    let Ok(origin) = Url::parse(trimmed) else {
        return false;
    };
    if origin.scheme() != "http"
        || !origin.username().is_empty()
        || origin.password().is_some()
        || (origin.path() != "/" && !origin.path().is_empty())
        || origin.query().is_some()
        || origin.fragment().is_some()
    {
        return false;
    }
    let Some(origin_host) = origin.host_str() else {
        return false;
    };
    let Some(origin_port) = origin.port_or_known_default() else {
        return false;
    };

    if let Some(host_str) = host_raw.map(str::trim).filter(|s| !s.is_empty()) {
        let Ok(host_url) = Url::parse(&format!("http://{host_str}")) else {
            return false;
        };
        if !host_url.username().is_empty()
            || host_url.password().is_some()
            || (host_url.path() != "/" && !host_url.path().is_empty())
        {
            return false;
        }
        let Some(host_host) = host_url.host_str() else {
            return false;
        };
        let host_port = host_url.port().unwrap_or(80);
        return origin_host.eq_ignore_ascii_case(host_host) && origin_port == host_port;
    }

    origin_port == bound_port && is_loopback_or_lan_url_host(&origin)
}

fn is_loopback_or_lan_url_host(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => {
            let ip_addr = IpAddr::V4(ip);
            ip_addr.is_loopback() || ip.is_private() || ip.is_link_local()
        }
        Some(Host::Ipv6(ip)) => {
            let ip_addr = IpAddr::V6(ip);
            ip_addr.is_loopback()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
        }
        None => false,
    }
}

async fn handle_method_not_allowed() -> Response {
    json_error(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed")
}

async fn handle_not_found() -> Response {
    json_error(StatusCode::NOT_FOUND, "Endpoint not found")
}

fn json_error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}
