use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use sv_core::{AppError, UrlSafetyPolicy};
use sv_remote::{LoopbackProxy, RemoteError};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

fn test_client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("build no-proxy reqwest client")
}

#[derive(Default, Clone)]
struct CapturedUpstream {
    headers: Arc<Mutex<Vec<(String, String)>>>,
}

async fn start_mock_upstream() -> (SocketAddr, CapturedUpstream, oneshot::Sender<()>) {
    let captured = CapturedUpstream::default();
    let cap_clone = captured.clone();

    let app = Router::new()
        .route(
            "/media/segment.mp4",
            get(move |req_headers: HeaderMap| {
                let cap = cap_clone.clone();
                async move {
                    let mut pairs = Vec::new();
                    for (k, v) in &req_headers {
                        if let Ok(val) = v.to_str() {
                            pairs.push((k.as_str().to_ascii_lowercase(), val.to_string()));
                        }
                    }
                    if let Ok(mut guard) = cap.headers.lock() {
                        *guard = pairs;
                    }

                    let full_body = b"0123456789ABCDEF";
                    if let Some(range) = req_headers.get("range").and_then(|v| v.to_str().ok()) {
                        if range == "bytes=4-9" {
                            let slice = &full_body[4..=9];
                            return Response::builder()
                                .status(StatusCode::PARTIAL_CONTENT)
                                .header("Content-Type", "video/mp4")
                                .header("Content-Range", "bytes 4-9/16")
                                .header("Accept-Ranges", "bytes")
                                .header("Content-Length", slice.len().to_string())
                                .body(Body::from(slice.to_vec()))
                                .unwrap_or_else(|_| {
                                    StatusCode::INTERNAL_SERVER_ERROR.into_response()
                                });
                        }
                    }

                    Response::builder()
                        .status(StatusCode::OK)
                        .header("Content-Type", "video/mp4")
                        .header("Accept-Ranges", "bytes")
                        .header("Content-Length", full_body.len().to_string())
                        .body(Body::from(full_body.to_vec()))
                        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
                }
            }),
        )
        .route(
            "/redirect-same-origin",
            get(|| async {
                Response::builder()
                    .status(StatusCode::FOUND)
                    .header("Location", "/media/segment.mp4")
                    .body(Body::empty())
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
            }),
        )
        .route(
            "/redirect-cross-origin",
            get(|| async {
                Response::builder()
                    .status(StatusCode::FOUND)
                    .header("Location", "http://127.0.0.1:9/secret")
                    .body(Body::empty())
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock upstream");
    let addr = listener.local_addr().expect("mock local addr");
    let (tx, rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await;
    });
    (addr, captured, tx)
}

#[tokio::test]
async fn loopback_proxy_enforces_token_and_ssrf_policy() {
    let proxy = LoopbackProxy::start().await.expect("start strict proxy");
    assert_eq!(proxy.addr().ip().to_string(), "127.0.0.1");
    assert_eq!(proxy.session_token().len(), 64);

    let client = test_client();
    let base = format!("http://{}/stream", proxy.addr());

    let resp = client
        .get(format!("{base}?url=https://example.com/live.mpd"))
        .send()
        .await
        .expect("missing token req");
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let resp = client
        .get(format!(
            "{base}?url=https://example.com/live.mpd&token=deadbeef"
        ))
        .send()
        .await
        .expect("bad token req");
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    let resp = client
        .get(format!("{base}?token={}", proxy.session_token()))
        .send()
        .await
        .expect("missing url req");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    for blocked in [
        "file:///C:/Windows/win.ini",
        "http://192.168.1.10/stream.mpd",
        "http://127.0.0.1:9999/stream.mpd",
    ] {
        let resp = client
            .get(format!(
                "{base}?url={blocked}&token={}",
                proxy.session_token()
            ))
            .send()
            .await
            .expect("blocked url req");
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "expected 403 for {blocked}");
    }

    let resp = client
        .request(reqwest::Method::OPTIONS, &base)
        .send()
        .await
        .expect("options preflight");
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        resp.headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("http://tauri.localhost")
    );
    assert_eq!(
        resp.headers()
            .get("access-control-allow-headers")
            .and_then(|v| v.to_str().ok()),
        Some("Range, Content-Type")
    );

    let allowed_origin_resp = client
        .request(reqwest::Method::OPTIONS, &base)
        .header("Origin", "http://127.0.0.1:1420")
        .send()
        .await
        .expect("options preflight with allowed origin");
    assert_eq!(allowed_origin_resp.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        allowed_origin_resp
            .headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("http://127.0.0.1:1420")
    );

    proxy.stop().await;
}

#[tokio::test]
async fn loopback_proxy_forwards_headers_range_redirects_and_cors() {
    let (upstream_addr, captured, upstream_shutdown) = start_mock_upstream().await;
    let proxy = LoopbackProxy::start_with_policy(UrlSafetyPolicy::allow_private())
        .await
        .expect("start proxy");

    let target_url = format!("http://{upstream_addr}/media/segment.mp4?part=1");
    let mut headers = BTreeMap::new();
    headers.insert(
        "user-agent".to_string(),
        "StreamVaultTest/1.0\r\nX-Injected: bad".to_string(),
    );
    headers.insert("Referer".to_string(), "https://portal.example/".to_string());
    headers.insert("Origin".to_string(), "https://portal.example".to_string());
    headers.insert("Cookie".to_string(), "session=secret".to_string());
    headers.insert("Authorization".to_string(), "Bearer secret".to_string());

    let proxied = proxy.build_proxy_url(&target_url, &headers);
    assert!(proxied.starts_with(&format!("http://127.0.0.1:{}/stream?", proxy.port())));
    assert!(!proxied.contains("StreamVaultTest"));
    assert!(!proxied.contains("Cookie"));

    let client = test_client();
    let resp = client
        .get(&proxied)
        .header("Range", "bytes=4-9")
        .send()
        .await
        .expect("proxied request");

    assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        resp.headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("http://tauri.localhost")
    );
    assert_eq!(
        resp.headers()
            .get("access-control-allow-methods")
            .and_then(|v| v.to_str().ok()),
        Some("GET, HEAD, OPTIONS")
    );
    assert_eq!(
        resp.headers()
            .get("access-control-allow-headers")
            .and_then(|v| v.to_str().ok()),
        Some("Range, Content-Type")
    );
    assert_eq!(
        resp.headers()
            .get("access-control-expose-headers")
            .and_then(|v| v.to_str().ok()),
        Some("Content-Length, Content-Range, Accept-Ranges")
    );
    assert_eq!(
        resp.headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok()),
        Some("bytes 4-9/16")
    );

    let body = resp.bytes().await.expect("read body");
    assert_eq!(body.as_ref(), b"456789");

    let seen = captured.headers.lock().expect("lock captured").clone();
    assert!(seen
        .iter()
        .any(|(k, v)| k == "user-agent" && v == "StreamVaultTest/1.0X-Injected: bad"));
    assert!(seen
        .iter()
        .any(|(k, v)| k == "referer" && v == "https://portal.example/"));
    assert!(seen
        .iter()
        .any(|(k, v)| k == "origin" && v == "https://portal.example"));
    assert!(seen.iter().any(|(k, v)| k == "range" && v == "bytes=4-9"));
    assert!(!seen.iter().any(|(k, _)| k == "cookie"));
    assert!(!seen.iter().any(|(k, _)| k == "authorization"));

    // HEAD returns headers + empty body
    let head_resp = client.head(&proxied).send().await.expect("head req");
    assert_eq!(head_resp.status(), StatusCode::OK);
    assert!(head_resp.bytes().await.expect("head body").is_empty());

    // Same-origin redirect succeeds
    let same_redir = proxy.build_proxy_url(
        &format!("http://{upstream_addr}/redirect-same-origin"),
        &BTreeMap::new(),
    );
    let redir_resp = client.get(&same_redir).send().await.expect("same redir");
    assert_eq!(redir_resp.status(), StatusCode::OK);
    assert_eq!(redir_resp.bytes().await.expect("redir body").as_ref(), b"0123456789ABCDEF");

    // Cross-origin redirect into loopback/private IP is blocked by assert_redirect_url_allowed
    let cross_redir = proxy.build_proxy_url(
        &format!("http://{upstream_addr}/redirect-cross-origin"),
        &BTreeMap::new(),
    );
    let cross_resp = client.get(&cross_redir).send().await.expect("cross redir");
    assert_eq!(cross_resp.status(), StatusCode::FORBIDDEN);

    // sid cannot be replayed against a different target URL
    let parsed = url::Url::parse(&proxied).expect("parse proxied");
    let sid = parsed
        .query_pairs()
        .find(|(k, _)| k == "sid")
        .map(|(_, v)| v.to_string())
        .expect("sid present");
    let forged_target = format!("http://{upstream_addr}/media/segment.mp4?part=2");
    let mut forged_url =
        url::Url::parse(&format!("http://127.0.0.1:{}/stream", proxy.port())).expect("base");
    forged_url
        .query_pairs_mut()
        .append_pair("url", &forged_target)
        .append_pair("token", proxy.session_token())
        .append_pair("sid", &sid);
    let resp2 = client
        .get(forged_url.as_str())
        .send()
        .await
        .expect("forged sid req");
    assert_eq!(resp2.status(), StatusCode::OK);
    let seen2 = captured.headers.lock().expect("lock captured").clone();
    assert!(!seen2.iter().any(|(k, _)| k == "referer"));
    assert!(!seen2.iter().any(|(k, _)| k == "origin"));

    let _ = upstream_shutdown.send(());
    proxy.stop().await;
}

#[test]
fn remote_error_redacts_secrets_when_converted_to_app_error() {
    let err = RemoteError::Upstream(
        "failed fetching https://user:secretpass@portal.example/live.mpd?token=abc123".to_string(),
    );
    let app_err: AppError = err.into();
    let msg = app_err.to_string();
    assert!(!msg.contains("secretpass"));
    assert!(!msg.contains("abc123"));
}
