# StreamVault Repository Guidance

StreamVault is a Windows 10/11 x64 (`x86_64-pc-windows-msvc`) IPTV, EPG, VOD, Download, and Live DVR desktop application built with Tauri v2, React 19, TypeScript, Tailwind CSS v4, and Rust.

## Bootstrap and Commands

- Install JS dependencies with `pnpm install` before running typecheck, Vitest, Playwright, or Tauri builds.
- Ensure Rust stable `x86_64-pc-windows-msvc` and `vendor/mpv-dev/64` are bootstrapped (`tools/mpv/setup-mpv-dev.ps1`).
- Governance checks: `pnpm run agents:validate`, `pnpm run skills:validate`, `pnpm run changes:validate`, and `pnpm run commit:validate`.
- Rust checks: `cargo check --workspace --manifest-path src-tauri/Cargo.toml` and `cargo test --workspace --manifest-path src-tauri/Cargo.toml`.
- Frontend checks: `pnpm run typecheck`, `pnpm test`, and `pnpm tauri build`.
- Bundle verification: `node tools/mpv/verify-windows-bundle.mjs --target-dir src-tauri/target/debug`.

## Implementation Invariants

- **Windows-only, Single-Profile, Clean-Room:** Target only Windows 10/11 x64. Do NOT add macOS, Linux, PWA, Smart TV, Hosted Companion Sync, or Multi-User Profile code. Use StreamVault branding (`com.streamvault.app`, `streamvault-artwork://`, `svframe://`); never reuse IPTVnator trademarks or artwork (see [NOTICE.md](NOTICE.md) and [LICENSE.md](LICENSE.md)).
- **File Size Limits:** Target <= 300 lines per production TS or Rust file (hard cap 450 lines).
- **No Unwraps in IPC:** Tauri command handlers under `src-tauri/src` must never call `unwrap()` or `expect()`; return typed `Result<T, AppError>`.
- **SQLite Concurrency & Safety:** Only the dedicated `sv-db` writer thread mutates SQLite (`WAL`, `busy_timeout = 5000`, `foreign_keys = ON`). Read queries run on read-only connections. Always use parameterized SQL bindings; never concatenate user input into SQL. Enforce `categories.locked = 0` at the SQLite boundary while parental lock is active.
- **Redaction & SSRF:** Pass logs, errors, and offline snapshots through `sv-core` redaction. Validate remote URLs with the SSRF guard; never emit credentials, tokens, or bound SQL values.
- **No Console Flash & Job Cleanup:** Every spawned child process (N_m3u8DL-RE, ffmpeg, external mpv/vlc) must use `CREATE_NO_WINDOW` (`0x08000000`) and Win32 Job Object assignment (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`).
- **NativeHwnd Z-Order:** Any modal, dialog, or popover opening over `NativeHwnd` video must call `mpv_set_hidden(..., true)` on mount and restore `false` on close.
- **Synthetic Test Data Only:** Never put real credentials, URLs, or provider names in tests, fixtures, docs, or commits.
- **Crate Boundaries:** `sv-media` must never depend on `sv-portals`; provider-neutral resolver traits belong in `sv-core`.
- **Mandatory Change Record (`.changes/`):** Every code edit, bug fix, feature, refactor, test, skill/rule/doc update, or configuration change MUST create or update a Markdown entry under `.changes/` (use `type: internal` without `highlight` for non-user-facing work; see [.changes/README.md](.changes/README.md)).
- **Git Commit & Branch Hygiene:** Follow Conventional Commits (`<type>(<scope>): <subject>`) and branch layout (`main`, `develop`, `<type>/<slug>`, and Release PR branches; see [Git workflow](docs/development/git-workflow.md)) verified by `pnpm run commit:validate`.

## Keep Guidance Small and Canonical

- Keep `AGENTS.md` <= 200 lines and <= 16 KiB with zero `@` imports.
- Keep `CLAUDE.md` <= 30 lines and <= 2 KiB with exactly one standalone `@AGENTS.md` import.
- Store detailed subsystem contracts under `docs/architecture/`, workflows under [agent-workflow.md](docs/development/agent-workflow.md) and [git-workflow.md](docs/development/git-workflow.md), plans in `.plans/`, and mandatory change records / release notes in `.changes/`.
- After editing guidance, skills, or code, run `pnpm run agents:validate`, `pnpm run skills:validate`, `pnpm run changes:validate`, and `pnpm run commit:validate`. Keep `.claude/skills/` directory links synchronized with `.agents/skills/`.

## Read by Task

| Task | Starting Point |
| --- | --- |
| Crate layout, Tauri IPC, cross-layer rules | [Context map](docs/maintenance/agent-context-map.md), [Agent workflow](docs/development/agent-workflow.md) |
| Windows libmpv-2.dll, `NativeHwnd`, `WglOffscreen`, DPI | [MPV Windows](docs/architecture/mpv-windows.md), [mpv skill](.agents/skills/streamvault-mpv-windows/SKILL.md) |
| SQLite schema, FTS5, writer actor, parental lock | [sqlite-rust skill](.agents/skills/streamvault-sqlite-rust/SKILL.md) |
| M3U, XMLTV, Xtream, Stalker, TMDB, SSRF/host guard | [protocols skill](.agents/skills/streamvault-protocols/SKILL.md) |
| Hybrid N_m3u8DL-RE.exe, ffmpeg.exe, `reqwest` resume, DVR | [media-tools skill](.agents/skills/streamvault-media-tools/SKILL.md) |
| 7 theme presets, UI kit, virtualization, `en`/`vi` i18n | [ui-design skill](.agents/skills/streamvault-ui-design/SKILL.md) |
| Windows bundle verification, NSIS/MSI release | [release-windows skill](.agents/skills/streamvault-release-windows/SKILL.md) |
