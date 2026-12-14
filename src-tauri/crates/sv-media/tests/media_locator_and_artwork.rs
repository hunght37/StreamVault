use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use sv_core::{MediaToolError, MediaToolKind, UrlSafetyPolicy};
use sv_media::{
    artwork_key, is_valid_artwork_key, resolve_media_tool_with_env, sniff_artwork_extension,
    validate_artwork_url, ArtworkCache, ArtworkExt, ARTWORK_MAX_IMAGE_BYTES,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sv_media_test_{label}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

async fn serve_once_sequence(responses: Vec<(&'static str, &'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    tokio::spawn(async move {
        for (status, content_type, body) in responses {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut req_buf = [0u8; 2048];
                let _ = sock.read(&mut req_buf).await;
                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(header.as_bytes()).await;
                let _ = sock.write_all(&body).await;
                let _ = sock.shutdown().await;
            }
        }
    });
    format!("http://127.0.0.1:{}", addr.port())
}

#[test]
fn resolve_media_tool_precedence_and_missing_error() {
    let root = temp_dir("locator");
    let settings_dir = root.join("settings");
    let sidecar_dir = root.join("sidecar");
    let path_dir = root.join("path_bin");
    fs::create_dir_all(&settings_dir).unwrap();
    fs::create_dir_all(&sidecar_dir).unwrap();
    fs::create_dir_all(&path_dir).unwrap();

    let settings_exe = settings_dir.join("N_m3u8DL-RE.exe");
    let sidecar_exe = sidecar_dir.join("N_m3u8DL-RE.exe");
    let path_exe = path_dir.join("N_m3u8DL-RE.exe");
    fs::write(&settings_exe, b"stub").unwrap();
    fs::write(&sidecar_exe, b"stub").unwrap();
    fs::write(&path_exe, b"stub").unwrap();

    let path_env = std::env::join_paths([&path_dir]).unwrap();

    // 1. Settings override wins over sidecar and PATH
    let res1 = resolve_media_tool_with_env(
        MediaToolKind::NM3u8dlRe,
        Some(settings_exe.to_str().unwrap()),
        Some(&sidecar_dir),
        None,
        Some(&path_env),
    )
    .expect("resolve from settings");
    assert_eq!(res1.path, settings_exe);

    // 2. Sidecar / resource_dir wins over PATH
    let res2 = resolve_media_tool_with_env(
        MediaToolKind::NM3u8dlRe,
        None,
        Some(&sidecar_dir),
        None,
        Some(&path_env),
    )
    .expect("resolve from sidecar");
    assert_eq!(res2.path, sidecar_exe);

    // 3. PATH wins when Settings and sidecar are absent
    let empty_dir = root.join("empty");
    fs::create_dir_all(&empty_dir).unwrap();
    let res3 = resolve_media_tool_with_env(
        MediaToolKind::NM3u8dlRe,
        None,
        Some(&empty_dir),
        Some(&empty_dir),
        Some(&path_env),
    )
    .expect("resolve from PATH");
    assert_eq!(res3.path, path_exe);

    // 4. Missing returns structured MediaToolError::Missing
    let missing = resolve_media_tool_with_env(
        MediaToolKind::Ffmpeg,
        None,
        Some(&empty_dir),
        Some(&empty_dir),
        Some(std::ffi::OsStr::new("")),
    );
    assert!(matches!(
        missing,
        Err(MediaToolError::Missing {
            tool: MediaToolKind::Ffmpeg,
            ..
        })
    ));

    let _ = fs::remove_dir_all(root);
}

#[test]
fn artwork_sniffing_rejects_svg_and_validates_raster_formats() {
    assert_eq!(
        sniff_artwork_extension(&[0xff, 0xd8, 0xff, 0xe0, 0x00]),
        Some(ArtworkExt::Jpg)
    );
    assert_eq!(
        sniff_artwork_extension(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00]),
        Some(ArtworkExt::Png)
    );
    assert_eq!(
        sniff_artwork_extension(b"GIF89a\x01\x00\x01\x00"),
        Some(ArtworkExt::Gif)
    );
    assert_eq!(
        sniff_artwork_extension(b"RIFF\x24\x00\x00\x00WEBPVP8 "),
        Some(ArtworkExt::Webp)
    );
    assert_eq!(
        sniff_artwork_extension(b"\x00\x00\x00\x1cftypavif\x00\x00\x00\x00"),
        Some(ArtworkExt::Avif)
    );
    let mut bmp = vec![b'B', b'M'];
    bmp.extend_from_slice(&[0u8; 28]);
    assert_eq!(sniff_artwork_extension(&bmp), Some(ArtworkExt::Bmp));

    // Explicitly reject SVG and HTML
    assert_eq!(
        sniff_artwork_extension(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"),
        None
    );
    assert_eq!(sniff_artwork_extension(b"<?xml version=\"1.0\"?><svg/>"), None);
}

#[test]
fn artwork_rejects_credential_urls() {
    let err = validate_artwork_url(
        "https://alice:s3cr3t@example.com/poster.png",
        &UrlSafetyPolicy::allow_private(),
    );
    assert!(err.is_err());

    let ok = validate_artwork_url(
        "http://127.0.0.1:8080/poster.png",
        &UrlSafetyPolicy::allow_private(),
    );
    assert!(ok.is_ok());
}

#[tokio::test]
async fn artwork_cache_fetch_rejects_svg_and_oversized_and_cleans_orphans() {
    let root = temp_dir("artwork");
    let png_bytes = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4];
    let svg_bytes = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>".to_vec();
    let oversized = vec![0xffu8; ARTWORK_MAX_IMAGE_BYTES + 1024];

    let base = serve_once_sequence(vec![
        ("200 OK", "image/png", png_bytes.clone()),
        ("200 OK", "image/svg+xml", svg_bytes),
        ("200 OK", "image/jpeg", oversized),
    ])
    .await;

    let cache = ArtworkCache::new(root.join("download-artwork"));
    let policy = UrlSafetyPolicy::allow_private();

    // 1. Valid PNG cached and looked up by SHA-256 key
    let url1 = format!("{base}/poster.png");
    let (key1, path1) = cache.fetch_and_cache(&url1, policy).await.expect("cache png");
    assert!(is_valid_artwork_key(&key1));
    assert_eq!(key1, artwork_key(&url1));
    assert!(path1.exists());
    let (found_path, mime) = cache.lookup_by_key(&key1).expect("lookup");
    assert_eq!(found_path, path1);
    assert_eq!(mime, "image/png");

    // 2. Reject SVG
    let url_svg = format!("{base}/evil.svg");
    assert!(cache.fetch_and_cache(&url_svg, policy).await.is_err());

    // 3. Reject > 5 MiB
    let url_big = format!("{base}/huge.jpg");
    assert!(cache.fetch_and_cache(&url_big, policy).await.is_err());

    // 4. Orphan cleanup
    let orphan_url = "https://example.com/orphan.jpg";
    let (orphan_key, orphan_path) = cache
        .store_validated_bytes(orphan_url, &[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10])
        .expect("store orphan");
    assert!(orphan_path.exists());

    let removed = cache.cleanup_orphans(&[url1]).expect("cleanup orphans");
    assert_eq!(removed, 1);
    assert!(!orphan_path.exists());
    assert!(cache.lookup_by_key(&orphan_key).is_none());
    assert!(cache.lookup_by_key(&key1).is_some());

    // 5. Enforce total cache capacity cap
    let capped = ArtworkCache::with_max_cache_bytes(root.join("capped-artwork"), 20);
    assert!(capped
        .store_validated_bytes("https://example.com/a.png", &png_bytes)
        .is_ok());
    assert!(capped
        .store_validated_bytes("https://example.com/b.png", &png_bytes)
        .is_err());

    let _ = fs::remove_dir_all(root);
}
