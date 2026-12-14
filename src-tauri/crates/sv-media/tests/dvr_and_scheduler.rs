use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::Utc;
use sv_core::{
    ChannelDrm, DvrRecorderKind, DvrSource, MediaToolKind, RecordingItem, RecordingSourceType,
    RecordingStatus, UrlSafetyPolicy,
};
use sv_db::DbHandle;
use sv_media::{
    build_ffmpeg_dvr_args, build_n_m3u8dl_live_args, is_pid_alive,
    recover_stale_recordings_on_startup, resolve_media_tool, run_ffmpeg_capture,
    stop_ffmpeg_gracefully, DvrFfmpegRequest, DvrManager, DvrNM3u8dlRequest, DvrScheduleRequest,
    DvrScheduler, MediaToolSettings, TransferCancelSignal,
};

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
