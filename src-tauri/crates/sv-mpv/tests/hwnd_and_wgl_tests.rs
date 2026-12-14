use std::sync::Arc;
use std::thread;

use sv_mpv::{
    CssBounds, FrameRing, MpvCommand, MpvManager, MpvPictureAdjustments, MpvSessionConfig,
    MpvSessionStatus, MultiviewRegistry, NativeHwndHost, ParentHwnd, PhysicalBounds,
    PowerSaveGuard, WglContext, WglManager, WglOffscreenSession,
};

#[cfg(windows)]
fn with_hidden_test_parent<F: FnOnce(ParentHwnd)>(f: F) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, WNDCLASSEXW,
        WS_OVERLAPPEDWINDOW,
    };

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let cname = wide("StreamVaultTestParent");
    let title = wide("Test Parent");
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

#[cfg(windows)]
#[test]
fn native_hwnd_host_create_hide_show_bounds_and_destroy() {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, GetWindowRect, IsWindow, SendMessageW, GWL_EXSTYLE, GWL_STYLE,
        HTTRANSPARENT, WM_ERASEBKGND, WM_NCHITTEST, WS_CHILD, WS_EX_TRANSPARENT, WS_VISIBLE,
    };

    with_hidden_test_parent(|parent| {
        let mut host = NativeHwndHost::new(
            parent,
            PhysicalBounds {
                x: 20,
                y: 30,
                width: 640,
                height: 360,
            },
        )
        .expect("create NativeHwndHost");

        let child = host.hwnd_raw() as HWND;
        assert_ne!(unsafe { IsWindow(child) }, 0);

        let style = unsafe { GetWindowLongW(child, GWL_STYLE) } as u32;
        let ex_style = unsafe { GetWindowLongW(child, GWL_EXSTYLE) } as u32;
        assert_ne!(style & WS_CHILD, 0, "expected WS_CHILD");
        assert_ne!(ex_style & WS_EX_TRANSPARENT, 0, "expected WS_EX_TRANSPARENT");

        assert_eq!(
            unsafe { SendMessageW(child, WM_NCHITTEST, 0, 0) },
            HTTRANSPARENT as isize
        );
        assert_eq!(unsafe { SendMessageW(child, WM_ERASEBKGND, 0, 0) }, 1);

        // Toggle hide / show (check child's own WS_VISIBLE style bit since test parent is hidden)
        host.set_hidden(true).expect("hide");
        assert!(host.is_hidden());
        assert_eq!((unsafe { GetWindowLongW(child, GWL_STYLE) } as u32) & WS_VISIBLE, 0);

        host.set_hidden(false).expect("show");
        assert!(!host.is_hidden());
        assert_ne!((unsafe { GetWindowLongW(child, GWL_STYLE) } as u32) & WS_VISIBLE, 0);

        // Resize bounds
        host.set_bounds(PhysicalBounds {
            x: 10,
            y: 15,
            width: 960,
            height: 540,
        })
        .expect("set_bounds");
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        assert_ne!(unsafe { GetWindowRect(child, &raw mut rect) }, 0);
        assert_eq!(rect.right - rect.left, 960);
        assert_eq!(rect.bottom - rect.top, 540);

        host.destroy();
        assert_eq!(unsafe { IsWindow(child) }, 0);
    });
}

#[cfg(windows)]
#[test]
fn mpv_manager_hwnd_session_commands_and_dispose() {
    with_hidden_test_parent(|parent| {
        let mgr = MpvManager::new();
        let mut rx = mgr.subscribe_snapshots();

        let snap = mgr
            .create_hwnd_session(
                parent,
                CssBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 640.0,
                    height: 360.0,
                },
                1.0,
                1.25,
                MpvSessionConfig {
                    title: "Test Session".to_string(),
                    initial_volume: 70.0,
                    extra_options: Some("wid=42\nvo=null\ncache=yes".to_string()),
                    ..Default::default()
                },
            )
            .expect("create_hwnd_session");

        assert_eq!(snap.status, MpvSessionStatus::Idle);
        assert_eq!(snap.rejected_option_keys, vec!["wid".to_string(), "vo".to_string()]);

        let updated = mgr
            .command(&snap.session_id, MpvCommand::SetVolume { volume: 45.0 })
            .expect("SetVolume");
        assert!((updated.volume - 45.0).abs() < 0.01);

        let muted = mgr
            .command(&snap.session_id, MpvCommand::SetMuted { muted: true })
            .expect("SetMuted");
        assert!(muted.muted);

        mgr.command(&snap.session_id, MpvCommand::SetSpeed { speed: 1.5 })
            .expect("SetSpeed");
        mgr.command(&snap.session_id, MpvCommand::SetAspect { aspect: "16:9".to_string() })
            .expect("SetAspect");
        mgr.command(&snap.session_id, MpvCommand::SetDeinterlace { enabled: true })
            .expect("SetDeinterlace");
        mgr.command(
            &snap.session_id,
            MpvCommand::SetPictureAdjustments {
                values: MpvPictureAdjustments {
                    brightness: 10,
                    contrast: -5,
                    saturation: 15,
                    gamma: 0,
                    hue: 5,
                },
            },
        )
        .expect("SetPictureAdjustments");

        mgr.set_hidden(&snap.session_id, true).expect("hide");
        mgr.set_bounds(
            &snap.session_id,
            CssBounds {
                x: 10.0,
                y: 10.0,
                width: 800.0,
                height: 450.0,
            },
            1.0,
            1.5,
        )
        .expect("set_bounds");
        mgr.set_hidden(&snap.session_id, false).expect("show");

        let latest = mgr.snapshot(&snap.session_id).expect("snapshot");
        assert_eq!(latest.session_id, snap.session_id);
        assert!(rx.try_recv().is_ok());

        mgr.dispose_session(&snap.session_id).expect("dispose");
        assert!(mgr.snapshot(&snap.session_id).is_err());
    });
}

#[test]
fn wgl_context_offscreen_handles_host_gracefully() {
    match WglContext::create_offscreen(128, 72) {
        Ok(mut ctx) => {
            assert_eq!(ctx.dimensions(), (128, 72));
            assert!(ctx.fbo_id() > 0);
            ctx.make_current().expect("make_current");
            ctx.clear_rgba(0.25, 0.5, 0.75, 1.0);
            let mut bgra = Vec::new();
            ctx.read_bgra_into(&mut bgra).expect("read_bgra_into");
            assert_eq!(bgra.len(), 128 * 72 * 4);
            // GL_RGBA8 -> GL_BGRA: B ~ 191, G ~ 128, R ~ 64, A = 255
            assert!((bgra[0] as i32 - 191).abs() <= 2);
            assert!((bgra[1] as i32 - 128).abs() <= 2);
            assert!((bgra[2] as i32 - 64).abs() <= 2);
            assert_eq!(bgra[3], 255);

            ctx.resize(256, 144).expect("resize");
            assert_eq!(ctx.dimensions(), (256, 144));
            ctx.read_bgra_into(&mut bgra).expect("read_bgra_into after resize");
            assert_eq!(bgra.len(), 256 * 144 * 4);

            // Also verify WglOffscreenSession lifecycle when WGL is available
            let (tx, _) = tokio::sync::broadcast::channel(16);
            let mut wgl_sess = WglOffscreenSession::create(
                "wgl-test-1".to_string(),
                CssBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 320.0,
                    height: 180.0,
                },
                1.0,
                1.0,
                MpvSessionConfig::default(),
                tx,
                None,
            )
            .expect("WglOffscreenSession::create");
            let gen = wgl_sess.resize(
                CssBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 400.0,
                    height: 225.0,
                },
                1.0,
                1.25,
            );
            assert!(gen >= 2);
            wgl_sess.set_visible(false);
            wgl_sess.set_visible(true);
            wgl_sess.dispose();

            // Verify WglManager multiview slot audio switching
            let (tx2, _) = tokio::sync::broadcast::channel(16);
            let wgl_mgr = WglManager::new(tx2, Arc::new(PowerSaveGuard::new()));
            let s1 = wgl_mgr
                .create_wgl_session(
                    CssBounds { x: 0.0, y: 0.0, width: 160.0, height: 90.0 },
                    1.0,
                    1.0,
                    MpvSessionConfig::default(),
                    Some(1),
                )
                .expect("wgl slot 1");
            let s2 = wgl_mgr
                .create_wgl_session(
                    CssBounds { x: 160.0, y: 0.0, width: 160.0, height: 90.0 },
                    1.0,
                    1.0,
                    MpvSessionConfig::default(),
                    Some(2),
                )
                .expect("wgl slot 2");
            wgl_mgr.set_audio_slot(Some(2)).expect("unmute slot 2");
            assert!(!wgl_mgr.command(&s2.session_id, &MpvCommand::SetMuted { muted: false }).unwrap().muted);
            wgl_mgr.set_audio_slot(Some(1)).expect("switch audio to slot 1");
            wgl_mgr.dispose_session(&s1.session_id).expect("dispose s1");
            wgl_mgr.dispose_session(&s2.session_id).expect("dispose s2");
        }
        Err(err) => {
            // Headless / CI VMs without OpenGL ICD return a structured error rather than panicking.
            let msg = err.to_string();
            eprintln!("WglContext::create_offscreen unavailable on host: {msg}");
            assert!(!msg.is_empty());
        }
    }
}

#[test]
fn frame_ring_concurrent_resize_never_tears_or_mixes_dimensions() {
    let ring = Arc::new(FrameRing::new(64, 64));
    let sizes = [(64u32, 64u32), (128, 72), (192, 108), (320, 180)];

    let writer_ring = Arc::clone(&ring);
    let writer = thread::spawn(move || {
        for i in 0..400u32 {
            let (w, h) = sizes[(i as usize / 25) % sizes.len()];
            if i % 25 == 0 {
                writer_ring.resize(w, h);
            }
            let marker = (i & 0xFF) as u8;
            let _ = writer_ring.write_frame(w, h, |buf| {
                buf.fill(marker);
                true
            });
        }
    });

    let mut readers = Vec::new();
    for _ in 0..2 {
        let r = Arc::clone(&ring);
        readers.push(thread::spawn(move || {
            let mut last_gen = 0u64;
            let mut last_seq = 0u64;
            for _ in 0..800 {
                if let Some(frame) = r.read_if_newer(last_seq) {
                    assert_eq!(
                        frame.bgra.len(),
                        (frame.width as usize) * (frame.height as usize) * 4,
                        "frame length must match reported dimensions"
                    );
                    assert!(frame.generation >= last_gen, "generation must be monotonic");
                    assert!(frame.seq > last_seq, "seq must be strictly increasing");
                    let first = frame.bgra[0];
                    assert!(
                        frame.bgra.iter().all(|&b| b == first),
                        "frame bytes must not tear across writes"
                    );
                    last_gen = frame.generation;
                    last_seq = frame.seq;
                }
                thread::yield_now();
            }
        }));
    }

    writer.join().expect("writer thread");
    for r in readers {
        r.join().expect("reader thread");
    }
}

#[test]
fn multiview_registry_enforces_slots_and_single_unmuted_audio_slot() {
    let mut reg = MultiviewRegistry::new();
    assert!(reg.register_slot(0, "s0".into()).is_err());
    assert!(reg.register_slot(5, "s5".into()).is_err());

    reg.register_slot(1, "s1".into()).expect("slot 1");
    reg.register_slot(2, "s2".into()).expect("slot 2");
    reg.register_slot(3, "s3".into()).expect("slot 3");
    reg.register_slot(4, "s4".into()).expect("slot 4");
    assert_eq!(reg.slot_count(), 4);

    // Unmute slot 2 -> only slot 2 unmuted, 1/3/4 muted
    let updates = reg.set_audio_slot(Some(2)).expect("select slot 2");
    assert_eq!(reg.active_audio_slot(), Some(2));
    assert_eq!(
        updates,
        vec![
            ("s1".into(), true),
            ("s2".into(), false),
            ("s3".into(), true),
            ("s4".into(), true),
        ]
    );

    // Switch audio to slot 4 -> slot 2 becomes muted, slot 4 unmuted
    let updates = reg.set_audio_slot(Some(4)).expect("select slot 4");
    assert_eq!(reg.active_audio_slot(), Some(4));
    assert_eq!(updates.iter().filter(|(_, muted)| !muted).count(), 1);
    assert!(updates.contains(&("s4".into(), false)));
    assert!(updates.contains(&("s2".into(), true)));

    // Mute all
    let updates = reg.set_audio_slot(None).expect("mute all");
    assert_eq!(reg.active_audio_slot(), None);
    assert!(updates.iter().all(|(_, muted)| *muted));

    // Unregistering active audio slot clears active_audio_slot
    reg.set_audio_slot(Some(1)).expect("select slot 1");
    reg.unregister_slot(1);
    assert_eq!(reg.active_audio_slot(), None);
    assert!(reg.set_audio_slot(Some(1)).is_err());
}
