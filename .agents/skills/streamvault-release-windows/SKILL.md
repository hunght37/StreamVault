---
name: streamvault-release-windows
description: Use when updating Tauri v2 Windows bundle configuration, file associations, CSP, bundle verification, or release notes.
---

# StreamVault Windows Release & Packaging

Windows packaging targets `x86_64-pc-windows-msvc` via `pnpm tauri build` configured in `src-tauri/tauri.conf.json` and `src-tauri/capabilities/default.json`.

## Bundle & Runtime Verification

- Verify `tools/mpv/windows-runtime-pin.json` and staged runtimes using `tools/mpv/verify-windows-bundle.mjs` (pass `--target-dir` with `src-tauri/target/<profile>`).
- Both `libmpv-2.dll` (never `mpv-2.dll`) and `cacert.pem` must exist alongside the compiled executable.
- Keep `bundle.externalBin` omitted from `src-tauri/tauri.conf.json` unless matching `src-tauri/binaries/*-x86_64-pc-windows-msvc.exe` binaries are staged (see `tools/media/setup-media-tools.ps1`).
- Ensure `src-tauri/tauri.conf.json` uses StreamVault clean-room identity (`com.streamvault.app`, `StreamVault`), registers `.m3u` and `.m3u8` `fileAssociations`, and configures WebView2 CSP for `http://127.0.0.1:*`, `http://streamvault-artwork.localhost`, and `http://svframe.localhost`.

## Release & Change Hygiene

- Record every code edit, fix, doc/rule update, or feature as a short Markdown file under `.changes/` following `.changes/README.md` (`type: internal` when not user-visible).
- Release bumps, signed CI builds (`src-tauri/tauri.ci.conf.json`), `latest.json` updater manifests, and rolling Release PR notes are automated via `tools/release/release-plan.mjs` and `tools/release/generate-latest-json.mjs`.
- Before completing a task or cutting a release build, confirm `pnpm run agents:validate`, `pnpm run skills:validate`, `pnpm run changes:validate`, `pnpm run release:test`, `pnpm run typecheck`, `pnpm test`, `cargo test --workspace --manifest-path src-tauri/Cargo.toml`, and `pnpm tauri build` all succeed cleanly.
