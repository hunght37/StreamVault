# Automated Release PR & In-App Auto-Updater Plan

## Scope
1. **Release PR Workflow (`Lựa chọn 2`):**
   - Every push to `main` validates governance, `.changes/` entries, i18n, frontend, and Rust tests, then aggregates unreleased `.changes/*.md` since the last `v*` tag via `tools/release/release-plan.mjs`.
   - Computes next SemVer (`breaking` -> major, `feature` -> minor, `fix`/`perf`/`internal` -> patch), updates `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and `CHANGELOG.md`, and opens/updates a rolling Release PR (`release/next` -> `main`).
   - Merging the Release PR triggers the release job: verifies the target `v<version>` tag does not exist yet, creates and pushes `v<version>`, builds signed Windows bundles (`--config src-tauri/tauri.ci.conf.json`), verifies MPV runtime, builds portable `.zip` + `SHA256SUMS.txt` + `latest.json`, and creates a GitHub Release marked `Latest`.

2. **In-App Auto-Updater (`tauri-plugin-updater` + `tauri-plugin-process`):**
   - Embed public Ed25519 key in `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) and keep private key in GitHub Secret `TAURI_SIGNING_PRIVATE_KEY`.
   - Keep `bundle.createUpdaterArtifacts` enabled via `src-tauri/tauri.ci.conf.json` for CI/signed builds so unconfigured local `pnpm tauri build --bundles msi` never breaks without private keys.
   - Expose `prepare_for_update_restart` Rust command to cleanly dispose `libmpv`, child processes, downloads, DVR, proxy, and SQLite before installer execution.
   - Surface dynamic version (`getVersion()` / `__APP_VERSION__`), startup silent update check, `TopHeader` new-version badge, `DialogShell` changelog/install prompt (`NativeHwnd`-safe), and `AboutSection` updater controls (`en` / `vi`).
