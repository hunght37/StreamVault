---
name: streamvault-architecture
description: Use when planning or editing Cargo workspace boundaries, Tauri v2 IPC commands, or cross-layer StreamVault features.
---

# StreamVault Architecture

StreamVault is a Windows 10/11 x64 (`x86_64-pc-windows-msvc`), single-profile IPTV, EPG, VOD, Download, and Live DVR application built on Tauri v2, React 19, TypeScript, Tailwind CSS v4, and Rust.

## Workspace Boundaries

- Rust crates live in `src-tauri/Cargo.toml`:
  - `src-tauri/crates/sv-core`: shared domain models, settings, URL/JSON redaction, SSRF guard, host circuit breaker, search text folding, parental PIN hashing, Win32 process helpers, and provider-neutral resolver traits.
  - `src-tauri/crates/sv-db`: `rusqlite` bundled WAL database, migrations, custom UDFs, single-writer actor, read pools, FTS5 search, and repositories.
  - `src-tauri/crates/sv-parsers`: streaming M3U/KODIPROP/catch-up and `quick-xml` XMLTV parsers.
  - `src-tauri/crates/sv-portals`: Xtream Codes, Stalker/Ministra, and TMDB clients.
  - `src-tauri/crates/sv-mpv`: `NativeHwnd` Win32 child window and `WglOffscreen` triple-buffered rendering.
  - `src-tauri/crates/sv-media`: hybrid tool locator, downloads (`N_m3u8DL-RE.exe`, `reqwest`, `ffmpeg.exe`), artwork cache, and Live DVR.
  - `src-tauri/crates/sv-remote`: loopback Shaka proxy (`127.0.0.1:0`) and LAN Remote Control HTTP server.
- Dependency rule: `src-tauri/crates/sv-media` must never depend on `src-tauri/crates/sv-portals`; stream-resolver traits belong in `src-tauri/crates/sv-core`.

## Invariants

- Target <= 300 lines per production TS or Rust file (hard cap 450 lines).
- Tauri commands under `src-tauri/src` must never call `unwrap()` or `expect()`; return typed errors.
- Pass logs, errors, and offline snapshots through `sv-core` redaction.
- Exclude macOS, Linux, PWA, Smart TV, Hosted Sync, Household Multi-User Profiles, and IPTVnator branding (see `NOTICE.md` and `AGENTS.md`).
- Record every code edit or repository task as a Markdown entry in `.changes/` following `.changes/README.md`, and verify with `pnpm run changes:validate`.
- Follow Conventional Commits and `main`/`develop`/`<type>/<slug>` branching per `docs/development/git-workflow.md` (`pnpm run commit:validate`).
