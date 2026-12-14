use sv_media::{is_valid_artwork_key, ArtworkCache};
use sv_mpv::WglManager;
use tauri::http::{header, Method, Request, Response, StatusCode};

pub const TAURI_ORIGIN: &str = "http://tauri.localhost";

pub fn handle_artwork_protocol(
    artwork_cache: &ArtworkCache,
    request: &Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    if request.method() == Method::OPTIONS {
        return empty_cors_response(StatusCode::NO_CONTENT);
    }
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return empty_cors_response(StatusCode::METHOD_NOT_ALLOWED);
    }

    let Some(key) = extract_artwork_key_from_uri(request.uri()) else {
        return empty_cors_response(StatusCode::NOT_FOUND);
    };

    let Some((path, content_type)) = artwork_cache.lookup_by_key(&key) else {
        return empty_cors_response(StatusCode::NOT_FOUND);
    };

    let body = if request.method() == Method::HEAD {
        Vec::new()
    } else {
        match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(_) => return empty_cors_response(StatusCode::NOT_FOUND),
        }
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, TAURI_ORIGIN)
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .body(body)
        .unwrap_or_else(|_| empty_cors_response(StatusCode::INTERNAL_SERVER_ERROR))
}

pub fn handle_frame_protocol(
    wgl: &WglManager,
    request: &Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    if request.method() == Method::OPTIONS {
        return empty_cors_response(StatusCode::NO_CONTENT);
    }
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return empty_cors_response(StatusCode::METHOD_NOT_ALLOWED);
    }

    let Some((session_id, _gen, _seq)) = extract_svframe_target_from_uri(request.uri()) else {
        return empty_cors_response(StatusCode::NOT_FOUND);
    };

    let frame_opt = match wgl.latest_frame(&session_id) {
        Ok(opt) => opt,
        Err(_) => return empty_cors_response(StatusCode::NOT_FOUND),
    };

    let Some(frame) = frame_opt else {
        return Response::builder()
            .status(StatusCode::NO_CONTENT)
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, TAURI_ORIGIN)
            .header(
                header::ACCESS_CONTROL_EXPOSE_HEADERS,
                "X-Frame-Width, X-Frame-Height, X-Frame-Generation, X-Frame-Seq",
            )
            .header(header::CACHE_CONTROL, "no-store")
            .body(Vec::new())
            .unwrap_or_else(|_| empty_cors_response(StatusCode::INTERNAL_SERVER_ERROR));
    };

    let body = if request.method() == Method::HEAD {
        Vec::new()
    } else {
        (*frame.bgra).clone()
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, TAURI_ORIGIN)
        .header(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            "X-Frame-Width, X-Frame-Height, X-Frame-Generation, X-Frame-Seq",
        )
        .header("X-Frame-Width", frame.width.to_string())
        .header("X-Frame-Height", frame.height.to_string())
        .header("X-Frame-Generation", frame.generation.to_string())
        .header("X-Frame-Seq", frame.seq.to_string())
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .unwrap_or_else(|_| empty_cors_response(StatusCode::INTERNAL_SERVER_ERROR))
}

pub fn extract_artwork_key_from_uri(uri: &tauri::http::Uri) -> Option<String> {
    let raw_path = uri.path().trim_matches('/');
    let host = uri.host().unwrap_or("");
    let segments: Vec<&str> = raw_path.split('/').filter(|s| !s.is_empty()).collect();

    let key = match (host, segments.as_slice()) {
        ("image", [k]) => *k,
        (_, ["image", k]) => *k,
        (_, [k]) if is_valid_artwork_key(k) => *k,
        _ => return None,
    };

    if is_valid_artwork_key(key) {
        Some(key.to_string())
    } else {
        None
    }
}

pub fn extract_svframe_target_from_uri(
    uri: &tauri::http::Uri,
) -> Option<(String, Option<u64>, Option<u64>)> {
    let raw_path = uri.path().trim_matches('/');
    let host = uri.host().unwrap_or("");
    let segments: Vec<&str> = raw_path.split('/').filter(|s| !s.is_empty()).collect();

    let rest = if host == "session" {
        segments.as_slice()
    } else if segments.first().copied() == Some("session") {
        &segments[1..]
    } else {
        return None;
    };

    let session_id = (*rest.first()?).trim();
    if session_id.is_empty()
        || !session_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }

    let generation = rest.get(1).and_then(|s| s.parse::<u64>().ok());
    let seq = rest.get(2).and_then(|s| s.parse::<u64>().ok());
    if rest.len() > 3 {
        return None;
    }

    Some((session_id.to_string(), generation, seq))
}

fn empty_cors_response(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, TAURI_ORIGIN)
        .header(header::ACCESS_CONTROL_ALLOW_METHODS, "GET, HEAD, OPTIONS")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use sv_media::artwork_key;
    use sv_mpv::PowerSaveGuard;
    use tokio::sync::broadcast;

    fn parse_uri(raw: &str) -> tauri::http::Uri {
        match raw.parse() {
            Ok(u) => u,
            Err(err) => panic!("invalid test uri {raw}: {err}"),
        }
    }

    fn build_get_req(uri: String) -> Request<Vec<u8>> {
        match Request::builder().method(Method::GET).uri(uri).body(Vec::new()) {
            Ok(req) => req,
            Err(err) => panic!("failed to build test request: {err}"),
        }
    }

    #[test]
    fn artwork_uri_extracts_and_rejects_traversal() {
        let valid = artwork_key("https://example.com/poster.png");
        let uri1 = parse_uri(&format!("http://streamvault-artwork.localhost/image/{valid}"));
        assert_eq!(extract_artwork_key_from_uri(&uri1), Some(valid.clone()));

        let uri2 = parse_uri(&format!("streamvault-artwork://image/{valid}"));
        assert_eq!(extract_artwork_key_from_uri(&uri2), Some(valid.clone()));

        let bad_traversal = parse_uri("http://streamvault-artwork.localhost/image/../secret");
        assert_eq!(extract_artwork_key_from_uri(&bad_traversal), None);

        let bad_hex = parse_uri("http://streamvault-artwork.localhost/image/not-a-sha256");
        assert_eq!(extract_artwork_key_from_uri(&bad_hex), None);
    }

    #[test]
    fn svframe_uri_extracts_session_and_rejects_invalid_paths() {
        let uri1 = parse_uri("http://svframe.localhost/session/wgl-1/2/15");
        assert_eq!(
            extract_svframe_target_from_uri(&uri1),
            Some(("wgl-1".to_string(), Some(2), Some(15)))
        );

        let uri2 = parse_uri("svframe://session/wgl-2/1/1");
        assert_eq!(
            extract_svframe_target_from_uri(&uri2),
            Some(("wgl-2".to_string(), Some(1), Some(1)))
        );

        let bad = parse_uri("http://svframe.localhost/session/../evil");
        assert_eq!(extract_svframe_target_from_uri(&bad), None);
    }

    #[test]
    fn artwork_protocol_serves_cached_raster_with_cors_and_404_on_missing() {
        let dir = std::env::temp_dir().join(format!("sv-proto-art-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = ArtworkCache::new(dir.clone());
        let png_bytes = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00];
        let store_res = cache.store_validated_bytes("https://example.com/logo.png", &png_bytes);
        assert!(store_res.is_ok());
        let Ok((key, _)) = store_res else {
            return;
        };

        let ok_req = build_get_req(format!("http://streamvault-artwork.localhost/image/{key}"));
        let ok_resp = handle_artwork_protocol(&cache, &ok_req);
        assert_eq!(ok_resp.status(), StatusCode::OK);
        assert_eq!(
            ok_resp
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .and_then(|v| v.to_str().ok()),
            Some(TAURI_ORIGIN)
        );
        assert_eq!(
            ok_resp
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("image/png")
        );
        assert_eq!(ok_resp.body(), &png_bytes);

        let miss_req = build_get_req(format!(
            "http://streamvault-artwork.localhost/image/{}",
            "0".repeat(64)
        ));
        let miss_resp = handle_artwork_protocol(&cache, &miss_req);
        assert_eq!(miss_resp.status(), StatusCode::NOT_FOUND);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn svframe_protocol_returns_404_for_unknown_session() {
        let (tx, _) = broadcast::channel(8);
        let wgl = WglManager::new(tx, Arc::new(PowerSaveGuard::new()));
        let req = build_get_req("http://svframe.localhost/session/wgl-999/1/1".to_string());
        let resp = handle_frame_protocol(&wgl, &req);
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            resp.headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .and_then(|v| v.to_str().ok()),
            Some(TAURI_ORIGIN)
        );
    }
}
