# StreamVault Downloads, Offline Artwork Cache, and Live DVR (`sv-media`)

`sv-media` implements StreamVault's Windows-only download manager, SHA-256 offline artwork store, and Live DVR recording/scheduling engine without depending on `sv-portals`. Portal stream resolution enters exclusively through `sv_core::{DvrStreamResolver, VodSourceResolver}`.

## Hybrid Media Tool Locator (`locator.rs`)

`resolve_media_tool(kind, settings_override, resource_dir)` locates `N_m3u8DL-RE.exe` and `ffmpeg.exe` in strict order:
1. **Settings override** (`Settings.n_m3u8dl_re_path` / `Settings.ffmpeg_path`).
2. **Sidecar / executable directory** (`exe_dir` or `resource_dir`, checking `<name>.exe`, `<name>-x86_64-pc-windows-msvc.exe`, and `binaries/`).
3. **Windows `PATH`**.

When absent, it returns `MediaToolError::Missing { tool, guidance }` so the UI can direct users to **Settings -> Playback/Downloads**.

## Process & Security Invariants

- Every child process (`N_m3u8DL-RE.exe`, `ffmpeg.exe`) is spawned with `sv_core::configure_no_window` (`CREATE_NO_WINDOW = 0x08000000`) and assigned to a `sv_core::WinJobGuard` (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`).
- Remote HTTP/HTTPS URLs pass through `sv_core::assert_remote_url_allowed` and hop-by-hop `sv_core::assert_redirect_url_allowed` (dropping stored headers on cross-origin redirects).
- Logged errors and event messages are scrubbed through `sv_core::redact_error`.

## Hybrid Download Queue (`download_queue.rs`, `download_worker.rs`)

`DownloadQueueManager` persists rows in `sv-db` (`downloads`) and runs a single active primary transfer in FIFO order (`queued -> downloading -> completed/paused/failed/canceled`), emitting `DownloadProgressEvent` (`download://progress`).

| Route | Trigger | Mechanism |
| --- | --- | --- |
| `NM3u8dlRe` | `.m3u8`, `.m3u`, `.mpd`, or ClearKey DRM | `N_m3u8DL-RE.exe` (`--save-dir`, `--tmp-dir`, `--save-name`, `--no-ansi-color`, `--ffmpeg-binary-path`, `-H`, `--key <kid>:<key>`) |
| `ReqwestDirect` | Direct MP4/MKV VOD & Episode | `reqwest` with `Accept-Encoding: identity`, atomic `.part` reservation, `Range`/`If-Range`, and 256 KiB (`262_144` bytes) `OverlapVerifier` when validators are absent |
| `CatchupTs` | Xtream Catch-up `.ts` | Direct `reqwest` from byte 0, 188-byte `0x47` `TsSyncValidator`, write-ahead `download_archive_finalizations` proof, 30s idle timeout, disk budget `min((duration + 60) * 12.5 MB/s, 64 GiB, (free - 1 GiB) / 2)` |

### 256 KiB Overlap Resume & HTTP 416 Handling (`overlap_verifier.rs`)

- When a partial `.part` exists with a strong validator (`ETag` not starting with `W/`, or `Last-Modified`), `reqwest_transfer` sends `Range: bytes=<offset>-` and `If-Range: <validator>`.
- When no validator is available, `reqwest_transfer` rewinds `Range` by `OVERLAP_VERIFICATION_BYTES` (`262_144` bytes) and compares the server's prefix byte-for-byte against the `.part` tail via `OverlapVerifier`. On `OverlapMismatchError`, the `.part` file is truncated and restarted from byte 0.
- HTTP `416 Range Not Satisfiable` responses are classified via `classify_range_not_satisfiable` into `Complete`, `Restart`, or `Retain`.

## Offline Artwork Cache (`artwork_cache.rs`)

- Flat storage under `<appData>/download-artwork/<sha256(url)>.<ext>`.
- Rejects embedded-credential URLs (`user:pass@`), non-`image/*` responses, payloads `> 5 MiB`, and non-raster formats (including **SVG**) via `sniff_artwork_extension` (`jpg`, `png`, `gif`, `webp`, `avif`, `bmp`).
- Enforces `512 MiB` total cache capacity, serves verified entries via `lookup_by_key` for `streamvault-artwork://image/<sha256>`, and removes unreferenced files with `cleanup_orphans`.

## Live DVR & Scheduler (`dvr_manager.rs`, `dvr_n_m3u8dl.rs`, `dvr_ffmpeg.rs`, `dvr_scheduler.rs`)

- **HLS / DASH live streams:** `N_m3u8DL-RE.exe --live-real-time-merge --live-keep-segments false`.
- **RTSP / RTMP / raw TS / fallback:** `ffmpeg.exe` (`-hide_banner -loglevel error -y -protocol_whitelist ...`, `-rw_timeout 30000000` for HTTP/HTTPS, `-rtsp_transport tcp` for RTSP, `-c copy -map 0:v? -map 0:a? -fflags +genpts -avoid_negative_ts make_zero -f mpegts`).
- **Graceful stop:** `stop_ffmpeg_gracefully` writes `q\n` to `ffmpeg` stdin and waits `1500ms` before killing the process / dropping `WinJobGuard`.
- **Startup recovery:** `recover_stale_recordings_on_startup` inspects `recordings WHERE status = 'recording'` and marks rows whose `owner_pid` is dead as `interrupted`.
- **Scheduler:** `DvrScheduler` polls `recordings WHERE status = 'scheduled'`, resolves portal streams via `DvrStreamResolver`, triggers auto-stop at `scheduled_stop`, and enriches `programs_json` from `sv-db` `epg_programs` on finalization.
