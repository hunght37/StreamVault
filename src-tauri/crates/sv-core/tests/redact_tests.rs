use serde_json::json;
use sv_core::redact::{redact_error, redact_url, redact_value, REDACTED_VALUE};

#[test]
fn redact_url_strips_userinfo_masks_xtream_and_redacts_query() {
    let raw = "https://alice:hunter2@panel.example.test:8443/live/bob/s3cr3t/123.ts?token=abc&api_key=k99&channel=news";
    let redacted = redact_url(raw);

    assert!(!redacted.contains("alice"));
    assert!(!redacted.contains("hunter2"));
    assert!(!redacted.contains("bob"));
    assert!(!redacted.contains("s3cr3t"));
    assert!(!redacted.contains("abc"));
    assert!(!redacted.contains("k99"));
    assert!(redacted.contains("channel=news"));
    assert!(redacted.contains(&format!("/live/{REDACTED_VALUE}/{REDACTED_VALUE}/123.ts")));
    assert!(redacted.contains(&format!("token={REDACTED_VALUE}")));
    assert!(redacted.contains(&format!("api_key={REDACTED_VALUE}")));
}

#[test]
fn redact_url_handles_movie_series_timeshift_and_double_encoding() {
    for kind in ["movie", "series", "timeshift"] {
        let raw = format!("http://example.test/{kind}/user1/pass1/999.mp4?password=pw");
        let redacted = redact_url(&raw);
        assert!(!redacted.contains("user1"));
        assert!(!redacted.contains("pass1"));
        assert!(!redacted.contains("=pw"));
        assert!(redacted.contains(&format!("/{kind}/{REDACTED_VALUE}/{REDACTED_VALUE}/999.mp4")));
    }

    let encoded = "http://example.test/%256Cive/joe%2Fx/p%2561ss/42.m3u8?%2570assword=xyz&mac=00:1A:79:11:22:33&sn=SN1&deviceid=D1&signature=S1&prehash=H1";
    let redacted = redact_url(encoded);
    assert!(!redacted.contains("joe"));
    assert!(!redacted.contains("xyz"));
    assert!(!redacted.contains("00:1A:79"));
    assert!(!redacted.contains("SN1"));
    assert!(!redacted.contains("D1"));
    assert!(!redacted.contains("S1"));
    assert!(!redacted.contains("H1"));
}

#[test]
fn redact_value_caps_depth_and_masks_sensitive_keys_and_suffixes() {
    let input = json!({
        "password": "secret",
        "portalToken": "tok-123",
        "stalkerDeviceId1": "dev-1",
        "nested": {
            "user_api_key": "key-1",
            "url": "http://u:p@example.test/player_api.php?passwd=123",
            "safe": "hello"
        },
        "deep": { "a": { "b": { "c": { "d": { "e": { "f": "too-deep" } } } } } }
    });

    let out = redact_value(&input);
    assert_eq!(out["password"], REDACTED_VALUE);
    assert_eq!(out["portalToken"], REDACTED_VALUE);
    assert_eq!(out["stalkerDeviceId1"], REDACTED_VALUE);
    assert_eq!(out["nested"]["user_api_key"], REDACTED_VALUE);
    assert_eq!(out["nested"]["safe"], "hello");

    let nested_url = out["nested"]["url"].as_str().expect("string");
    assert!(!nested_url.contains("u:p"));
    assert!(!nested_url.contains("123"));
    assert!(nested_url.contains(REDACTED_VALUE));

    assert_eq!(
        out["deep"]["a"]["b"]["c"]["d"]["e"],
        json!("[MaxDepth]")
    );
}

#[test]
fn redact_error_masks_embedded_urls_pairs_and_truncates() {
    let msg = "Request failed for https://usr:pwd@host.example/live/u/p/1.ts with Authorization: Bearer secret-jwt; token=tok99";
    let clean = redact_error(msg);
    assert!(!clean.contains("usr"));
    assert!(!clean.contains("pwd"));
    assert!(!clean.contains("secret-jwt"));
    assert!(!clean.contains("tok99"));
    assert!(clean.contains(REDACTED_VALUE));

    let long = "x".repeat(2500);
    let truncated = redact_error(&long);
    assert!(truncated.ends_with("[Truncated 500 chars]"));
}
