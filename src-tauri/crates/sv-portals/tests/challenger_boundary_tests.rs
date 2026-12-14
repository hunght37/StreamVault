use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::RawQuery;
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use sv_core::{AppError, HostConnectivityGuard, UrlSafetyPolicy};
use sv_db::DbHandle;
use sv_portals::{
    PortalHttpClient, StalkerClient, StalkerConfig, StalkerIdentity, XtreamClient, XtreamConnection,
};
use tokio::net::TcpListener;

#[tokio::test]
async fn stalker_request_retry_after_reauth_checks_js_error_envelope() {
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_cl = Arc::clone(&calls);

    let handler = move |RawQuery(raw): RawQuery| {
        let calls = Arc::clone(&calls_cl);
        async move {
            let q: BTreeMap<String, String> = raw
                .map(|s| url::form_urlencoded::parse(s.as_bytes()).into_owned().collect())
                .unwrap_or_default();
            let action = q.get("action").map(String::as_str).unwrap_or("");
            match action {
                "handshake" => Json(json!({"js": {"token": "fresh_tok", "not_valid": 0}})).into_response(),
                "get_profile" => Json(json!({"js": {"status": 0, "watchdog_timeout": 120}})).into_response(),
                "get_genres" => {
                    if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                        (StatusCode::OK, "Authorization failed.").into_response()
                    } else {
                        Json(json!({"js": {"error": "Blocked by portal"}})).into_response()
                    }
                }
                _ => Json(json!({"js": []})).into_response(),
            }
        }
    };

    let app = Router::new().route("/portal.php", get(handler));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let http = PortalHttpClient::new(
        Arc::new(HostConnectivityGuard::new()),
        UrlSafetyPolicy::allow_private(),
    )
    .expect("http");
    let client = StalkerClient::new(
        StalkerConfig {
            portal_url: format!("http://{addr}/portal.php"),
            mac_address: "00:1A:79:11:22:33".into(),
            username: None,
            password: None,
            identity: StalkerIdentity::default(),
            is_full_portal: Some(true),
            token: Some("expired_tok".into()),
            session_identity: None,
            watchdog_timeout: None,
            timeslot: None,
            user_agent: None,
            origin: None,
            referrer: None,
        },
        http,
    );

    let mut params = BTreeMap::new();
    params.insert("type".into(), "itv".into());
    params.insert("action".into(), "get_genres".into());

    let res = client.request(&params, None).await;
    assert!(
        matches!(res, Err(AppError::Portal { .. })),
        "expected Portal error for js.error after re-auth retry, got {res:?}"
    );
}

struct TempDb(PathBuf);
impl TempDb {
    fn new(name: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Self(std::env::temp_dir().join(format!(
            "sv_portals_challenger_{name}_{nanos}_{}.db",
            std::process::id()
        )))
    }
}
impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
        let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
    }
}

#[tokio::test]
async fn xtream_fetch_full_epg_handles_binary_gzip_without_content_encoding_header() {
    // Gzipped XMLTV: 1 channel ("ch.gz") + 1 programme ("GZ Show")
    const GZ_XMLTV: &[u8] = &[
        0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x55, 0x8e, 0xbb, 0x0e, 0xc2,
        0x30, 0x0c, 0x45, 0x7f, 0x25, 0xf2, 0x8a, 0xda, 0xf4, 0x21, 0x10, 0x83, 0x93, 0x6e, 0xb0,
        0xb1, 0x00, 0x0b, 0x5b, 0xd4, 0x46, 0x6d, 0xa4, 0x3c, 0xaa, 0x24, 0x6a, 0x81, 0xaf, 0x27,
        0x40, 0xc5, 0xc3, 0x83, 0x65, 0xfb, 0xc8, 0xf7, 0x5e, 0x6c, 0xae, 0x46, 0x93, 0x49, 0xfa,
        0xa0, 0x9c, 0x65, 0x50, 0xe6, 0x05, 0x10, 0x69, 0x5b, 0xd7, 0x29, 0xdb, 0x33, 0x38, 0x9f,
        0x76, 0xd9, 0x16, 0x1a, 0x8e, 0x71, 0xe2, 0xd8, 0x0e, 0xc2, 0x5a, 0xa9, 0x89, 0xea, 0x18,
        0xb4, 0x43, 0xde, 0xdf, 0x81, 0x63, 0xa7, 0xc2, 0xa8, 0xc5, 0x2d, 0xb3, 0xc2, 0x48, 0xbe,
        0xbf, 0x90, 0x83, 0x9c, 0x03, 0xd2, 0xbf, 0x2b, 0xd2, 0xe5, 0x91, 0xe3, 0xe8, 0x5d, 0xef,
        0x85, 0x31, 0x92, 0x84, 0x28, 0x7c, 0x64, 0x50, 0x15, 0xd5, 0xa6, 0xa8, 0xcb, 0x75, 0x59,
        0x15, 0xa9, 0xc8, 0xea, 0xd9, 0x21, 0x41, 0x37, 0xfe, 0xb0, 0xfa, 0x97, 0x2d, 0x5a, 0xdf,
        0x04, 0x51, 0x45, 0xfd, 0xb2, 0x3e, 0x0e, 0x6e, 0x46, 0xfa, 0x5e, 0x91, 0x7e, 0xac, 0xd2,
        0x9c, 0xc2, 0x3f, 0x00, 0x9f, 0x4a, 0xf9, 0x02, 0xe7, 0x00, 0x00, 0x00,
    ];

    let app = Router::new().route(
        "/xmltv.php",
        get(|| async {
            // Serve raw gzip bytes with application/octet-stream and NO Content-Encoding header
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/octet-stream")],
                GZ_XMLTV,
            )
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let tmp = TempDb::new("xtream_gz_epg");
    let db = DbHandle::open(&tmp.0).expect("open db");
    let http = PortalHttpClient::new(
        Arc::new(HostConnectivityGuard::new()),
        UrlSafetyPolicy::allow_private(),
    )
    .expect("http");
    let client = XtreamClient::new(
        XtreamConnection {
            server_url: format!("http://{addr}"),
            username: "u".into(),
            password: "p".into(),
            ..Default::default()
        },
        http,
    );

    let stats = client
        .fetch_full_epg(&db, "xtream://gz-test", None)
        .await
        .expect("fetch_full_epg must stream binary gzip XMLTV without Content-Encoding");
    assert_eq!(stats.total_channels, 1);
    assert_eq!(stats.total_programs, 1);

    let programs = db
        .get_epg_programs("ch.gz".into(), None, None, 10)
        .await
        .expect("read stored epg");
    assert_eq!(programs.len(), 1);
    assert_eq!(programs[0].title, "GZ Show");

    db.drain_and_shutdown(Duration::from_secs(2))
        .await
        .unwrap();
}
