---
name: streamvault-mpv-windows
description: Use when working on Windows libmpv-2.dll linking, NativeHwnd child windows, WglOffscreen multiview rendering, DPI bounds, or keep-awake.
---

# StreamVault Windows Embedded MPV

Windows playback in `src-tauri/crates/sv-mpv` links directly to MSVC `mpv.lib` and `libmpv-2.dll` using direct `extern "C"` FFI without requiring LLVM/Clang `bindgen`.

## Runtime Pin & Build Staging

- Pinned LGPL x86_64 archive: `tools/mpv/windows-runtime-pin.json` (`zhongfly/mpv-winbuild` `2026-12-09-afd386480c`).
- Bootstrap with `tools/mpv/setup-mpv-dev.ps1` and verify staged files with `tools/mpv/verify-windows-bundle.mjs`.
- Preserve exact DLL basename `libmpv-2.dll` (never `mpv-2.dll`) alongside `cacert.pem` in `src-tauri/resources` and target output directories.
- See `docs/architecture/mpv-windows.md` for full build and staging details.

## NativeHwnd & WglOffscreen Rules

- Run Win32 child `HWND` creation (`CreateWindowExW` with `WS_EX_TRANSPARENT` and `WM_NCHITTEST -> HTTRANSPARENT`) and message pumping on a dedicated Win32 message thread, never an un-pumped Tokio worker.
- Scale CSS viewport bounds once via `bounds_to_physical` (`css * zoom_factor * display_scale_factor`) and round once to prevent 1px seams at 125%/150%/200% Windows scaling.
- Call `mpv_set_hidden(session_id, true)` when any modal, menu, or popover opens over `NativeHwnd` video and restore `false` on close.
- Escape `\` and `,` in `http-header-fields`, strip forbidden option keys (`wid`, `vo`, `force-window`, `input-ipc-server`, `idle`, `keep-open`, `config`, `include`, `terminal`), and pass `tls-ca-file` unless the host is in `trusted_insecure_tls_hosts`.
- Use `SetThreadExecutionState` keep-awake during active playback and WGL 3.2 Core triple-buffered `FrameRing` with monotonic `generation` for `WglOffscreen` Multiview (1-4 slots, <= 1 unmuted).
