use std::collections::BTreeMap;

use axum::http::StatusCode;
use sv_remote::{LoopbackProxy, RemoteCommand, RemoteControlServer};
use tokio::sync::broadcast;

fn test_client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("build no-proxy reqwest client")
}

#[tokio::test]
async fn loopback_proxy_blocks_ipv6_mapped_zero_and_metadata_ssrf_targets() {
    let proxy = LoopbackProxy::start().await.expect("start strict proxy");
    let client = test_client();
    let base = format!("http://{}/stream", proxy.addr());
    let token = proxy.session_token();

    for blocked in [
        "http://0.0.0.0:8080/stream.mpd",
        "http://[::ffff:127.0.0.1]:8080/stream.mpd",
        "http://localhost./stream.mpd",
        "http://169.254.169.254/latest/meta-data/",
        "http://[fe80::1]/stream.mpd",
        "ftp://example.com/stream.mpd",
        "javascript:alert(1)",
    ] {
        let mut target = url::Url::parse(&base).unwrap();
        target
            .query_pairs_mut()
            .append_pair("url", blocked)
            .append_pair("token", token);
        let resp = client.get(target.as_str()).send().await.expect("send");
        assert_eq!(
            resp.status(),
            StatusCode::FORBIDDEN,
            "expected 403 SSRF block for {blocked}"
        );
        assert_eq!(
            resp.headers()
                .get("access-control-allow-origin")
                .and_then(|v| v.to_str().ok()),
            Some("http://tauri.localhost"),
            "error responses must retain restricted CORS origin"
        );
    }

    // Header registration strips forbidden/CRLF-injected headers and never places them in URL query.
    let mut dirty_headers = BTreeMap::new();
    dirty_headers.insert("User-Agent".into(), "SV/1.0\r\nX-Injected: evil".into());
    dirty_headers.insert("Cookie".into(), "auth=secret".into());
    dirty_headers.insert("X-Forwarded-For".into(), "127.0.0.1".into());
    let built = proxy.build_proxy_url("https://example.com/manifest.mpd", &dirty_headers);
    assert!(!built.contains("X-Injected"));
    assert!(!built.contains("Cookie"));
    assert!(!built.contains("X-Forwarded-For"));

    proxy.stop().await;
}

#[tokio::test]
async fn remote_control_server_ui_avoids_unsafe_dom_sinks_and_blocks_cross_origin_post() {
    let server = RemoteControlServer::new();
    let (cmd_tx, mut cmd_rx) = broadcast::channel::<RemoteCommand>(8);
    let port = server.start(0, cmd_tx).await.expect("start remote");
    let client = test_client();
    let base = format!("http://127.0.0.1:{port}");

    // Mobile UI must not contain unsafe DOM XSS sinks.
    let ui_html = client
        .get(format!("{base}/"))
        .send()
        .await
        .expect("get ui")
        .text()
        .await
        .expect("ui html");
    assert!(!ui_html.contains("innerHTML"));
    assert!(!ui_html.contains("outerHTML"));
    assert!(!ui_html.contains("document.write"));

    // Cross-origin POST with mismatched Origin header (without Sec-Fetch-Site) must be blocked (CSRF).
    let csrf_resp = client
        .post(format!("{base}/api/remote-control/volume/up"))
        .header("Origin", "https://attacker.example")
        .send()
        .await
        .expect("csrf post");
    assert_eq!(
        csrf_resp.status(),
        StatusCode::FORBIDDEN,
        "mismatched Origin header on state-changing POST must be rejected with 403"
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "rejected CSRF POST must not emit RemoteCommand"
    );

    server.stop().await;
}

#[tokio::test]
async fn loopback_proxy_restricts_cors_origins_and_blocks_cross_origin_redirect_header_leak() {
    use std::sync::{Arc, Mutex};
    use axum::http::HeaderMap;
    use axum::response::{IntoResponse, Response};
    use axum::routing::get;
    use axum::Router;
    use sv_core::UrlSafetyPolicy;
    use tokio::net::TcpListener;
    use tokio::sync::oneshot;

    // Secondary cross-origin server that must NEVER receive any request or registered headers.
    let target_hits = Arc::new(Mutex::new(0usize));
    let target_hits_srv = Arc::clone(&target_hits);
    let target_app = Router::new().route(
        "/secret",
        get(move |_headers: HeaderMap| {
            let hits = Arc::clone(&target_hits_srv);
            async move {
                if let Ok(mut g) = hits.lock() {
                    *g += 1;
                }
                (StatusCode::OK, "leaked")
            }
        }),
    );
    let target_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind target");
    let target_addr = target_listener.local_addr().expect("target addr");
    let (target_tx, target_rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        let _ = axum::serve(target_listener, target_app)
            .with_graceful_shutdown(async {
                let _ = target_rx.await;
            })
            .await;
    });

    // Primary server redirecting cross-origin to target_addr.
    let redir_app = Router::new().route(
        "/redir",
        get(move || async move {
            Response::builder()
                .status(StatusCode::FOUND)
                .header("Location", format!("http://{target_addr}/secret"))
                .body(axum::body::Body::empty())
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }),
    );
    let redir_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind redir");
    let redir_addr = redir_listener.local_addr().expect("redir addr");
    let (redir_tx, redir_rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        let _ = axum::serve(redir_listener, redir_app)
            .with_graceful_shutdown(async {
                let _ = redir_rx.await;
            })
            .await;
    });

    let proxy = LoopbackProxy::start_with_policy(UrlSafetyPolicy::allow_private())
        .await
        .expect("start proxy");
    let client = test_client();
    let base = format!("http://{}/stream", proxy.addr());

    // Allowed local / Tauri origins are reflected; untrusted origins fall back to http://tauri.localhost.
    for (req_origin, expected_acao) in [
        ("http://tauri.localhost", "http://tauri.localhost"),
        ("https://tauri.localhost", "https://tauri.localhost"),
        ("tauri://localhost", "tauri://localhost"),
        ("http://localhost:1420", "http://localhost:1420"),
        ("http://127.0.0.1:1420", "http://127.0.0.1:1420"),
        ("https://evil.example", "http://tauri.localhost"),
        ("http://localhost.evil.example:1420", "http://tauri.localhost"),
        ("http://127.0.0.1:99999", "http://tauri.localhost"),
    ] {
        let resp = client
            .request(reqwest::Method::OPTIONS, &base)
            .header("Origin", req_origin)
            .send()
            .await
            .expect("preflight");
        assert_eq!(resp.status(), StatusCode::NO_CONTENT);
        assert_eq!(
            resp.headers()
                .get("access-control-allow-origin")
                .and_then(|v| v.to_str().ok()),
            Some(expected_acao),
            "unexpected ACAO for Origin={req_origin}"
        );
    }

    let mut headers = BTreeMap::new();
    headers.insert("User-Agent".into(), "SensitiveUA/1.0".into());
    headers.insert("Referer".into(), "https://portal.example/".into());
    headers.insert("Origin".into(), "https://portal.example".into());
    let proxied = proxy.build_proxy_url(&format!("http://{redir_addr}/redir"), &headers);
    let redir_resp = client.get(&proxied).send().await.expect("redir req");
    assert_eq!(redir_resp.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        *target_hits.lock().unwrap(),
        0,
        "cross-origin redirect target must never be hit or receive registered headers"
    );

    let _ = redir_tx.send(());
    let _ = target_tx.send(());
    proxy.stop().await;
}
