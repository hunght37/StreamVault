# StreamVault Agent Context Map

Read only the row(s) matching your task before editing. Common repository invariants live in [AGENTS.md](../../AGENTS.md).

## Subsystems and Ownership

| Area / Crate / Directory | Canonical Docs & Tools | Repository Skill |
| --- | --- | --- |
| Workspace architecture, Cargo crates, Tauri v2 IPC (`src-tauri/src`, `src/`) | [Agent workflow](../development/agent-workflow.md), [Git workflow](../development/git-workflow.md), [Project management](../development/project-management.md), [Roadmap](../../ROADMAP.md), `src-tauri/Cargo.toml` | [streamvault-architecture](../../.agents/skills/streamvault-architecture/SKILL.md) |
| Core models, redaction, SSRF guard, host circuit breaker, Win32 process (`src-tauri/crates/sv-core`) | [AGENTS.md](../../AGENTS.md#implementation-invariants) | [streamvault-architecture](../../.agents/skills/streamvault-architecture/SKILL.md) |
| SQLite WAL schema, FTS5 trigram, single-writer actor, parental filtering (`src-tauri/crates/sv-db`) | [SQLite Rust](../architecture/sqlite-rust.md), `src-tauri/crates/sv-db/Cargo.toml` | [streamvault-sqlite-rust](../../.agents/skills/streamvault-sqlite-rust/SKILL.md) |
| M3U/KODIPROP, streaming XMLTV (`src-tauri/crates/sv-parsers`) | `src-tauri/crates/sv-parsers/Cargo.toml` | [streamvault-protocols](../../.agents/skills/streamvault-protocols/SKILL.md) |
| Xtream Codes, Stalker/Ministra, TMDB cache (`src-tauri/crates/sv-portals`) | [Xtream Portal](../architecture/xtream-portal.md), [Stalker Portal](../architecture/stalker-portal.md), `src-tauri/crates/sv-portals/Cargo.toml` | [streamvault-protocols](../../.agents/skills/streamvault-protocols/SKILL.md) |
| Loopback Shaka CORS/header proxy & LAN Remote Control (`src-tauri/crates/sv-remote`) | `src-tauri/crates/sv-remote/Cargo.toml` | [streamvault-protocols](../../.agents/skills/streamvault-protocols/SKILL.md) |
| Hybrid `NativeHwnd` & `WglOffscreen` libmpv engine (`src-tauri/crates/sv-mpv`, `tools/mpv`) | [MPV Windows](../architecture/mpv-windows.md), `tools/mpv/windows-runtime-pin.json` | [streamvault-mpv-windows](../../.agents/skills/streamvault-mpv-windows/SKILL.md) |
| Hybrid downloads (`N_m3u8DL-RE`, `reqwest`, `ffmpeg`), artwork cache, DVR (`src-tauri/crates/sv-media`, `tools/media`) | [Downloads & DVR](../architecture/downloads-dvr.md), `tools/media/media-tools-pin.json`, `tools/media/setup-media-tools.ps1` | [streamvault-media-tools](../../.agents/skills/streamvault-media-tools/SKILL.md) |
| Frontend UI, 7 themes, `en`/`vi` i18n, React 19 + Tailwind v4 (`src/`, `index.html`) | [UI Guidelines](../architecture/ui-guidelines.md), `package.json`, `vite.config.ts`, `tsconfig.json` | [streamvault-ui-design](../../.agents/skills/streamvault-ui-design/SKILL.md) |
| Windows packaging, NSIS/MSI, change log checks (`src-tauri/tauri.conf.json`, `tools/mpv`, `tools/changes`) | `tools/mpv/verify-windows-bundle.mjs`, `tools/changes/validate-changes.mjs`, `.changes/README.md` | [streamvault-release-windows](../../.agents/skills/streamvault-release-windows/SKILL.md) |

## Maintenance Rules

- Update this map whenever a new canonical document under `docs/architecture/` is created.
- Keep `AGENTS.md` concise and push detailed invariants into `docs/architecture/` and `.agents/skills/`.
- Always run `pnpm run agents:validate`, `pnpm run skills:validate`, `pnpm run changes:validate`, and `pnpm run commit:validate` after editing guidance, skill files, or repository files.
