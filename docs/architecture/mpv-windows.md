# Windows Embedded MPV Architecture

StreamVault links against a pinned LGPL x86_64 Windows build of `libmpv-2.dll` from `zhongfly/mpv-winbuild` without requiring LLVM/Clang `bindgen` at build time.

## Pinned Runtime & Bootstrap

- Pin manifest: `tools/mpv/windows-runtime-pin.json` (`releaseTag`: `2026-12-09-afd386480c`).
- Bootstrap script: `tools/mpv/setup-mpv-dev.ps1`:
  1. Downloads the pinned `.7z` archive and verifies its lowercase 64-char SHA-256 checksum.
  2. Extracts `libmpv-2.dll`, `include/mpv/*.h`, and `.def`/`.lib` assets into `vendor/mpv-dev/64/` using `7z.exe` if present, or Windows `tar.exe` (`bsdtar`).
  3. Locates Visual Studio BuildTools `lib.exe` and `dumpbin.exe` via `vswhere.exe` and generates `vendor/mpv-dev/64/mpv.lib` targeting exact PE import DLL name `libmpv-2.dll` (never `mpv-2.dll`).
  4. Copies `libmpv-2.dll` and downloads `cacert.pem` into `src-tauri/resources/`.
- `src-tauri/crates/sv-mpv/build.rs` emits `cargo:rustc-link-search=native=<repo>/vendor/mpv-dev/64` and `cargo:rustc-link-lib=mpv`, and copies `libmpv-2.dll` + `cacert.pem` into both `target/<profile>/` and `target/<profile>/deps/`.
- `src-tauri/build.rs` keeps `target/<profile>/{libmpv-2.dll,cacert.pem}` synchronized alongside `tauri_build::build()`.

## Hybrid Video Modes (`sv-mpv`)

1. **`NativeHwnd` (Default 1-stream):** Creates a Win32 child `HWND` (`WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN`, `WS_EX_TRANSPARENT`, `WM_NCHITTEST -> HTTRANSPARENT`) on a dedicated Win32 message-pumping thread and binds `libmpv` via `wid`.
   - `bounds_to_physical` scales CSS edges by `zoom_factor * display_scale_factor` once and rounds once to avoid 1px seams at 125%/150%/200% DPI.
   - `set_hidden(session_id, true/false)` calls `ShowWindow(SW_HIDE / SW_SHOWNA)` whenever modals, menus, or popovers open above the video region.
   - Injects `tls-ca-file=<abs_path_to_cacert.pem>` and `tls-verify=yes` unless the stream host is in `trusted_insecure_tls_hosts`.
   - Escapes `\` and `,` in `http-header-fields` and filters forbidden options (`wid`, `vo`, `force-window`, `input-ipc-server`, `idle`, `keep-open`, `config`, `include`, `terminal`).
2. **`WglOffscreen` (Multiview 1-4 & Canvas Overlay):** Uses a hidden 1x1 Win32 window + WGL 3.2 Core context + `mpv_render_context` rendering BGRA frames into a triple-buffered atomic `FrameRing` with monotonic `generation`, served to WebGL2 `<canvas>` via `svframe://` (`http://svframe.localhost/...`) or binary IPC.
3. **`ShakaWeb` (ClearKey / DASH EME):** Handled in WebView2 via `shaka-player` and `sv-remote`'s `127.0.0.1` loopback proxy.

## Bundle Verification

Run `node tools/mpv/verify-windows-bundle.mjs --target-dir src-tauri/target/debug` (or `release`) to verify the pin and confirm `libmpv-2.dll` (not `mpv-2.dll`) and `cacert.pem` are staged.
