# Xtream Codes Portal Architecture (`sv-portals`)

StreamVault implements Xtream Codes API, timezone normalization, EPG retrieval, and multi-source VOD matching inside `src-tauri/crates/sv-portals`.

## Transport, Safety & Circuit Breaking

- **URL Normalization (`xtream_urls.rs`):** Strips trailing slashes and `/get.php`, `/player_api.php`, or `/panel_api.php` suffixes from the base URL; rejects non-HTTP(S) schemes and embedded URL userinfo.
- **SSRF & Host Guard (`http.rs`):** Every outbound request validates the initial URL and any cross-origin redirect with `sv_core::assert_remote_url_allowed` / `assert_redirect_url_allowed` and routes through `sv_core::HostConnectivityGuard` (2 pre-connect failures within 120s trip the circuit for 30s).
- **Headers & Redaction:** Sends `XTREAM_CLIENT_USER_AGENT` (`VLC/3.0.18 LibVLC/3.0.18`) when no source `User-Agent` is set, plus allowlisted `Origin` / `Referer`. All network/JSON error messages pass through `sv_core::redact_url` and `redact_error`.
- **Cancellation:** `PortalCancelToken` cancels in-flight HTTP requests immediately via `tokio::select!`.

## `player_api.php` & Full XMLTV EPG

- **Account Info (`xtream.rs`):** Probes `get_account_info`, empty action `""`, and `get_profile`; classifies `active`, `expired`, `disabled`, and `rejected` states via `resolve_xtream_portal_status`.
- **Catalog & Metadata (`xtream_ops.rs`):** Supports `get_live_categories`, `get_vod_categories`, `get_series_categories`, `get_live_streams`, `get_vod_streams`, `get_series`, `get_vod_info`, `get_series_info`, `get_short_epg`, and both `get_simple_data_table` / `get_simple_date_table`.
- **Missing VOD Field Recovery (`xtream_models.rs`):** `resolve_xtream_vod_playback_source` inspects `movie_data` first and falls back to top-level item fields or `get_vod_info` to recover `stream_id`, `container_extension`, or `direct_source`.
- **Full XMLTV EPG:** `fetch_full_epg` downloads `<base>/xmltv.php` and streams it through `sv_parsers::parse_xmltv_stream` into `sv_db::epg::upsert_epg_batch`.

## Server Timezone & Catch-Up (`xtream_timezone.rs`)

- `resolve_xtream_server_timezone` keeps `server_info.timezone` when valid in `chrono_tz`; otherwise it derives `(time_now_naive_utc - timestamp_now)` snapped to 15-minute `UTC±HH:MM` increments.
- `format_xtream_catchup_start` formats Unix epochs as `YYYY-MM-DD:HH-MM` in the server timezone for timeshift URLs.
- `parse_xtream_server_local_datetime` converts `get_simple_data_table` local timestamps back to Unix seconds (preferring `start_timestamp` / `stop_timestamp` when present and decoding Base64 EPG text in `xtream_epg.rs`).

## VOD Multi-Source Matching (`title_norm.rs`, `vod_multisource.rs`)

- `normalize_title_keys` strips wrapped/leading provider tags (`|DE|`, `EN - `, `EXYU| `), bracketed groups, quality tags (`4K`, `HEVC`), trailing language tags, season suffixes, and diacritics (NFD + combining mark strip + Greek `ς -> σ`).
- `build_vod_source_match_key` prefers `tmdb:{id}` and falls back to `title:{normalized_base}:{year}`. `VodMultisourceService` queries alternatives and persists pins in `sv_db::vod_pins`.
