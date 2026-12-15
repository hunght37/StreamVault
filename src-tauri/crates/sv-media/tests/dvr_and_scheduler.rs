use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::Utc;
use sv_core::{
    AppError, ChannelDrm, DvrRecorderKind, DvrSource, MediaToolError, MediaToolKind,
    RecordingItem, RecordingSourceType, RecordingStatus, UrlSafetyPolicy,
};
use sv_db::DbHandle;
use sv_media::dvr_capture::execute_capture;
use sv_media::{
    build_ffmpeg_dvr_args, build_n_m3u8dl_live_args, is_pid_alive,
    recover_stale_recordings_on_startup, resolve_media_tool, run_ffmpeg_capture,
    run_ffmpeg_capture_with_policy, stop_ffmpeg_gracefully, DvrFfmpegRequest, DvrManager,
    DvrNM3u8dlRequest, DvrScheduleRequest, DvrScheduler, MediaToolSettings, TransferCancelSignal,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sv_media_dvr_{label}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn dvr_ffmpeg_and_n_m3u8dl_arg_builders() {
    let mut headers = BTreeMap::new();
    headers.insert("User-Agent".into(), "MAG250/1.0".into());
    headers.insert("Referer".into(), "https://portal.example/".into());
    let mut keys = BTreeMap::new();
    keys.insert("00112233445566778899aabbccddeeff".into(), "aabbccddeeff00112233445566778899".into());

    let http_args = build_ffmpeg_dvr_args(&DvrFfmpegRequest {
        url: "https://stream.example/live/1.ts".into(),
        headers: Some(headers.clone()),
        drm: Some(ChannelDrm {
            license_type: "clearkey".into(),
            supported: true,
            clear_keys: Some(keys.clone()),
        }),
        output_path: None,
    })
    .expect("http ffmpeg args");

    assert!(http_args.windows(2).any(|w| w == ["-rw_timeout", "30000000"]));
    assert!(http_args.windows(2).any(|w| w == ["-user_agent", "MAG250/1.0"]));
    assert!(http_args
        .windows(2)
        .any(|w| w == ["-headers", "Referer: https://portal.example/\r\n"]));
    assert!(http_args
        .windows(2)
        .any(|w| w == ["-cenc_decryption_key", "aabbccddeeff00112233445566778899"]));
    assert!(http_args.windows(2).any(|w| w == ["-f", "mpegts"]));
    assert_eq!(http_args.last().map(String::as_str), Some("pipe:1"));

    let rtsp_args = build_ffmpeg_dvr_args(&DvrFfmpegRequest {
        url: "rtsp://cam.example:554/stream".into(),
        headers: None,
        drm: None,
        output_path: Some(PathBuf::from("C:\\DVR\\out.ts")),
    })
    .expect("rtsp ffmpeg args");
    assert!(rtsp_args.windows(2).any(|w| w == ["-rtsp_transport", "tcp"]));
    assert_eq!(rtsp_args.last().map(String::as_str), Some("C:\\DVR\\out.ts"));

    let live_args = build_n_m3u8dl_live_args(&DvrNM3u8dlRequest {
        url: "https://stream.example/live/index.m3u8".into(),
        save_dir: PathBuf::from("C:\\DVR"),
        tmp_dir: PathBuf::from("C:\\DVR\\.tmp"),
        save_name: "News".into(),
        ffmpeg_path: None,
        headers: Some(headers),
        drm: None,
        url_policy: UrlSafetyPolicy::strict(),
    })
    .expect("live n_m3u8dl args");
    assert!(live_args.contains(&"--live-real-time-merge".to_string()));
    assert!(live_args.windows(2).any(|w| w == ["--live-keep-segments", "false"]));
}

#[tokio::test]
async fn graceful_stdin_q_stop_and_optional_real_ffmpeg_capture() {
    // 1. Deterministic stdin `q\n` graceful stop test using a lightweight child reading stdin
    let mut cmd = tokio::process::Command::new("cmd");
    cmd.args(["/C", "set /p line= && exit 0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(sv_core::CREATE_NO_WINDOW);

    let mut child = cmd.spawn().expect("spawn helper");
    let stdin = child.stdin.take();
    let status = stop_ffmpeg_gracefully(&mut child, stdin, Duration::from_millis(1500))
        .await
        .expect("graceful stop")
        .expect("exit status");
    assert!(status.success());

    // 2. If real ffmpeg.exe is present on PATH, verify lavfi capture stops gracefully via q\n
    if let Ok(ffmpeg) = resolve_media_tool(MediaToolKind::Ffmpeg, None, None) {
        let root = temp_dir("real_ffmpeg");
        let out_file = root.join("probe.ts");
        let cancel = TransferCancelSignal::new();
        let cancel_clone = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(450)).await;
            cancel_clone.cancel();
        });

        let mut std_cmd = std::process::Command::new(&ffmpeg);
        std_cmd
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=64x64:r=10:d=10",
                "-f",
                "mpegts",
                "pipe:1",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        sv_core::configure_no_window(&mut std_cmd);
        let mut ff_child = tokio::process::Command::from(std_cmd).spawn().unwrap();
        let ff_in = ff_child.stdin.take();
        tokio::time::sleep(Duration::from_millis(250)).await;
        let ff_status = stop_ffmpeg_gracefully(&mut ff_child, ff_in, Duration::from_millis(1500))
            .await
            .unwrap();
        assert!(ff_status.is_some());

        // Also validate build_args rejects bad schemes before spawning
        let bad = run_ffmpeg_capture(
            &ffmpeg,
            &DvrFfmpegRequest {
                url: "file:///C:/secret.ts".into(),
                headers: None,
                drm: None,
                output_path: None,
            },
            &out_file,
            &cancel,
            None,
            None,
        )
        .await;
        assert!(bad.is_err());
        let _ = fs::remove_dir_all(root);
    }
}

#[tokio::test]
async fn startup_dead_pid_recovery_marks_stale_recordings_interrupted() {
    let root = temp_dir("dvr_recovery");
    let db = DbHandle::open(root.join("sv.db")).expect("open db");
    let current_pid = std::process::id();
    assert!(is_pid_alive(current_pid));
    assert!(!is_pid_alive(999_999_999));

    let root_for_rows = root.clone();
    let make_row = move |owner_pid: Option<u32>, name: &str| RecordingItem {
        id: 0,
        session_id: None,
        owner_pid,
        status: RecordingStatus::Recording,
        recorder_kind: DvrRecorderKind::DvrManual,
        file_path: Some(root_for_rows.join(format!("{name}.ts")).to_string_lossy().into_owned()),
        file_size_bytes: 0,
        channel_name: name.into(),
        channel_logo_url: None,
        playlist_id: None,
        playlist_name: None,
        source_type: Some(RecordingSourceType::M3u),
        epg_channel_id: None,
        program_title: None,
        program_description: None,
        program_start: None,
        program_stop: None,
        programs_json: None,
        error_message: None,
        started_at: Some(Utc::now().to_rfc3339()),
        ended_at: None,
        stream_url: Some("https://stream.example/live.ts".into()),
        request_headers: None,
        dvr_source_json: None,
        scheduled_start: None,
        scheduled_stop: None,
        recording_directory: None,
        source_item_key: None,
        created_at: String::new(),
        updated_at: String::new(),
    };

    let (dead_id, none_id, live_id) = db
        .write("seed-recordings", move |conn, _| {
            let dead = sv_db::repos::recordings::create_recording(conn, &make_row(Some(999_999_999), "dead"))?;
            let none = sv_db::repos::recordings::create_recording(conn, &make_row(None, "none"))?;
            let live = sv_db::repos::recordings::create_recording(conn, &make_row(Some(current_pid), "live"))?;
            Ok((dead, none, live))
        })
        .await
        .unwrap();

    let recovered = recover_stale_recordings_on_startup(&db)
        .await
        .expect("recover stale");
    assert_eq!(recovered, 2);

    let rows = db.read(sv_db::repos::recordings::list_recordings).await.unwrap();
    let status_of = |id: i64| rows.iter().find(|r| r.id == id).unwrap().status;
    assert_eq!(status_of(dead_id), RecordingStatus::Interrupted);
    assert_eq!(status_of(none_id), RecordingStatus::Interrupted);
    assert_eq!(status_of(live_id), RecordingStatus::Recording);

    let _ = db.drain_and_shutdown(Duration::from_secs(2)).await;
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn dvr_scheduler_schedules_cancels_and_marks_missed_failed() {
    let root = temp_dir("dvr_sched");
    let db = DbHandle::open(root.join("sv.db")).expect("open db");
    let dvr = DvrManager::new(
        db.clone(),
        root.join("recordings"),
        MediaToolSettings::default(),
        UrlSafetyPolicy::allow_private(),
        Arc::new(|_| {}),
    );
    let sched = DvrScheduler::new(db.clone(), Arc::clone(&dvr), None);

    let now = Utc::now();
    let future_start = (now + chrono::Duration::hours(1)).to_rfc3339();
    let future_stop = (now + chrono::Duration::hours(2)).to_rfc3339();

    let scheduled = sched
        .schedule(DvrScheduleRequest {
            source: DvrSource::M3u {
                playlist_id: "pl1".into(),
                channel_id: Some("ch1".into()),
                stream_url: "https://stream.example/live.ts".into(),
            },
            scheduled_start: future_start,
            scheduled_stop: future_stop,
            channel_name: "Channel One".into(),
            channel_logo_url: None,
            playlist_id: Some("pl1".into()),
            playlist_name: None,
            source_type: Some(RecordingSourceType::M3u),
            epg_channel_id: None,
            program_title: Some("News".into()),
            program_description: None,
            recording_directory: None,
            source_item_key: None,
            request_headers: None,
        })
        .await
        .expect("schedule");
    assert_eq!(scheduled.status, RecordingStatus::Scheduled);

    assert!(sched.cancel_schedule(scheduled.id).await.unwrap());

    // Seed an expired scheduled row directly to test missed-schedule detection on tick()
    let missed_id = db
        .write("seed-missed", |conn, _| {
            sv_db::repos::recordings::create_recording(
                conn,
                &RecordingItem {
                    id: 0,
                    session_id: None,
                    owner_pid: None,
                    status: RecordingStatus::Scheduled,
                    recorder_kind: DvrRecorderKind::DvrScheduled,
                    file_path: Some(String::new()),
                    file_size_bytes: 0,
                    channel_name: "Missed Ch".into(),
                    channel_logo_url: None,
                    playlist_id: None,
                    playlist_name: None,
                    source_type: Some(RecordingSourceType::M3u),
                    epg_channel_id: None,
                    program_title: None,
                    program_description: None,
                    program_start: None,
                    program_stop: None,
                    programs_json: None,
                    error_message: None,
                    started_at: Some("2020-01-01T00:00:00Z".into()),
                    ended_at: None,
                    stream_url: Some("https://stream.example/old.ts".into()),
                    request_headers: None,
                    dvr_source_json: None,
                    scheduled_start: Some("2020-01-01T00:00:00Z".into()),
                    scheduled_stop: Some("2020-01-01T01:00:00Z".into()),
                    recording_directory: None,
                    source_item_key: None,
                    created_at: String::new(),
                    updated_at: String::new(),
                },
            )
        })
        .await
        .unwrap();

    sched.tick().await.unwrap();
    let row = db
        .read(move |conn| sv_db::repos::recordings::get_recording(conn, missed_id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.status, RecordingStatus::Failed);
    assert_eq!(row.error_message.as_deref(), Some("MISSED_SCHEDULE"));

    sched.shutdown();
    dvr.shutdown().await;
    let _ = db.drain_and_shutdown(Duration::from_secs(2)).await;
    let _ = fs::remove_dir_all(root);
}

fn generate_sample_ts(ffmpeg: &std::path::Path) -> Vec<u8> {
    let mut gen_cmd = std::process::Command::new(ffmpeg);
    gen_cmd
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:r=10:d=0.4",
            "-f",
            "mpegts",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    sv_core::configure_no_window(&mut gen_cmd);
    let ts_sample = gen_cmd.output().expect("generate ts sample").stdout;
    assert!(!ts_sample.is_empty(), "expected non-empty lavfi mpegts");
    ts_sample
}

async fn start_dvr_test_http_server(ts_sample: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let ts_arc = Arc::new(ts_sample);
    tokio::spawn(async move {
        let m3u8 = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:1\n#EXTINF:0.4,\nseg0.ts\n#EXT-X-ENDLIST\n";
        while let Ok((mut sock, _)) = listener.accept().await {
            let payload = Arc::clone(&ts_arc);
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                if first_line.contains("/live.m3u8") {
                    let hdr = "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nConnection: close\r\n\r\n";
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    let _ = sock.write_all(m3u8.as_bytes()).await;
                } else if first_line.contains("/live.ts") || first_line.contains("/seg0.ts") {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        payload.len()
                    );
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    let _ = sock.write_all(&payload).await;
                } else {
                    let _ = sock
                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .await;
                }
                let _ = sock.shutdown().await;
            });
        }
    });
    format!("http://127.0.0.1:{}", addr.port())
}

#[test]
fn dvr_ffmpeg_arg_builder_whitelist_genpts_before_input_and_http_reconnect() {
    let ts_args = build_ffmpeg_dvr_args(&DvrFfmpegRequest {
        url: "https://stream.example/live/1.ts".into(),
        headers: None,
        drm: None,
        output_path: None,
    })
    .expect("ts args");

    assert!(ts_args.windows(2).any(|w| {
        w == [
            "-protocol_whitelist",
            "hls,applehttp,http,https,httpproxy,tcp,tls,crypto,data,rtsp,rtsps,rtmp,rtmps",
        ]
    }));
    let whitelist_val = ts_args
        .windows(2)
        .find(|w| w[0] == "-protocol_whitelist")
        .map(|w| w[1].as_str())
        .unwrap_or("");
    assert!(!whitelist_val.split(',').any(|p| p == "file"));

    let fflags_pos = ts_args
        .windows(2)
        .position(|w| w == ["-fflags", "+genpts"])
        .expect("-fflags +genpts present");
    let input_pos = ts_args
        .iter()
        .position(|a| a == "-i")
        .expect("-i present");
    assert!(
        fflags_pos < input_pos,
        "-fflags +genpts must appear before -i"
    );
    assert!(ts_args.windows(2).any(|w| w == ["-reconnect", "1"]));
    assert!(ts_args.windows(2).any(|w| w == ["-reconnect_streamed", "1"]));
    assert!(ts_args.windows(2).any(|w| w == ["-reconnect_delay_max", "5"]));

    let hls_args = build_ffmpeg_dvr_args(&DvrFfmpegRequest {
        url: "https://stream.example/live/index.m3u8?token=1".into(),
        headers: None,
        drm: None,
        output_path: None,
    })
    .expect("hls args");
    assert!(!hls_args.iter().any(|a| a == "-reconnect"));
    assert!(!hls_args.iter().any(|a| a == "-reconnect_streamed"));

    let dash_args = build_ffmpeg_dvr_args(&DvrFfmpegRequest {
        url: "https://stream.example/live/manifest.mpd".into(),
        headers: None,
        drm: None,
        output_path: None,
    })
    .expect("dash args");
    assert!(!dash_args.iter().any(|a| a == "-reconnect"));
}

#[tokio::test]
async fn dvr_ffmpeg_real_hls_and_ts_capture_on_windows() {
    let Ok(ffmpeg) = resolve_media_tool(MediaToolKind::Ffmpeg, None, None) else {
        return;
    };
    if std::env::var_os("http_proxy").is_some() || std::env::var_os("HTTP_PROXY").is_some() {
        std::env::set_var("no_proxy", "127.0.0.1,localhost");
        std::env::set_var("NO_PROXY", "127.0.0.1,localhost");
    }

    let base_url = start_dvr_test_http_server(generate_sample_ts(&ffmpeg)).await;
    let root = temp_dir("real_hls_ts");
    let cancel = TransferCancelSignal::new();

    let ts_out = root.join("capture_ts.ts");
    let ts_bytes = run_ffmpeg_capture_with_policy(
        &ffmpeg,
        &DvrFfmpegRequest {
            url: format!("{base_url}/live.ts"),
            headers: None,
            drm: None,
            output_path: Some(ts_out.clone()),
        },
        &ts_out,
        &cancel,
        None,
        Some(Duration::from_secs(10)),
        UrlSafetyPolicy::allow_private(),
    )
    .await
    .expect("http ts capture");
    assert!(ts_bytes > 0);

    let hls_out = root.join("capture_hls.ts");
    let hls_bytes = run_ffmpeg_capture_with_policy(
        &ffmpeg,
        &DvrFfmpegRequest {
            url: format!("{base_url}/live.m3u8"),
            headers: None,
            drm: None,
            output_path: Some(hls_out.clone()),
        },
        &hls_out,
        &cancel,
        None,
        Some(Duration::from_secs(10)),
        UrlSafetyPolicy::allow_private(),
    )
    .await
    .expect("hls m3u8 capture");
    assert!(hls_bytes > 0);

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn dvr_capture_hls_falls_back_to_ffmpeg_when_n_m3u8dl_fails_with_zero_bytes() {
    let Ok(ffmpeg) = resolve_media_tool(MediaToolKind::Ffmpeg, None, None) else {
        return;
    };
    if std::env::var_os("http_proxy").is_some() || std::env::var_os("HTTP_PROXY").is_some() {
        std::env::set_var("no_proxy", "127.0.0.1,localhost");
        std::env::set_var("NO_PROXY", "127.0.0.1,localhost");
    }

    let base_url = start_dvr_test_http_server(generate_sample_ts(&ffmpeg)).await;
    let root = temp_dir("hls_fallback");
    let fake_re = root.join("N_m3u8DL-RE.exe");
    fs::copy("C:\\Windows\\System32\\whoami.exe", &fake_re).expect("copy mock executable");

    let cancel = TransferCancelSignal::new();
    let tools = MediaToolSettings {
        n_m3u8dl_re_path: Some(fake_re.to_string_lossy().into_owned()),
        ffmpeg_path: Some(ffmpeg.to_string_lossy().into_owned()),
        resource_dir: None,
    };

    // 1. Failing N_m3u8DL-RE with 0 bytes falls back to ffmpeg.exe cleanly
    let out = root.join("fallback_hls.ts");
    let produced = execute_capture(
        &format!("{base_url}/live.m3u8"),
        None,
        None,
        &out,
        &tools,
        UrlSafetyPolicy::allow_private(),
        &cancel,
    )
    .await
    .expect("fallback to ffmpeg should succeed");
    assert!(fs::metadata(&produced).map(|m| m.len()).unwrap_or(0) > 0);

    // 2. Unsupported DRM must NOT fall back to ffmpeg
    let drm_err = execute_capture(
        &format!("{base_url}/live.m3u8"),
        None,
        Some(ChannelDrm {
            license_type: "widevine".into(),
            supported: false,
            clear_keys: None,
        }),
        &root.join("drm_blocked.ts"),
        &tools,
        UrlSafetyPolicy::allow_private(),
        &cancel,
    )
    .await;
    assert!(matches!(drm_err, Err(AppError::Validation { .. })));

    // 3. If ffmpeg override is missing too, surface MediaToolError::Missing(Ffmpeg)
    let missing_ffmpeg_tools = MediaToolSettings {
        n_m3u8dl_re_path: Some(fake_re.to_string_lossy().into_owned()),
        ffmpeg_path: Some(root.join("missing-ffmpeg.exe").to_string_lossy().into_owned()),
        resource_dir: None,
    };
    let missing_err = execute_capture(
        &format!("{base_url}/live.m3u8"),
        None,
        None,
        &root.join("no_ffmpeg.ts"),
        &missing_ffmpeg_tools,
        UrlSafetyPolicy::allow_private(),
        &cancel,
    )
    .await;
    assert!(matches!(
        missing_err,
        Err(AppError::MediaTool(MediaToolError::Missing {
            tool: MediaToolKind::Ffmpeg,
            ..
        }))
    ));

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn dvr_manager_url_policy_resolver_allows_trusted_and_updates_dynamically() {
    let Ok(ffmpeg) = resolve_media_tool(MediaToolKind::Ffmpeg, None, None) else {
        return;
    };
    if std::env::var_os("http_proxy").is_some() || std::env::var_os("HTTP_PROXY").is_some() {
        std::env::set_var("no_proxy", "127.0.0.1,localhost");
        std::env::set_var("NO_PROXY", "127.0.0.1,localhost");
    }

    let base_url = start_dvr_test_http_server(generate_sample_ts(&ffmpeg)).await;
    let root = temp_dir("dvr_policy_resolver");
    let db = DbHandle::open(root.join("sv.db")).expect("open db");
    let dvr = DvrManager::new(
        db.clone(),
        root.join("recordings"),
        MediaToolSettings::default(),
        UrlSafetyPolicy::strict(),
        Arc::new(|_| {}),
    );

    let trusted_url = format!("{base_url}/live.ts");
    let trusted_clone = trusted_url.clone();
    dvr.set_url_policy_resolver(Some(Arc::new(move |raw_url| {
        if raw_url == trusted_clone {
            UrlSafetyPolicy::allow_private()
        } else {
            UrlSafetyPolicy::strict()
        }
    })));

    let make_req = |url: String, ch: &str| sv_media::DvrStartManualRequest {
        stream_url: url,
        fallback_stream_url: None,
        headers: None,
        drm: None,
        channel_name: ch.into(),
        channel_logo_url: None,
        playlist_id: None,
        playlist_name: None,
        source_type: Some(RecordingSourceType::M3u),
        epg_channel_id: None,
        program_title: None,
        program_description: None,
        program_start: None,
        program_stop: None,
        recording_directory: None,
        source_item_key: None,
    };

    // Untrusted loopback fails with private-network guard message
    let blocked = dvr
        .start_manual(make_req(format!("{base_url}/seg0.ts"), "Blocked"))
        .await
        .expect("start blocked");
    let mut blocked_row = None;
    for _ in 0..60 {
        if let Some(found) = dvr.list().await.unwrap().into_iter().find(|r| r.id == blocked.id) {
            if found.status != RecordingStatus::Recording {
                blocked_row = Some(found);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let blocked_row = blocked_row.expect("blocked finishes");
    assert_eq!(blocked_row.status, RecordingStatus::Failed);
    let msg = blocked_row.error_message.unwrap_or_default().to_ascii_lowercase();
    assert!(msg.contains("private") && msg.contains("guard"), "got: {msg}");

    // Trusted URL succeeds even while global allow_private_network_dvr is false
    let allowed = dvr
        .start_manual(make_req(trusted_url, "Trusted"))
        .await
        .expect("start trusted");
    let mut allowed_row = None;
    for _ in 0..60 {
        if let Some(found) = dvr.list().await.unwrap().into_iter().find(|r| r.id == allowed.id) {
            if found.status != RecordingStatus::Recording {
                allowed_row = Some(found);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let allowed_row = allowed_row.expect("trusted finishes");
    assert_eq!(allowed_row.status, RecordingStatus::Completed);
    assert!(allowed_row.file_size_bytes > 0);

    // Dynamic toggle via update_url_policy(allow_private) unblocks previously blocked URL
    dvr.update_url_policy(UrlSafetyPolicy::allow_private());
    let dynamic_allowed = dvr
        .start_manual(make_req(format!("{base_url}/seg0.ts"), "DynamicAllow"))
        .await
        .expect("start dynamic");
    let mut dyn_row = None;
    for _ in 0..60 {
        if let Some(found) = dvr
            .list()
            .await
            .unwrap()
            .into_iter()
            .find(|r| r.id == dynamic_allowed.id)
        {
            if found.status != RecordingStatus::Recording {
                dyn_row = Some(found);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let dyn_row = dyn_row.expect("dynamic finishes");
    assert_eq!(dyn_row.status, RecordingStatus::Completed);
    assert!(dyn_row.file_size_bytes > 0);

    dvr.shutdown().await;
    let _ = db.drain_and_shutdown(Duration::from_secs(2)).await;
    let _ = fs::remove_dir_all(root);
}

#[test]
fn dvr_ffmpeg_detects_query_string_hls_urls_and_skips_reconnect_streamed() {
    let args = sv_media::dvr_ffmpeg::build_args(&sv_media::dvr_ffmpeg::DvrFfmpegRequest {
        url: "http://stream.example/live/play?token=abc&output=m3u8".into(),
        headers: None,
        drm: None,
        output_path: None,
    })
    .expect("query m3u8 args");
    assert!(
        !args.iter().any(|a| a == "-reconnect_streamed"),
        "HLS query URL must not pass -reconnect_streamed: {args:?}"
    );
}
