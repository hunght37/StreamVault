use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use sv_core::{ChannelDrm, DownloadContentType, DownloadStatus, UrlSafetyPolicy};
use sv_db::DbHandle;
use sv_media::{
    build_n_m3u8dl_args, classify_range_not_satisfiable, download_catchup_ts,
    select_download_route, transfer_direct_file, CatchupTransferRequest, DirectTransferRequest,
    DownloadQueueManager, DownloadRoute, EnqueueDownloadRequest, MediaToolSettings,
    NM3u8dlRequest, OverlapMismatchError, OverlapVerifier, RangeNotSatisfiableAction,
    TransferCancelSignal, TsSyncValidator, OVERLAP_VERIFICATION_BYTES, TS_PACKET_SIZE,
    TS_SYNC_BYTE,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sv_media_dl_{label}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn synthetic_ts_payload(packet_count: usize) -> Vec<u8> {
    let mut out = vec![0xAAu8; packet_count * TS_PACKET_SIZE];
    for idx in 0..packet_count {
        out[idx * TS_PACKET_SIZE] = TS_SYNC_BYTE;
    }
    out
}

async fn start_range_server(data: Vec<u8>, include_etag: bool) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let data = Arc::new(data);
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let payload = Arc::clone(&data);
            tokio::spawn(async move {
                let mut req_buf = [0u8; 4096];
                let n = sock.read(&mut req_buf).await.unwrap_or(0);
                let req_str = String::from_utf8_lossy(&req_buf[..n]);
                let range_start = req_str
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                    .and_then(|l| l.split('=').nth(1))
                    .and_then(|r| r.split('-').next())
                    .and_then(|s| s.trim().parse::<usize>().ok());

                let etag_hdr = if include_etag {
                    "ETag: \"v1\"\r\n"
                } else {
                    ""
                };

                if let Some(start) = range_start {
                    if start >= payload.len() {
                        let hdr = format!(
                            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\n{etag_hdr}Content-Length: 0\r\nConnection: close\r\n\r\n",
                            payload.len()
                        );
                        let _ = sock.write_all(hdr.as_bytes()).await;
                    } else {
                        let slice = &payload[start..];
                        let hdr = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-{}/{}\r\n{etag_hdr}Content-Length: {}\r\nConnection: close\r\n\r\n",
                            start,
                            payload.len() - 1,
                            payload.len(),
                            slice.len()
                        );
                        let _ = sock.write_all(hdr.as_bytes()).await;
                        let _ = sock.write_all(slice).await;
                    }
                } else {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\n{etag_hdr}Content-Length: {}\r\nConnection: close\r\n\r\n",
                        payload.len()
                    );
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    let _ = sock.write_all(&payload).await;
                }
                let _ = sock.shutdown().await;
            });
        }
    });
    format!("http://127.0.0.1:{}", addr.port())
}

#[test]
fn overlap_verifier_256kib_match_mismatch_and_416_classification() {
    assert_eq!(OVERLAP_VERIFICATION_BYTES, 262_144);

    let expected: Vec<u8> = (0..OVERLAP_VERIFICATION_BYTES)
        .map(|i| (i % 251) as u8)
        .collect();
    let mut verifier = OverlapVerifier::new(expected.clone());
    assert!(!verifier.is_complete());

    // Split across arbitrary chunks, with trailing new payload
    let first_half = &expected[..100_000];
    let second_half_plus = [&expected[100_000..], b"NEW_DATA"].concat();
    assert!(verifier.verify_chunk(first_half).unwrap().is_empty());
    assert!(!verifier.is_complete());
    let remainder = verifier.verify_chunk(&second_half_plus).unwrap();
    assert!(verifier.is_complete());
    assert_eq!(remainder, b"NEW_DATA");

    // 1-byte mismatch triggers OverlapMismatchError
    let mut bad = expected.clone();
    bad[123_456] ^= 0xFF;
    let mut bad_verifier = OverlapVerifier::new(expected);
    assert_eq!(bad_verifier.verify_chunk(&bad), Err(OverlapMismatchError));

    // 416 classification matrix
    assert_eq!(
        classify_range_not_satisfiable(Some(1024), true, 1024, 1024),
        RangeNotSatisfiableAction::Complete
    );
    assert_eq!(
        classify_range_not_satisfiable(Some(1024), false, 1024, 1024),
        RangeNotSatisfiableAction::Retain
    );
    assert_eq!(
        classify_range_not_satisfiable(Some(500), false, 500, 1000),
        RangeNotSatisfiableAction::Restart
    );
    assert_eq!(
        classify_range_not_satisfiable(None, true, 1024, 1024),
        RangeNotSatisfiableAction::Retain
    );
}

#[tokio::test]
async fn direct_transfer_overlap_resume_and_mismatch_restart() {
    let root = temp_dir("overlap_resume");
    let full_len = OVERLAP_VERIFICATION_BYTES + 128_000;
    let payload: Vec<u8> = (0..full_len).map(|i| ((i * 7) % 253) as u8).collect();
    let retained_len = OVERLAP_VERIFICATION_BYTES + 32_000;

    // 1. Matching 256 KiB overlap resumes cleanly without ETag/Last-Modified
    let base_match = start_range_server(payload.clone(), false).await;
    let part_ok = root.join("movie.mp4.part");
    let final_ok = root.join("movie.mp4");
    fs::write(&part_ok, &payload[..retained_len]).unwrap();

    let req_ok = DirectTransferRequest {
        url: format!("{base_match}/movie.mp4"),
        headers: None,
        part_path: part_ok.clone(),
        final_path: final_ok.clone(),
        resume_validator: None,
        url_policy: UrlSafetyPolicy::allow_private(),
        idle_timeout: None,
    };
    let cancel = TransferCancelSignal::new();
    let outcome = transfer_direct_file(&req_ok, &cancel, |_| {})
        .await
        .expect("resume with matching overlap");
    assert_eq!(outcome.bytes_downloaded, full_len as u64);
    assert_eq!(fs::read(&final_ok).unwrap(), payload);

    // 2. Mismatching overlap restarts automatically from byte 0
    let mut different_payload = payload.clone();
    different_payload[OVERLAP_VERIFICATION_BYTES + 100] ^= 0x55;
    let base_mismatch = start_range_server(different_payload.clone(), false).await;
    let part_bad = root.join("reencoded.mp4.part");
    let final_bad = root.join("reencoded.mp4");
    fs::write(&part_bad, &payload[..retained_len]).unwrap();

    let req_bad = DirectTransferRequest {
        url: format!("{base_mismatch}/reencoded.mp4"),
        headers: None,
        part_path: part_bad,
        final_path: final_bad.clone(),
        resume_validator: None,
        url_policy: UrlSafetyPolicy::allow_private(),
        idle_timeout: None,
    };
    let outcome_bad = transfer_direct_file(&req_bad, &cancel, |_| {})
        .await
        .expect("restart from zero on overlap mismatch");
    assert_eq!(outcome_bad.bytes_downloaded, full_len as u64);
    assert_eq!(fs::read(&final_bad).unwrap(), different_payload);

    let _ = fs::remove_dir_all(root);
}

#[test]
fn n_m3u8dl_routing_and_build_args() {
    assert_eq!(
        select_download_route("https://cdn.example/live.m3u8", DownloadContentType::Vod, None),
        DownloadRoute::NM3u8dlRe
    );
    assert_eq!(
        select_download_route("https://cdn.example/dash.mpd", DownloadContentType::Vod, None),
        DownloadRoute::NM3u8dlRe
    );
    assert_eq!(
        select_download_route("https://cdn.example/archive.ts", DownloadContentType::Catchup, None),
        DownloadRoute::CatchupTs
    );
    assert_eq!(
        select_download_route("https://cdn.example/movie.mp4", DownloadContentType::Vod, None),
        DownloadRoute::ReqwestDirect
    );

    let mut headers = BTreeMap::new();
    headers.insert("User-Agent".into(), "StreamVault/1.0".into());
    headers.insert("X-Evil".into(), "dropped".into());
    let mut keys = BTreeMap::new();
    keys.insert(
        "00112233445566778899AABBCCDDEEFF".into(),
        "FFEEDDCCBBAA99887766554433221100".into(),
    );

    let args = build_n_m3u8dl_args(&NM3u8dlRequest {
        url: "https://cdn.example/manifest.mpd".into(),
        save_dir: PathBuf::from("C:\\Downloads"),
        tmp_dir: PathBuf::from("C:\\Downloads\\.tmp"),
        save_name: "SampleMovie".into(),
        ffmpeg_path: Some(PathBuf::from("C:\\ffmpeg\\ffmpeg.exe")),
        headers: Some(headers),
        drm: Some(ChannelDrm {
            license_type: "clearkey".into(),
            supported: true,
            clear_keys: Some(keys),
        }),
        url_policy: UrlSafetyPolicy::strict(),
    })
    .expect("build args");

    assert!(args.windows(2).any(|w| w == ["--save-name", "SampleMovie"]));
    assert!(args.contains(&"--no-ansi-color".to_string()));
    assert!(args.windows(2).any(|w| w == ["-H", "User-Agent: StreamVault/1.0"]));
    assert!(!args.iter().any(|a| a.contains("X-Evil")));
    assert!(args.windows(2).any(|w| {
        w == [
            "--key",
            "00112233445566778899aabbccddeeff:ffeeddccbbaa99887766554433221100",
        ]
    }));
}

#[tokio::test]
async fn catchup_ts_sync_verification_and_write_ahead_proof() {
    let root = temp_dir("catchup_ts");
    let db = DbHandle::open(root.join("sv.db")).expect("open db");

    // Unit check TsSyncValidator across unaligned chunks
    let ts_bytes = synthetic_ts_payload(5);
    let mut validator = TsSyncValidator::new();
    validator.feed(&ts_bytes[..100]).unwrap();
    validator.feed(&ts_bytes[100..]).unwrap();
    validator.finish().unwrap();

    let mut bad_ts = ts_bytes.clone();
    bad_ts[TS_PACKET_SIZE * 2] = 0x00;
    let mut bad_val = TsSyncValidator::new();
    assert!(bad_val.feed(&bad_ts).is_err());

    // Integration download against local HTTP server + SQLite write-ahead proof
    let base = start_range_server(ts_bytes.clone(), false).await;
    let base_url = base.clone();
    let dl_id = db
        .write("seed-catchup", move |conn, _| {
            sv_db::repos::downloads::enqueue_download(
                conn,
                &sv_core::DownloadItem {
                    id: 0,
                    playlist_id: "pl1".into(),
                    xtream_id: 42,
                    content_type: DownloadContentType::Catchup,
                    programme_start: 1_700_000_000,
                    catchup: None,
                    series_xtream_id: None,
                    season_number: None,
                    episode_number: None,
                    episode_identity_scope: None,
                    title: "Catchup Show".into(),
                    url: format!("{base_url}/catchup.ts"),
                    file_name: Some("catchup.ts".into()),
                    file_path: None,
                    poster_url: None,
                    request_headers: None,
                    resume_validator: None,
                    metadata_snapshot: None,
                    status: DownloadStatus::Queued,
                    bytes_downloaded: 0,
                    total_bytes: None,
                    error_message: None,
                    created_at: String::new(),
                    updated_at: String::new(),
                    drm: None,
                },
            )
        })
        .await
        .unwrap();

    let part_path = root.join("catchup.ts.part");
    let final_path = root.join("catchup.ts");
    let req = CatchupTransferRequest {
        download_id: dl_id,
        url: format!("{base}/catchup.ts"),
        headers: None,
        directory: root.clone(),
        part_path,
        final_path: final_path.clone(),
        duration_seconds: 600,
        url_policy: UrlSafetyPolicy::allow_private(),
        idle_timeout: None,
    };
    let cancel = TransferCancelSignal::new();
    let outcome = download_catchup_ts(Some(&db), &req, &cancel, |_| {})
        .await
        .expect("catchup download");
    assert_eq!(outcome.bytes_downloaded, ts_bytes.len() as u64);
    assert_eq!(fs::read(&final_path).unwrap(), ts_bytes);

    let proof = db
        .read(move |conn| sv_db::repos::downloads::get_archive_finalization(conn, dl_id))
        .await
        .unwrap();
    assert!(proof.is_some());

    let _ = db.drain_and_shutdown(std::time::Duration::from_secs(2)).await;
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn download_queue_fifo_completes_direct_transfer() {
    let root = temp_dir("dl_queue");
    let db = DbHandle::open(root.join("sv.db")).expect("open db");
    let payload = b"STREAMVAULT_MP4_TEST_PAYLOAD".repeat(64);
    let base = start_range_server(payload.clone(), true).await;

    let events = Arc::new(Mutex::new(Vec::new()));
    let events_cb = Arc::clone(&events);
    let mgr = DownloadQueueManager::new(
        db.clone(),
        root.join("downloads"),
        MediaToolSettings::default(),
        UrlSafetyPolicy::allow_private(),
        None,
        Arc::new(move |ev| {
            if let Ok(mut g) = events_cb.lock() {
                g.push(ev);
            }
        }),
    );

    let item = mgr
        .enqueue(EnqueueDownloadRequest {
            playlist_id: "pl1".into(),
            xtream_id: 101,
            content_type: DownloadContentType::Vod,
            programme_start: 0,
            catchup: None,
            series_xtream_id: None,
            season_number: None,
            episode_number: None,
            episode_identity_scope: None,
            title: "Synthetic Movie".into(),
            url: format!("{base}/synthetic.mp4"),
            file_name: Some("synthetic.mp4".into()),
            poster_url: None,
            request_headers: None,
            metadata_snapshot: None,
            drm: None,
        })
        .await
        .expect("enqueue");

    for _ in 0..40 {
        let rows = mgr.list().await.unwrap();
        if rows.iter().any(|r| r.id == item.id && r.status == DownloadStatus::Completed) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let rows = mgr.list().await.unwrap();
    let done = rows.into_iter().find(|r| r.id == item.id).unwrap();
    assert_eq!(done.status, DownloadStatus::Completed);
    assert_eq!(done.bytes_downloaded, payload.len() as u64);
    assert!(events.lock().unwrap().iter().any(|e| e.status == DownloadStatus::Completed));

    // Also verify HTTP 416 completion when ETag matches and part size equals server length
    let part_416 = root.join("already_done.mp4.part");
    let final_416 = root.join("already_done.mp4");
    fs::write(&part_416, &payload).unwrap();
    let cancel_416 = TransferCancelSignal::new();
    let res_416 = transfer_direct_file(
        &DirectTransferRequest {
            url: format!("{base}/already_done.mp4"),
            headers: None,
            part_path: part_416,
            final_path: final_416.clone(),
            resume_validator: Some("\"v1\"".into()),
            url_policy: UrlSafetyPolicy::allow_private(),
            idle_timeout: None,
        },
        &cancel_416,
        |_| {},
    )
    .await
    .expect("416 exact EOF with validator completes");
    assert_eq!(res_416.bytes_downloaded, payload.len() as u64);
    assert_eq!(fs::read(&final_416).unwrap(), payload);

    // Also verify compute_archive_byte_limit rejects oversized declared archive
    assert!(sv_media::compute_archive_byte_limit(&root, 10, Some(100 * 1024 * 1024 * 1024)).is_err());

    mgr.shutdown();
    let _ = db.drain_and_shutdown(std::time::Duration::from_secs(2)).await;
    let _ = fs::remove_dir_all(root);
}
