use std::net::IpAddr;

use sv_core::{
    assert_remote_url_allowed_with_resolver, redact_value, Playlist, PlaylistType, UrlSafetyPolicy,
    REDACTED_VALUE,
};

#[test]
fn ssrf_blocks_ipv4_numeric_aliases_cgnat_and_ipv6_transition_addresses() {
    let strict = UrlSafetyPolicy::strict();
    let resolve_public = |_: &str, _: u16| Ok(vec!["93.184.216.34".parse::<IpAddr>().unwrap()]);

    // Existing IPv4 numeric aliases & CGNAT bounds that must remain blocked
    for blocked_url in [
        "http://0/stream",
        "http://2130706433/stream",
        "http://0177.0.0.1/stream",
        "http://0x7f000001/stream",
        "http://127.1/stream",
        "http://100.127.255.254/stream",
        "http://[::ffff:7f00:1]/stream",
        "http://[::ffff:100.64.0.1]/stream",
        "http://[::127.0.0.1]/stream",
        "http://localhost./stream",
        // IPv6 transition & deprecated site-local addresses wrapping private/loopback IPv4
        "http://[64:ff9b::127.0.0.1]/stream",
        "http://[64:ff9b::10.0.0.1]/stream",
        "http://[2002:7f00:0001::]/stream",
        "http://[2001:0000:4136:e378:8000:63bf:3fff:fdd2]/stream",
        "http://[fec0::1]/stream",
    ] {
        assert!(
            assert_remote_url_allowed_with_resolver(blocked_url, &strict, resolve_public).is_err(),
            "SSRF guard must block {blocked_url}"
        );
    }

    // Outside CGNAT (100.64.0.0/10) must be allowed
    assert!(
        assert_remote_url_allowed_with_resolver("http://100.63.255.254/stream", &strict, resolve_public)
            .is_ok()
    );
    assert!(
        assert_remote_url_allowed_with_resolver("http://100.128.0.1/stream", &strict, resolve_public)
            .is_ok()
    );
}

#[test]
fn redact_value_masks_stalker_session_identity_credentials() {
    let pl = Playlist {
        id: "pl-stalker".into(),
        title: "Stalker".into(),
        playlist_type: Some(PlaylistType::Stalker),
        portal_url: Some("http://portal.example.invalid/c/".into()),
        mac_address: Some("00:1A:79:AA:BB:CC".into()),
        username: Some("alice_user".into()),
        password: Some("super_secret_pw_99".into()),
        stalker_token: Some("tok_secret_123".into()),
        stalker_session_identity: Some(
            r#"["http://portal.example.invalid/c","[\"00:1A:79:AA:BB:CC\",\"\",\"\",\"\",\"\",\"\"]","alice_user","super_secret_pw_99"]"#
                .into(),
        ),
        ..Default::default()
    };

    let val = serde_json::to_value(&pl).expect("serialize playlist");
    let redacted = redact_value(&val);
    let dumped = redacted.to_string();

    assert_eq!(redacted["password"], REDACTED_VALUE);
    assert_eq!(redacted["username"], REDACTED_VALUE);
    assert_eq!(redacted["macAddress"], REDACTED_VALUE);
    assert!(
        !dumped.contains("super_secret_pw_99")
            && !dumped.contains("alice_user")
            && !dumped.contains("00:1A:79:AA:BB:CC"),
        "redact_value leaked credentials in stalkerSessionIdentity: {dumped}"
    );
}
