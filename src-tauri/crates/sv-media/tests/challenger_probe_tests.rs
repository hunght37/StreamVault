use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sv_core::{
    configure_no_window, AppError, MediaToolError, MediaToolKind, RecordingSourceType,
    RecordingStatus, UrlSafetyPolicy, WinJobGuard,
};
use sv_db::DbHandle;
use sv_media::dvr_capture::execute_capture;
use sv_media::{
    artwork_key, is_pid_alive, is_valid_artwork_key, resolve_media_tool,
    resolve_media_tool_with_env, sanitize_filename, transfer_direct_file, ArtworkCache,
    DirectTransferRequest, DvrManager, DvrStartManualRequest, MediaToolSettings,
    OverlapMismatchError, OverlapVerifier, TransferCancelSignal, OVERLAP_VERIFICATION_BYTES,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sv_media_chal_{label}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

async fn start_custom_range_server(
    payload: Vec<u8>,
    etag: Option<&'static str>,
    ignore_if_range: bool,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let data = Arc::new(payload);
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let bytes = Arc::clone(&data);
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let range_start = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                    .and_then(|l| l.split('=').nth(1))
                    .and_then(|r| r.split('-').next())
                    .and_then(|s| s.trim().parse::<usize>().ok());
                let has_if_range = req
                    .lines()
                    .any(|l| l.to_ascii_lowercase().starts_with("if-range:"));

                let etag_hdr = etag
                    .map(|e| format!("ETag: {e}\r\n"))
                    .unwrap_or_default();

                if let Some(start) = range_start {
                    if has_if_range && !ignore_if_range {
                        let hdr = format!(
                            "HTTP/1.1 200 OK\r\n{etag_hdr}Content-Length: {}\r\nConnection: close\r\n\r\n",
                            bytes.len()
                        );
                        let _ = sock.write_all(hdr.as_bytes()).await;
                        let _ = sock.write_all(&bytes).await;
                    } else if start >= bytes.len() {
                        let hdr = format!(
                            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\n{etag_hdr}Content-Length: 0\r\nConnection: close\r\n\r\n",
                            bytes.len()
                        );
                        let _ = sock.write_all(hdr.as_bytes()).await;
                    } else {
                        let slice = &bytes[start..];
                        let hdr = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-{}/{}\r\n{etag_hdr}Content-Length: {}\r\nConnection: close\r\n\r\n",
                            start,
                            bytes.len() - 1,
                            bytes.len(),
                            slice.len()
                        );
                        let _ = sock.write_all(hdr.as_bytes()).await;
                        let _ = sock.write_all(slice).await;
                    }
                } else {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\n{etag_hdr}Content-Length: {}\r\nConnection: close\r\n\r\n",
                        bytes.len()
                    );
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    let _ = sock.write_all(&bytes).await;
                }
                let _ = sock.shutdown().await;
            });
        }
    });
    format!("http://127.0.0.1:{}", addr.port())
}

#[test]
fn overlap_verifier_detects_first_and_last_byte_corruption_across_chunks() {
    let expected: Vec<u8> = (0..OVERLAP_VERIFICATION_BYTES)
        .map(|i| ((i * 13 + 5) % 251) as u8)
        .collect();

    // Corrupt byte 0
    let mut bad_first = expected.clone();
    bad_first[0] ^= 0x01;
    let mut v1 = OverlapVerifier::new(expected.clone());
    assert_eq!(v1.verify_chunk(&bad_first[..64]), Err(OverlapMismatchError));

    // Corrupt last byte (262_143) delivered across split chunks
    let mut bad_last = expected.clone();
    bad_last[OVERLAP_VERIFICATION_BYTES - 1] ^= 0x01;
    let mut v2 = OverlapVerifier::new(expected);
    assert!(v2.verify_chunk(&bad_last[..200_000]).unwrap().is_empty());
    assert_eq!(
        v2.verify_chunk(&bad_last[200_000..]),
        Err(OverlapMismatchError)
    );
}

#[tokio::test]
async fn direct_transfer_rejects_corrupt_append_when_server_ignores_if_range_with_new_etag() {
    let root = temp_dir("if_range_mismatch");
    let v1_len = 300_000usize;
    let v2_len = 400_000usize;
    let payload_v1 = vec![0x11u8; v1_len];
    let payload_v2 = vec![0x22u8; v2_len];

    // Broken server ignores If-Range: "v1" and returns 206 with ETag: "v2"
    let base = start_custom_range_server(payload_v2.clone(), Some("\"v2\""), true).await;
    let part = root.join("video.mp4.part");
    let final_path = root.join("video.mp4");
    fs::write(&part, &payload_v1[..150_000]).unwrap();

    let cancel = TransferCancelSignal::new();
    let res = transfer_direct_file(
        &DirectTransferRequest {
            url: format!("{base}/video.mp4"),
            headers: None,
            part_path: part,
            final_path: final_path.clone(),
            resume_validator: Some("\"v1\"".to_string()),
            url_policy: UrlSafetyPolicy::allow_private(),
            idle_timeout: None,
        },
        &cancel,
        |_| {},
    )
    .await;

    // Either restart cleanly to produce exact payload_v2 or return a clean error;
    // it MUST NEVER succeed with a mixed [0x11.. + 0x22..] corrupt file!
    if let Ok(outcome) = res {
        let actual = fs::read(&outcome.final_path).unwrap();
        assert_eq!(
            actual, payload_v2,
            "server ignoring If-Range with changed ETag produced a corrupt mixed file"
        );
    }

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn direct_transfer_restarts_cleanly_when_server_file_shrinks_inside_overlap_window() {
    let root = temp_dir("shrink_overlap");
    let retained_len = OVERLAP_VERIFICATION_BYTES + 40_000;
    let shrunk_len = 200_000usize; // < retained_len, > requested_offset (40_000)
    let payload_old: Vec<u8> = (0..retained_len).map(|i| (i % 251) as u8).collect();
    let payload_shrunk = payload_old[..shrunk_len].to_vec();

    let base = start_custom_range_server(payload_shrunk.clone(), None, false).await;
    let part = root.join("shrunk.mp4.part");
    let final_path = root.join("shrunk.mp4");
    fs::write(&part, &payload_old).unwrap();

    let cancel = TransferCancelSignal::new();
    let outcome = transfer_direct_file(
        &DirectTransferRequest {
            url: format!("{base}/shrunk.mp4"),
            headers: None,
            part_path: part,
            final_path: final_path.clone(),
            resume_validator: None,
            url_policy: UrlSafetyPolicy::allow_private(),
            idle_timeout: None,
        },
        &cancel,
        |_| {},
    )
    .await
    .expect("shrunk file inside overlap window should restart from 0 cleanly");

    assert_eq!(outcome.bytes_downloaded, shrunk_len as u64);
    assert_eq!(fs::read(&outcome.final_path).unwrap(), payload_shrunk);

    let _ = fs::remove_dir_all(root);
}

#[test]
fn hybrid_locator_broken_settings_override_does_not_silently_fallback_and_binaries_dir_works() {
    let root = temp_dir("locator_edge");
    let sidecar_root = root.join("sidecar_root");
    let binaries_dir = sidecar_root.join("binaries");
    let path_dir = root.join("path_bin");
    fs::create_dir_all(&binaries_dir).unwrap();
    fs::create_dir_all(&path_dir).unwrap();

    let sidecar_exe = binaries_dir.join("ffmpeg-x86_64-pc-windows-msvc.exe");
    let path_exe = path_dir.join("ffmpeg.exe");
    fs::write(&sidecar_exe, b"stub").unwrap();
    fs::write(&path_exe, b"stub").unwrap();
    let path_env = std::env::join_paths([&path_dir]).unwrap();

    // Explicit broken Settings override must return Missing, NOT fall back to sidecar/PATH.
    let broken = root.join("missing\\ffmpeg.exe");
    let err = resolve_media_tool_with_env(
        MediaToolKind::Ffmpeg,
        Some(broken.to_str().unwrap()),
        Some(&sidecar_root),
        None,
        Some(&path_env),
    );
    assert!(matches!(err, Err(MediaToolError::Missing { .. })));

    // Sidecar `binaries/*-x86_64-pc-windows-msvc.exe` beats PATH.
    let resolved = resolve_media_tool_with_env(
        MediaToolKind::Ffmpeg,
        None,
        Some(&sidecar_root),
        None,
        Some(&path_env),
    )
    .expect("sidecar binaries dir resolution");
    assert_eq!(resolved.path, sidecar_exe);

    let _ = fs::remove_dir_all(root);
}

#[cfg(windows)]
#[test]
fn win_job_guard_kills_assigned_child_on_drop_and_no_console_flash() {
    let mut cmd = Command::new("cmd");
    cmd.args(["/C", "ping -n 30 127.0.0.1 >nul"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    configure_no_window(&mut cmd);

    let job = WinJobGuard::new().expect("create job");
    let mut child = cmd.spawn().expect("spawn child");
    let pid = child.id();
    job.assign_child(&child).expect("assign child");
    assert!(is_pid_alive(pid));

    // Dropping WinJobGuard must immediately terminate the child process via JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE.
    drop(job);
    let _ = child.wait();
    assert!(!is_pid_alive(pid));
}

#[test]
fn artwork_cache_and_filename_resist_path_traversal_and_polyglot_svg() {
    let root = temp_dir("art_traversal");
    let cache = ArtworkCache::new(root.join("download-artwork"));

    // Path traversal keys must never validate or resolve.
    assert!(!is_valid_artwork_key("../../etc/passwd"));
    assert!(!is_valid_artwork_key(&"A".repeat(64))); // uppercase rejected
    assert!(cache.lookup_by_key("../secret").is_none());
    assert!(cache.lookup_by_key(&"0".repeat(63)).is_none());

    // Traversal in download filename must sanitize safely.
    assert_eq!(sanitize_filename("../../CON.mp4", "mp4"), "CON_.mp4");
    assert_eq!(sanitize_filename("..\\evil\\movie.mkv", "mp4"), "movie.mkv");

    // SVG masquerading with PNG Content-Type or raw SVG bytes must be rejected.
    assert!(cache
        .store_validated_bytes(
            "https://example.com/fake.png",
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"
        )
        .is_err());

    // Valid key resolves cleanly inside cache dir.
    let png = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4];
    let (key, path) = cache
        .store_validated_bytes("https://example.com/ok.png", &png)
        .expect("store png");
    assert_eq!(key, artwork_key("https://example.com/ok.png"));
    assert!(path.starts_with(cache.directory()));

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn dvr_ffmpeg_capture_enforces_url_safety_policy_strict_ssrf() {
    // Only meaningful if ffmpeg.exe is resolvable on the host (it is on PATH in Windows dev).
    if resolve_media_tool(MediaToolKind::Ffmpeg, None, None).is_err() {
        return;
    }

    let root = temp_dir("dvr_ssrf");
    let out = root.join("ssrf.ts");
    let cancel = TransferCancelSignal::new();

    // Non-HLS raw TS stream on loopback MUST be rejected under UrlSafetyPolicy::strict().
    let res = execute_capture(
        "http://127.0.0.1:9/internal-secret.ts",
        None,
        None,
        &out,
        &MediaToolSettings::default(),
        UrlSafetyPolicy::strict(),
        &cancel,
    )
    .await;

    assert!(
        matches!(res, Err(AppError::UnsafeUrl { .. })),
        "execute_capture ffmpeg path must block loopback under strict UrlSafetyPolicy, got: {res:?}"
    );

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn dvr_start_manual_fallback_stream_url_fails_over_and_respects_url_policy() {
    let Ok(ffmpeg) = resolve_media_tool(MediaToolKind::Ffmpeg, None, None) else {
        return;
    };
    if std::env::var_os("http_proxy").is_some() || std::env::var_os("HTTP_PROXY").is_some() {
        std::env::set_var("no_proxy", "127.0.0.1,localhost");
        std::env::set_var("NO_PROXY", "127.0.0.1,localhost");
    }

    let root = temp_dir("dvr_fallback");
    let db = DbHandle::open(root.join("sv.db")).expect("open db");

    // Generate a small valid MPEG-TS sample once using ffmpeg lavfi so fallback produces >0 bytes.
    let mut gen_cmd = Command::new(&ffmpeg);
    gen_cmd
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:r=10:d=0.5",
            "-f",
            "mpegts",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    configure_no_window(&mut gen_cmd);
    let ts_sample = gen_cmd.output().expect("generate ts sample").stdout;
    assert!(!ts_sample.is_empty(), "expected non-empty lavfi mpegts sample");

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let ts_arc = Arc::new(ts_sample);
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let payload = Arc::clone(&ts_arc);
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                if req.starts_with("GET /fallback.ts ") {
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

    // 1. Primary 404 fails over to fallback_stream_url under allow_private()
    let dvr = DvrManager::new(
        db.clone(),
        root.join("recordings"),
        MediaToolSettings::default(),
        UrlSafetyPolicy::allow_private(),
        Arc::new(|_| {}),
    );

    let item = dvr
        .start_manual(DvrStartManualRequest {
            stream_url: format!("http://127.0.0.1:{}/primary.ts", addr.port()),
            fallback_stream_url: Some(format!("http://127.0.0.1:{}/fallback.ts", addr.port())),
            headers: None,
            drm: None,
            channel_name: "Fallback Channel".into(),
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
        })
        .await
        .expect("start_manual");

    let mut completed = None;
    for _ in 0..80 {
        let rows = dvr.list().await.unwrap();
        if let Some(found) = rows.into_iter().find(|r| r.id == item.id) {
            if found.status != RecordingStatus::Recording {
                completed = Some(found);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let finished = completed.expect("fallback recording should finish");
    assert_eq!(
        finished.status,
        RecordingStatus::Completed,
        "expected Completed after failover, got {:?}",
        finished.error_message
    );
    assert!(finished.file_size_bytes > 0);

    // 2. Under strict policy, fallback_stream_url to loopback is rejected by UrlSafetyPolicy
    dvr.update_url_policy(UrlSafetyPolicy::strict());
    let blocked_item = dvr
        .start_manual(DvrStartManualRequest {
            stream_url: "http://nonexistent.invalid/primary.ts".into(),
            fallback_stream_url: Some(format!("http://127.0.0.1:{}/fallback.ts", addr.port())),
            headers: None,
            drm: None,
            channel_name: "Blocked Fallback".into(),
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
        })
        .await
        .expect("start_manual strict");

    let mut blocked_done = None;
    for _ in 0..80 {
        let rows = dvr.list().await.unwrap();
        if let Some(found) = rows.into_iter().find(|r| r.id == blocked_item.id) {
            if found.status != RecordingStatus::Recording {
                blocked_done = Some(found);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let blocked_row = blocked_done.expect("strict fallback should fail quickly");
    assert_eq!(blocked_row.status, RecordingStatus::Failed);
    let err_msg = blocked_row.error_message.unwrap_or_default();
    assert!(
        err_msg.contains("private") || err_msg.contains("loopback") || err_msg.contains("reserved"),
        "expected SSRF error on strict fallback, got: {err_msg}"
    );

    dvr.shutdown().await;
    let _ = db.drain_and_shutdown(Duration::from_secs(2)).await;
    let _ = fs::remove_dir_all(root);
}
