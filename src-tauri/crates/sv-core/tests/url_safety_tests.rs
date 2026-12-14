use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use sv_core::url_safety::{
    assert_ip_allowed, assert_redirect_url_allowed, assert_remote_url_allowed,
    assert_remote_url_allowed_with_resolver, UrlSafetyPolicy,
};
use url::Url;

#[test]
fn rejects_non_http_schemes_and_local_hostnames() {
    let strict = UrlSafetyPolicy::strict();

    for bad in [
        "file:///C:/Windows/System32/drivers/etc/hosts",
        "ftp://example.test/file.m3u",
        "javascript:alert(1)",
        "http://localhost/api",
        "https://sub.localhost./api",
        "not a url",
    ] {
        assert!(
            assert_remote_url_allowed(bad, &strict).is_err(),
            "expected {bad} to be rejected"
        );
    }
}

#[test]
fn blocks_private_reserved_ipv4_and_ipv6_ranges() {
    let strict = UrlSafetyPolicy::strict();

    let blocked_v4 = [
        "0.0.0.0",
        "10.0.0.1",
        "100.64.0.1",
        "127.0.0.1",
        "169.254.169.254",
        "172.16.0.1",
        "172.31.255.254",
        "192.0.0.1",
        "192.168.1.1",
        "198.18.0.1",
        "224.0.0.1",
        "255.255.255.255",
    ];
    for raw in blocked_v4 {
        let ip: IpAddr = raw.parse().expect("valid v4");
        assert!(assert_ip_allowed(ip, &strict).is_err(), "expected {raw} blocked");
        let url = format!("http://{raw}/stream");
        assert!(
            assert_remote_url_allowed(&url, &strict).is_err(),
            "expected {url} blocked"
        );
    }

    let blocked_v6 = [
        "::",
        "::1",
        "fc00::1",
        "fd12:3456:789a::1",
        "fe80::1",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "::ffff:169.254.169.254",
    ];
    for raw in blocked_v6 {
        let ip: IpAddr = raw.parse().expect("valid v6");
        assert!(assert_ip_allowed(ip, &strict).is_err(), "expected {raw} blocked");
        let url = format!("http://[{raw}]/stream");
        assert!(
            assert_remote_url_allowed(&url, &strict).is_err(),
            "expected {url} blocked"
        );
    }
}

#[test]
fn allows_public_ips_and_resolved_public_dns() {
    let strict = UrlSafetyPolicy::strict();

    assert!(assert_ip_allowed(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), &strict).is_ok());
    assert!(assert_ip_allowed(
        IpAddr::V6("2606:4700:4700::1111".parse::<Ipv6Addr>().expect("v6")),
        &strict
    )
    .is_ok());

    assert!(assert_remote_url_allowed("https://1.1.1.1/epg.xml", &strict).is_ok());

    let resolved_public = assert_remote_url_allowed_with_resolver(
        "https://cdn.example.invalid/live.m3u8",
        &strict,
        |_, _| Ok(vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))]),
    );
    assert!(resolved_public.is_ok());

    let resolved_private = assert_remote_url_allowed_with_resolver(
        "https://rebind.example.invalid/live.m3u8",
        &strict,
        |_, _| Ok(vec![IpAddr::V4(Ipv4Addr::new(10, 0, 0, 8))]),
    );
    assert!(resolved_private.is_err());
}

#[test]
fn private_policy_allows_lan_but_cross_origin_redirect_must_stay_public() {
    let allow_private = UrlSafetyPolicy::allow_private();
    let initial = assert_remote_url_allowed("http://192.168.1.50:8080/epg.xml", &allow_private)
        .expect("trusted LAN url allowed");

    assert!(
        assert_redirect_url_allowed(&initial, "/epg-v2.xml", &allow_private).is_ok(),
        "same-origin redirect allowed"
    );
    assert!(
        assert_redirect_url_allowed(&initial, "http://127.0.0.1:9000/secret", &allow_private)
            .is_err(),
        "cross-origin redirect to private network must fail"
    );
    assert!(
        assert_redirect_url_allowed(&initial, "https://1.1.1.1/public-epg.xml", &allow_private)
            .is_ok(),
        "cross-origin redirect to public IP allowed"
    );
    let _ = Url::parse("https://1.1.1.1/").expect("url");
}
