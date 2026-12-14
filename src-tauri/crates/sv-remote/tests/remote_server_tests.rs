use axum::http::StatusCode;
use sv_remote::{
    RemoteCommand, RemoteControlServer, RemoteControlStatus, RemoteControlStatusUpdate,
    RemotePortal, MAX_REMOTE_BODY_BYTES,
};
use tokio::sync::broadcast;

fn test_client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("build no-proxy reqwest client")
}

#[tokio::test]
async fn remote_control_server_lifecycle_status_and_commands() {
    let server = RemoteControlServer::new();
    assert!(!server.is_running().await);
    assert!(server.bound_addr().await.is_none());

    let (cmd_tx, mut cmd_rx) = broadcast::channel::<RemoteCommand>(16);
    let port = server.start(0, cmd_tx).await.expect("start remote server");
    assert!(server.is_running().await);
    let bound = server.bound_addr().await.expect("bound addr");
    assert_eq!(bound.ip().to_string(), "0.0.0.0");
    assert_eq!(bound.port(), port);

    let client = test_client();
    let base = format!("http://127.0.0.1:{port}");

    // GET / serves StreamVault mobile UI (clean-room)
    let ui_resp = client.get(format!("{base}/")).send().await.expect("get ui");
    assert_eq!(ui_resp.status(), StatusCode::OK);
    let ui_html = ui_resp.text().await.expect("ui html");
    assert!(ui_html.contains("StreamVault Remote"));
    assert!(!ui_html.to_ascii_lowercase().contains("iptvnator"));

    // Update to live state and read status
    server.update_status(RemoteControlStatusUpdate {
        portal: Some(RemotePortal::Xtream),
        is_live_view: Some(true),
        channel_name: Some("Channel One HD".to_string()),
        channel_number: Some(101),
        epg_title: Some("Evening News".to_string()),
        epg_time_range: Some("20:00 - 21:00".to_string()),
        epg_start: Some("20:00".to_string()),
        epg_end: Some("21:00".to_string()),
        supports_volume: Some(true),
        volume: Some(0.65),
        muted: Some(false),
    });

    let status: RemoteControlStatus = client
        .get(format!("{base}/api/remote-control/status"))
        .send()
        .await
        .expect("get status")
        .json()
        .await
        .expect("parse status");
    assert_eq!(status.portal, RemotePortal::Xtream);
    assert!(status.is_live_view);
    assert_eq!(status.channel_name.as_deref(), Some("Channel One HD"));
    assert_eq!(status.channel_number, Some(101));
    assert_eq!(status.epg_title.as_deref(), Some("Evening News"));
    assert_eq!(status.epg_time_range.as_deref(), Some("20:00 - 21:00"));
    assert!(status.supports_volume);
    assert_eq!(status.volume, Some(0.65));
    assert_eq!(status.muted, Some(false));

    // Leaving live view authoritatively clears stale channel/EPG/volume fields
    server.update_status(RemoteControlStatusUpdate {
        portal: None,
        is_live_view: Some(false),
        channel_name: Some("Stale Should Be Dropped".to_string()),
        channel_number: Some(999),
        epg_title: Some("Stale EPG".to_string()),
        epg_time_range: Some("00:00 - 01:00".to_string()),
        epg_start: Some("00:00".to_string()),
        epg_end: Some("01:00".to_string()),
        supports_volume: Some(true),
        volume: Some(0.99),
        muted: Some(true),
    });

    let cleared: RemoteControlStatus = client
        .get(format!("{base}/api/remote-control/status"))
        .send()
        .await
        .expect("get cleared status")
        .json()
        .await
        .expect("parse cleared status");
    assert_eq!(cleared.portal, RemotePortal::Xtream);
    assert!(!cleared.is_live_view);
    assert!(cleared.channel_name.is_none());
    assert!(cleared.channel_number.is_none());
    assert!(cleared.epg_title.is_none());
    assert!(cleared.epg_time_range.is_none());
    assert!(cleared.epg_start.is_none());
    assert!(cleared.epg_end.is_none());
    assert!(!cleared.supports_volume);
    assert!(cleared.volume.is_none());
    assert!(cleared.muted.is_none());

    // All 6 POST endpoints emit expected RemoteCommand
    let r1 = client
        .post(format!("{base}/api/remote-control/channel/up"))
        .send()
        .await
        .expect("ch up");
    assert_eq!(r1.status(), StatusCode::OK);
    assert_eq!(cmd_rx.recv().await.expect("cmd1"), RemoteCommand::ChannelUp);

    let r2 = client
        .post(format!("{base}/api/remote-control/channel/down"))
        .json(&serde_json::json!({}))
        .send()
        .await
        .expect("ch down");
    assert_eq!(r2.status(), StatusCode::OK);
    assert_eq!(
        cmd_rx.recv().await.expect("cmd2"),
        RemoteCommand::ChannelDown
    );

    let r3 = client
        .post(format!("{base}/api/remote-control/channel/select-number"))
        .json(&serde_json::json!({ "number": 42 }))
        .send()
        .await
        .expect("select number");
    assert_eq!(r3.status(), StatusCode::OK);
    assert_eq!(
        cmd_rx.recv().await.expect("cmd3"),
        RemoteCommand::ChannelSelectNumber { number: 42 }
    );

    let r4 = client
        .post(format!("{base}/api/remote-control/volume/up"))
        .send()
        .await
        .expect("vol up");
    assert_eq!(r4.status(), StatusCode::OK);
    assert_eq!(cmd_rx.recv().await.expect("cmd4"), RemoteCommand::VolumeUp);

    let r5 = client
        .post(format!("{base}/api/remote-control/volume/down"))
        .send()
        .await
        .expect("vol down");
    assert_eq!(r5.status(), StatusCode::OK);
    assert_eq!(
        cmd_rx.recv().await.expect("cmd5"),
        RemoteCommand::VolumeDown
    );

    let r6 = client
        .post(format!("{base}/api/remote-control/volume/toggle-mute"))
        .send()
        .await
        .expect("toggle mute");
    assert_eq!(r6.status(), StatusCode::OK);
    assert_eq!(
        cmd_rx.recv().await.expect("cmd6"),
        RemoteCommand::VolumeToggleMute
    );

    server.stop().await;
    assert!(!server.is_running().await);
    assert!(server.bound_addr().await.is_none());

    // Restart cleanly after stop
    let (cmd_tx2, _cmd_rx2) = broadcast::channel::<RemoteCommand>(4);
    let port2 = server.start(0, cmd_tx2).await.expect("restart server");
    assert!(port2 > 0);
    server.stop().await;
}

#[tokio::test]
async fn remote_control_server_validation_405_and_10kib_limit() {
    let server = RemoteControlServer::new();
    let (cmd_tx, _cmd_rx) = broadcast::channel::<RemoteCommand>(8);
    let port = server.start(0, cmd_tx).await.expect("start server");
    let client = test_client();
    let base = format!("http://127.0.0.1:{port}");

    // Invalid channel number / bad JSON -> 400
    let bad_num = client
        .post(format!("{base}/api/remote-control/channel/select-number"))
        .json(&serde_json::json!({ "number": 0 }))
        .send()
        .await
        .expect("bad num");
    assert_eq!(bad_num.status(), StatusCode::BAD_REQUEST);

    let bad_json = client
        .post(format!("{base}/api/remote-control/channel/select-number"))
        .body("not-json")
        .send()
        .await
        .expect("bad json");
    assert_eq!(bad_json.status(), StatusCode::BAD_REQUEST);

    // Cross-site CSRF header rejected -> 403
    let cross_site = client
        .post(format!("{base}/api/remote-control/volume/up"))
        .header("Sec-Fetch-Site", "cross-site")
        .send()
        .await
        .expect("cross site");
    assert_eq!(cross_site.status(), StatusCode::FORBIDDEN);

    // 405 Method Not Allowed on wrong HTTP methods
    let wrong_status_method = client
        .post(format!("{base}/api/remote-control/status"))
        .send()
        .await
        .expect("post status");
    assert_eq!(wrong_status_method.status(), StatusCode::METHOD_NOT_ALLOWED);

    let wrong_ch_method = client
        .get(format!("{base}/api/remote-control/channel/up"))
        .send()
        .await
        .expect("get ch up");
    assert_eq!(wrong_ch_method.status(), StatusCode::METHOD_NOT_ALLOWED);

    let wrong_select_method = client
        .put(format!("{base}/api/remote-control/channel/select-number"))
        .send()
        .await
        .expect("put select");
    assert_eq!(wrong_select_method.status(), StatusCode::METHOD_NOT_ALLOWED);

    // 404 Not Found on unknown endpoint
    let missing = client
        .get(format!("{base}/api/remote-control/unknown"))
        .send()
        .await
        .expect("missing route");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    // Exact 10 KiB body is accepted
    let exact_limit = client
        .post(format!("{base}/api/remote-control/volume/up"))
        .body(vec![b'a'; MAX_REMOTE_BODY_BYTES])
        .send()
        .await
        .expect("exact limit");
    assert_eq!(exact_limit.status(), StatusCode::OK);

    // > 10 KiB payload -> 413 Payload Too Large
    let oversized = "x".repeat(MAX_REMOTE_BODY_BYTES + 1);
    let too_large = client
        .post(format!("{base}/api/remote-control/channel/select-number"))
        .header("Content-Type", "application/json")
        .body(format!("{{\"number\":1,\"pad\":\"{oversized}\"}}"))
        .send()
        .await
        .expect("oversized body");
    assert_eq!(too_large.status(), StatusCode::PAYLOAD_TOO_LARGE);

    let too_large_simple = client
        .post(format!("{base}/api/remote-control/volume/up"))
        .body(vec![b'a'; MAX_REMOTE_BODY_BYTES + 1])
        .send()
        .await
        .expect("oversized simple");
    assert_eq!(too_large_simple.status(), StatusCode::PAYLOAD_TOO_LARGE);

    server.stop().await;
}
