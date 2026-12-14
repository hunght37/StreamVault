# Stalker / Ministra Portal Architecture (`sv-portals`)

StreamVault implements Stalker/Ministra endpoint discovery, STB identity pinning, session authentication, watchdog keepalive, EPG fetching, and all 3 series modes inside `src-tauri/crates/sv-portals`.

## MAC Normalization & Identity Pinning (`stalker_identity.rs`, `stalker_wire.rs`)

- **MAC Address:** `normalize_mac` accepts colons, hyphens, dots, spaces, or bare 12-hex strings and canonicalizes to uppercase `XX:XX:XX:XX:XX:XX`. `has_infomir_mac_oui` checks the `00:1A:79` prefix as a UI hint without blocking reseller MACs.
- **Identity & Session Fingerprinting:** `StalkerIdentity` pins `serial_number` (ignoring legacy default `BEDACD4569BAF`), `device_id1`, `device_id2`, `signature1`, and `signature2`. `stalker_session_fingerprint` encodes `[endpoint, identity_fingerprint, username, password]` as JSON; `StalkerClient::authenticate` refuses stored token reuse whenever the fingerprint changes.
- **Wire Format:** Sends `STALKER_MAG_USER_AGENT` (`User-Agent` and `X-User-Agent`), `Cookie` (`mac`, `stb_lang`, `timezone=Europe/Berlin`, optional `__cfduid`), `SN` / `sn` exclusively on `stb/get_profile`, `Authorization: Bearer <token>`, `JsHttpRequest=1-xml`, and `encode_stalker_cmd_value` preserving `%` while escaping `&`, `#`, `;`, and spaces.

## Discovery, Auth Classification & Watchdog (`stalker_discovery.rs`, `stalker.rs`, `stalker_auth.rs`)

- **Endpoint Discovery:** Probes the entered `.php` URL (if any), `<base>/portal.php`, `<base>/server/load.php`, and `<base>/stalker_portal/server/load.php` with `skip_connection_guard = true`. HTML responses redirected to `.../c`, `.../c/`, or `.../c/index.html` trigger follow-up probes at sibling `server/load.php`.
- **Full vs. Simple Mode:** Panels returning `itv/get_genres` JSON arrays directly are classified as Simple (`is_full_portal = false`); panels returning auth failures or empty bodies are classified as Full (`is_full_portal = true`).
- **HTTP 200 Auth Classification:** Detects bare plain-text bodies (`Authorization failed.`, `Access denied.`, `Unauthorized request.`) and `{js: {error|msg}}` envelopes, triggering automatic single-shot re-authentication on mid-session expiry.
- **Auth Lifecycle & Watchdog:** `handshake` (with SHA-1 `prehash`) -> `get_profile` -> (`status == 2` -> `do_auth` -> `get_profile` with `auth_second_step=1`). `watchdog_ping` sends `type=watchdog&action=get_events` on the clamped `watchdog_timeout` cadence (default `120s`, range `30..=3600s`).

## All 3 Stalker Series Modes (`stalker_series.rs`, `stalker_series_playback.rs`)

1. **Regular Series (`type=series`):** Loads seasons via paginated `get_ordered_list`, sorted numerically by title, mapping `series[]` episode numbers with `custom_sid = "regular-series"`.
2. **VOD with Embedded `series[]`:** Synthesizes a single episode container from `raw.series[]`, detects multi-season ranges like `(1-9 season)` / `S01-S09` (`season_unknown = true`), and extracts single-season title markers (`S05`).
3. **VOD with `is_series=1` (Lazy):** Loads `is_season` rows (preserving season `0` "Extras") and per-season paginated `is_episode` rows with duplicate-page cycle detection; falls back to Regular mode if rows expose `series[]`.
- **Episode Command Resolution:** `resolve_stalker_episode_command` returns `original_cmd` when present, or queries `get_ordered_list(movie_id, season_id, episode_id)` for matching `is_file` video rows; `protocol == "custom"` maps to `/media/file_<id>.mpg` before `create_link`.
