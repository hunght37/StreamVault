use std::collections::BTreeMap;
use std::path::PathBuf;

use sv_mpv::{
    bounds_to_physical, build_mpv_args, build_session_init_options, build_tls_options,
    build_vlc_args, client_api_version, escape_mpv_header_value, extract_url_host,
    format_http_header_fields, is_forbidden_option_key, is_trusted_insecure_tls_host,
    parse_and_filter_extra_options, resolve_cacert_path, sanitize_cli_arguments, CssBounds,
    ExternalPlayerKind, ExternalPlayerLaunchRequest, ExternalPlayerManager, PhysicalBounds,
    PowerSaveGuard, EMBEDDED_MPV_FORBIDDEN_OPTION_KEYS, STREAMVAULT_MPV_PIPE_NAME,
};

#[test]
fn links_against_libmpv_2_dll() {
    let ver = client_api_version();
    assert!(ver > 0, "expected non-zero libmpv API version, got {ver}");
}

#[test]
fn bounds_to_physical_scales_and_rounds_edges_once() {
    // 100% scale, 100% zoom
    let css = CssBounds {
        x: 100.4,
        y: 50.4,
        width: 800.4,
        height: 450.4,
    };
    assert_eq!(
        bounds_to_physical(css, 1.0, 1.0),
        PhysicalBounds {
            x: 100,
            y: 50,
            width: 801,
            height: 451,
        }
    );

    // 125% display scale
    let p125 = bounds_to_physical(
        CssBounds {
            x: 60.0,
            y: 40.0,
            width: 1000.0,
            height: 562.5,
        },
        1.0,
        1.25,
    );
    assert_eq!(p125, PhysicalBounds { x: 75, y: 50, width: 1250, height: 703 });

    // 150% display scale + 110% zoom (scale = 1.65)
    let p150 = bounds_to_physical(
        CssBounds {
            x: 10.0,
            y: 20.0,
            width: 640.0,
            height: 360.0,
        },
        1.1,
        1.5,
    );
    assert_eq!(p150, PhysicalBounds { x: 17, y: 33, width: 1056, height: 594 });

    // 200% display scale
    let p200 = bounds_to_physical(
        CssBounds {
            x: 12.5,
            y: 8.5,
            width: 320.5,
            height: 180.5,
        },
        1.0,
        2.0,
    );
    assert_eq!(p200, PhysicalBounds { x: 25, y: 17, width: 641, height: 361 });

    // Minimum 1x1 clamp for tiny/zero bounds
    let tiny = bounds_to_physical(
        CssBounds {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: -5.0,
        },
        1.0,
        1.5,
    );
    assert_eq!(tiny.width, 1);
    assert_eq!(tiny.height, 1);
}

#[test]
fn escapes_http_header_fields_for_stalker_mag250_ua() {
    let mag_ua = "Mozilla/5.0 (QtEmbedded; U; Linux; C) AppleWebKit/533.3 (KHTML, like Gecko) MAG200 stbapp ver: 2 rev: 250 Safari/533.3";
    let escaped = escape_mpv_header_value(mag_ua);
    assert_eq!(
        escaped,
        "Mozilla/5.0 (QtEmbedded; U; Linux; C) AppleWebKit/533.3 (KHTML\\, like Gecko) MAG200 stbapp ver: 2 rev: 250 Safari/533.3"
    );

    let mut headers = BTreeMap::new();
    headers.insert("user-agent".to_string(), mag_ua.to_string());
    headers.insert("Referer".to_string(), "https://portal.example.test/c/\\path,1".to_string());
    headers.insert("Origin".to_string(), "https://portal.example.test".to_string());
    headers.insert("Cookie".to_string(), "secret=123".to_string()); // stripped by allowlist

    let formatted = format_http_header_fields(&headers).expect("formatted headers");
    assert!(formatted.contains("User-Agent: Mozilla/5.0"));
    assert!(formatted.contains("KHTML\\, like Gecko"));
    assert!(formatted.contains("Referer: https://portal.example.test/c/\\\\path\\,1"));
    assert!(formatted.contains("Origin: https://portal.example.test"));
    assert!(!formatted.contains("Cookie"));
    assert!(!formatted.contains("secret=123"));
}

#[test]
fn filters_all_forbidden_mpv_extra_options_case_insensitively() {
    for key in EMBEDDED_MPV_FORBIDDEN_OPTION_KEYS {
        assert!(is_forbidden_option_key(key));
        assert!(is_forbidden_option_key(&key.to_ascii_uppercase()));
        assert!(is_forbidden_option_key(&format!("--{key}")));
    }

    let raw = "\
# comment
--wid=12345
VO=null
force-window=yes
Input-Ipc-Server=\\\\.\\pipe\\evil
idle=no
keep-open=no
config=yes
include=/tmp/bad.conf
terminal=yes
cache=yes
demuxer-max-bytes=64MiB
broken-line-without-equals
empty-val=
";
    let filtered = parse_and_filter_extra_options(Some(raw));
    assert_eq!(filtered.rejected_forbidden.len(), 9);
    assert_eq!(
        filtered.allowed,
        vec![
            ("cache".to_string(), "yes".to_string()),
            ("demuxer-max-bytes".to_string(), "64MiB".to_string()),
        ]
    );
    assert_eq!(filtered.invalid_lines.len(), 2);
}

#[test]
fn resolves_cacert_and_applies_tls_policy_with_insecure_host_override() {
    let cacert = resolve_cacert_path(None).expect("workspace cacert.pem should resolve");
    assert!(cacert.is_file(), "cacert.pem must exist on disk: {cacert:?}");
    assert!(cacert.is_absolute());

    let trusted = vec![
        "selfsigned.example.test:8443".to_string(),
        "*.lab.example.test".to_string(),
        "tv.lab.example.test".to_string(),
    ];

    let normal_opts = build_tls_options("https://cdn.example.test/live.m3u8", &trusted, Some(&cacert));
    assert_eq!(
        normal_opts,
        vec![
            ("tls-verify", "yes".to_string()),
            ("tls-ca-file", cacert.to_string_lossy().into_owned()),
        ]
    );

    assert!(is_trusted_insecure_tls_host(
        "https://SELFSIGNED.EXAMPLE.TEST/stream.ts",
        &trusted
    ));
    assert!(is_trusted_insecure_tls_host(
        "https://tv.lab.example.test:8080/live/1",
        &trusted
    ));
    assert!(!is_trusted_insecure_tls_host(
        "https://other.lab.example.test:8080/live/1",
        &trusted
    ));
    assert_eq!(extract_url_host("https://[::1]:8443/a"), Some("::1".to_string()));

    let insecure_opts = build_tls_options("https://tv.lab.example.test/live.ts", &trusted, Some(&cacert));
    assert_eq!(insecure_opts, vec![("tls-verify", "no".to_string())]);

    let wildcard_rejected_opts =
        build_tls_options("https://other.lab.example.test/live.ts", &trusted, Some(&cacert));
    assert_eq!(
        wildcard_rejected_opts,
        vec![
            ("tls-verify", "yes".to_string()),
            ("tls-ca-file", cacert.to_string_lossy().into_owned()),
        ]
    );

    let (init_opts, _) = build_session_init_options(None, Some(&cacert), Some("network-timeout=20\nwid=1"));
    assert!(init_opts.contains(&("hwdec".to_string(), "auto-safe".to_string())));
    assert!(init_opts.contains(&("network-timeout".to_string(), "10".to_string())));
    assert!(init_opts.contains(&(
        "demuxer-lavf-o".to_string(),
        "reconnect=1,reconnect_delay_max=5".to_string()
    )));
    assert!(init_opts.contains(&("network-timeout".to_string(), "20".to_string())));
    assert!(!init_opts.iter().any(|(k, _)| k == "wid"));

    // Custom override path
    let override_path = PathBuf::from(&cacert);
    assert_eq!(resolve_cacert_path(Some(&override_path)), Some(cacert));
}

#[test]
fn external_player_args_sanitization_and_validation() {
    let args = sanitize_cli_arguments("  --mute=yes \r\n\0--loop=inf\n  \n--volume=75 ");
    assert_eq!(args, vec!["--mute=yes", "--loop=inf", "--volume=75"]);

    let mut headers = BTreeMap::new();
    headers.insert(
        "User-Agent".to_string(),
        "Mozilla/5.0 (KHTML, like Gecko) MAG250".to_string(),
    );
    let req = ExternalPlayerLaunchRequest {
        player: Some(ExternalPlayerKind::Mpv),
        executable_path: "C:\\Program Files\\mpv\\mpv.exe".to_string(),
        stream_url: "https://stream.example.test/live.m3u8".to_string(),
        title: "Test Channel".to_string(),
        headers: headers.clone(),
        extra_arguments: "--ytdl=no\n--profile=fast".to_string(),
        reuse_instance: true,
        start_seconds: Some(42.5),
        hwdec: Some("auto-safe".to_string()),
        ..Default::default()
    };

    let mpv_args = build_mpv_args(&req, &headers);
    assert!(mpv_args.contains(&format!("--input-ipc-server={STREAMVAULT_MPV_PIPE_NAME}")));
    assert!(mpv_args.contains(&"--hwdec=auto-safe".to_string()));
    assert!(mpv_args.contains(&"--start=42.500".to_string()));
    assert!(mpv_args
        .iter()
        .any(|a| a.starts_with("--http-header-fields=") && a.contains("KHTML\\, like Gecko")));
    assert_eq!(mpv_args.last().map(String::as_str), Some("https://stream.example.test/live.m3u8"));

    let vlc_args = build_vlc_args(&req, &headers);
    assert!(vlc_args.contains(&"--one-instance".to_string()));
    assert!(vlc_args.contains(&"--start-time=43".to_string()));

    let mgr = ExternalPlayerManager::new();
    let bad_url = mgr.launch_external_player(ExternalPlayerLaunchRequest {
        stream_url: "file:///C:/Windows/win.ini".to_string(),
        executable_path: "mpv.exe".to_string(),
        ..Default::default()
    });
    assert!(bad_url.is_err());

    let bad_exe = mgr.launch_external_player(ExternalPlayerLaunchRequest {
        stream_url: "https://stream.example.test/live.m3u8".to_string(),
        executable_path: "   ".to_string(),
        ..Default::default()
    });
    assert!(bad_exe.is_err());
}

#[test]
fn power_save_guard_toggles_and_drops_cleanly() {
    let guard = PowerSaveGuard::new();
    assert!(!guard.is_active());
    guard.set_active(true);
    std::thread::sleep(std::time::Duration::from_millis(25));
    assert!(guard.is_active());
    guard.set_active(false);
    std::thread::sleep(std::time::Duration::from_millis(25));
    assert!(!guard.is_active());
    guard.set_active(true);
    drop(guard);
}
