use std::sync::Arc;

use sv_mpv::{
    build_session_init_options_with_reconnect, build_tls_options, bounds_to_physical,
    is_trusted_insecure_tls_host, parse_and_filter_extra_options, resolve_cacert_path, CssBounds,
    FrameRing, MpvCommand, MpvSessionConfig, NativeHwndHost, ParentHwnd, PhysicalBounds,
    PowerSaveGuard, WglContext, WglManager,
};

#[cfg(windows)]
fn with_hidden_test_parent<F: FnOnce(ParentHwnd)>(f: F) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, WNDCLASSEXW,
        WS_OVERLAPPEDWINDOW,
    };

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let cname = wide("StreamVaultChallengerParent");
    let title = wide("Challenger Parent");
    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(DefWindowProcW),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: cname.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    unsafe { RegisterClassExW(&raw const wc) };

    let hwnd = unsafe {
        CreateWindowExW(
            0,
            cname.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            1280,
            720,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        )
    };
    assert!(!hwnd.is_null(), "failed to create test parent HWND");
    let parent = ParentHwnd::from_raw(hwnd as isize).expect("non-zero parent HWND");
    f(parent);
    unsafe { DestroyWindow(hwnd) };
}

#[test]
fn bounds_to_physical_fractional_dpr_seam_and_nonfinite_clamping() {
    // Adjacent panels at 125%, 133.33%, 150%, 175%, 225% must never open 1px seams.
    for (zoom, dpr) in [(1.0, 1.25), (1.0, 1.3333333), (1.1, 1.5), (1.0, 1.75), (1.0, 2.25)] {
        let left_panel = bounds_to_physical(
            CssBounds {
                x: 10.3,
                y: 20.7,
                width: 240.35,
                height: 300.4,
            },
            zoom,
            dpr,
        );
        let right_panel = bounds_to_physical(
            CssBounds {
                x: 10.3 + 240.35,
                y: 20.7,
                width: 400.35,
                height: 300.4,
            },
            zoom,
            dpr,
        );
        assert_eq!(
            left_panel.x + left_panel.width,
            right_panel.x,
            "adjacent panels must meet without 1px gap at zoom={zoom}, dpr={dpr}"
        );
    }

    // Non-finite inputs and invalid scale factors must clamp safely without panic.
    let weird = bounds_to_physical(
        CssBounds {
            x: f64::NAN,
            y: f64::INFINITY,
            width: f64::NEG_INFINITY,
            height: 0.2,
        },
        f64::NAN,
        -2.0,
    );
    assert_eq!(weird.x, 0);
    assert_eq!(weird.y, 0);
    assert!(weird.width >= 1);
    assert!(weird.height >= 1);
}

#[cfg(windows)]
#[test]
fn native_hwnd_bounds_update_while_hidden_preserves_hidden_state() {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongW, GWL_STYLE, WS_VISIBLE};

    with_hidden_test_parent(|parent| {
        let mut host = NativeHwndHost::new(
            parent,
            PhysicalBounds {
                x: 0,
                y: 0,
                width: 640,
                height: 360,
            },
        )
        .expect("create host");
        let child = host.hwnd_raw() as HWND;

        host.set_hidden(true).expect("hide");
        assert!(host.is_hidden());
        assert_eq!((unsafe { GetWindowLongW(child, GWL_STYLE) } as u32) & WS_VISIBLE, 0);

        // Resizing while a modal is open must NOT re-expose the child HWND.
        host.set_bounds(PhysicalBounds {
            x: 10,
            y: 10,
            width: 800,
            height: 450,
        })
        .expect("set_bounds while hidden");
        assert!(host.is_hidden());
        assert_eq!((unsafe { GetWindowLongW(child, GWL_STYLE) } as u32) & WS_VISIBLE, 0);

        host.set_hidden(false).expect("show");
        assert!(!host.is_hidden());
        assert_ne!((unsafe { GetWindowLongW(child, GWL_STYLE) } as u32) & WS_VISIBLE, 0);

        host.destroy();
        assert!(host.set_hidden(true).is_err());
        assert!(host.set_bounds(PhysicalBounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        }).is_err());
    });
}

#[test]
fn frame_ring_rejects_mismatched_dimensions_and_resets_after_resize() {
    let ring = FrameRing::new(0, 0);
    assert_eq!(ring.target_dimensions(), (1, 1));

    // Mismatched write dimensions must be rejected.
    assert!(ring.write_frame(16, 16, |_| true).is_none());

    // Valid write publishes frame under generation 1.
    let (g1, s1) = ring
        .write_frame(1, 1, |buf| {
            buf.copy_from_slice(&[10, 20, 30, 255]);
            true
        })
        .expect("write generation 1");
    assert_eq!(g1, 1);
    assert_eq!(s1, 1);
    assert!(ring.read_latest().is_some());
    assert!(ring.read_if_newer(s1).is_none());

    // Resize mid-flight invalidates stale generation frames on read_latest().
    let g2 = ring.resize(64, 36);
    assert_eq!(g2, 2);
    assert!(ring.read_latest().is_none());

    // Resize mid-write (inside fill callback) must abort publication.
    let aborted = ring.write_frame(64, 36, |_| {
        ring.resize(80, 45);
        true
    });
    assert!(aborted.is_none());
}

#[test]
fn extra_options_rejects_nul_control_and_single_dash_forbidden_variants() {
    let parsed = parse_and_filter_extra_options(Some(
        "wid=1\n\
         --INCLUDE=C:\\evil.conf\n\
         --input-ipc-server=\\\\.\\pipe\\x\n\
         -wid=1\n\
         cache=yes\0extra\n\
         demuxer-max-bytes=32MiB",
    ));
    assert!(parsed.rejected_forbidden.contains(&"wid".to_string()));
    assert!(parsed.rejected_forbidden.contains(&"include".to_string()));
    assert!(parsed
        .rejected_forbidden
        .contains(&"input-ipc-server".to_string()));
    assert_eq!(
        parsed.allowed,
        vec![("demuxer-max-bytes".to_string(), "32MiB".to_string())]
    );
}

#[test]
fn tls_trusted_hosts_rejects_wildcard_tld_apex_and_backslash_authority_bypass() {
    let cacert = resolve_cacert_path(None).expect("workspace cacert.pem");

    // 1. Backslash authority confusion:
    // `url::Url::parse("https://victim.example\\@trusted.example/live.m3u8")` resolves host = `victim.example`,
    // so `trusted.example` in `trustedInsecureTlsHosts` MUST NOT disable TLS verification for `victim.example`.
    let trusted_exact = vec!["trusted.example".to_string()];
    assert!(
        !is_trusted_insecure_tls_host(
            "https://victim.example\\@trusted.example/live.m3u8",
            &trusted_exact
        ),
        "backslash authority confusion bypassed host match"
    );

    // 2. TLD-wide wildcard must NEVER disable TLS verification for arbitrary domains.
    let trusted_tld = vec!["*.com".to_string(), "*.".to_string(), "*".to_string()];
    assert!(
        !is_trusted_insecure_tls_host("https://arbitrary-bank.com/stream.m3u8", &trusted_tld),
        "TLD wildcard *.com must not disable TLS verification"
    );

    // 3. Wildcard `*.lab.example.test` must NOT match apex `lab.example.test` or deep subdomains.
    let trusted_wild = vec!["*.lab.example.test".to_string()];
    assert!(
        !is_trusted_insecure_tls_host("https://lab.example.test/live.m3u8", &trusted_wild),
        "*.lab.example.test must not match apex domain lab.example.test"
    );

    let opts = build_tls_options(
        "https://victim.example\\@trusted.example/live.m3u8",
        &trusted_exact,
        Some(&cacert),
    );
    assert!(opts.iter().any(|(k, v)| *k == "tls-verify" && v == "yes"));
}

#[test]
fn auto_reconnect_flag_controls_demuxer_lavf_reconnect_option() {
    let (opts_on, _) = build_session_init_options_with_reconnect(None, None, None, true);
    assert!(opts_on.iter().any(|(k, v)| {
        k == "demuxer-lavf-o" && v.contains("reconnect=1")
    }));

    let (opts_off, _) = build_session_init_options_with_reconnect(None, None, None, false);
    assert!(
        !opts_off.iter().any(|(k, _)| k == "demuxer-lavf-o"),
        "auto_reconnect = false must omit demuxer-lavf-o=reconnect=1..."
    );
}

#[test]
fn wgl_manager_mutes_slots_when_active_audio_none_and_dispose_all_cleans_up() {
    if WglContext::create_offscreen(64, 64).is_err() {
        // Headless host without OpenGL ICD: cannot construct WGL sessions.
        return;
    }

    let (tx, _) = tokio::sync::broadcast::channel(16);
    let mgr = WglManager::new(tx, Arc::new(PowerSaveGuard::new()));

    let s1 = mgr
        .create_wgl_session(
            CssBounds {
                x: 0.0,
                y: 0.0,
                width: 160.0,
                height: 90.0,
            },
            1.0,
            1.0,
            MpvSessionConfig::default(),
            Some(1),
        )
        .expect("create wgl slot 1");
    let s2 = mgr
        .create_wgl_session(
            CssBounds {
                x: 160.0,
                y: 0.0,
                width: 160.0,
                height: 90.0,
            },
            1.0,
            1.0,
            MpvSessionConfig::default(),
            Some(2),
        )
        .expect("create wgl slot 2");

    // When active_audio_slot is None, newly registered multiview slots must be muted.
    let snap1 = mgr
        .command(&s1.session_id, &MpvCommand::SetVolume { volume: 60.0 })
        .expect("query slot 1 snapshot");
    let snap2 = mgr
        .command(&s2.session_id, &MpvCommand::SetVolume { volume: 60.0 })
        .expect("query slot 2 snapshot");
    assert!(snap1.muted, "slot 1 must be muted when active_audio_slot is None");
    assert!(snap2.muted, "slot 2 must be muted when active_audio_slot is None");

    mgr.dispose_all();
    assert!(
        mgr.latest_frame(&s1.session_id).is_err(),
        "dispose_all must remove slot 1 session"
    );
    assert!(
        mgr.latest_frame(&s2.session_id).is_err(),
        "dispose_all must remove slot 2 session"
    );
}
