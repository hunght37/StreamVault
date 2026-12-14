---
name: streamvault-media-tools
description: Use when editing hybrid N_m3u8DL-RE/ffmpeg/reqwest downloads, 256 KiB overlap resume, SHA-256 artwork caching, or Live DVR recording.
---

# StreamVault Media Tools, Downloads & DVR

Media pipelines live in `src-tauri/crates/sv-media`, with optional release tool pins in `tools/media/media-tools-pin.json` and `tools/media/setup-media-tools.ps1`.

## Hybrid Tool Locator & Process Safety

- Resolve `N_m3u8DL-RE.exe` and `ffmpeg.exe` in strict order: Settings override -> sidecar/executable resource directory -> Windows `PATH`.
- Return structured `MediaToolError::Missing` guidance when a required tool is unavailable.
- Spawn every child process (`N_m3u8DL-RE.exe`, `ffmpeg.exe`, external players) with `CREATE_NO_WINDOW` (`0x08000000`) and assign it to a `WinJobGuard` (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`).

## Hybrid Download & DVR Routing

- Route HLS `.m3u8`, DASH `.mpd`, ClearKey `--key`, and live HLS/DASH DVR (`--live-real-time-merge --live-keep-segments false`) to `N_m3u8DL-RE.exe`.
- Route direct HTTP MP4/MKV downloads to `reqwest` using `Accept-Encoding: identity`, `Range`/`If-Range`, non-overwriting `.part` reservation, and 256 KiB (`262144` bytes) tail overlap verification when validators are absent (`OverlapMismatchError` restarts from byte 0; classify `416` responses explicitly).
- Route Xtream `.ts` catch-up through direct `reqwest` with 188-byte `0x47` sync checks and `download_archive_finalizations` proof.
- Route RTSP/RTMP/raw TS DVR fallback and remuxing to `ffmpeg.exe`; send `q\n` to stdin and wait grace timeout before Job termination.
- Enforce `streamvault-artwork` SHA-256 cache limits (5 MiB per file, 512 MiB total, raster magic-byte sniffing, reject SVG, strip credentials).
