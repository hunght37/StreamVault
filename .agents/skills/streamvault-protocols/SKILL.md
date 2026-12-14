---
name: streamvault-protocols
description: Use when implementing M3U/KODIPROP/XMLTV parsers, Xtream/Stalker/TMDB clients, SSRF checks, host circuit breaking, or sv-remote servers.
---

# StreamVault Protocols, Parsers & Local HTTP

Protocol parsing, portal APIs, and local HTTP services span `src-tauri/crates/sv-parsers`, `src-tauri/crates/sv-portals`, `src-tauri/crates/sv-remote`, and `src-tauri/crates/sv-core`.

## Parsers & Security Boundaries

- Validate remote HTTP/HTTPS URLs with `assert_remote_url_allowed` (reject `file://`, loopback, and private/link-local CIDRs unless explicitly permitted by `trustedPrivateNetworkEpgUrls`).
- Guard outbound portal requests with `HostConnectivityGuard` (keyed by origin, 2 consecutive pre-connect failures within 120s open circuit for 30s, single-trial half-open).
- Redact URL userinfo, sensitive query params, and Xtream path credentials before logging or returning errors.
- Parse M3U/M3U8 via streaming `BufRead` (UTF-8 BOM, `#EXTVLCOPT`, `#KODIPROP` ClearKey W3C/JSON/hex/Base64URL normalization, `source`/`shift` catch-up) and XMLTV (`.xml`, `.gz`, `.xz`) via `quick-xml`, preserving negative `-0030` offsets.

## Portals & Local Servers

- **Xtream:** Resolve `serverTimezone` (IANA or 15-minute snapped offset), recover missing VOD fields, and support multi-source VOD matching/pinning.
- **Stalker/Ministra:** Normalize MACs (`00:1A:79` hint), enforce identity fingerprint before token reuse, classify HTTP 200 plain-text auth failures, run `get_events` watchdog, and resolve all 3 series modes including season `0`.
- **sv-remote:** Always bind Shaka loopback proxy on `127.0.0.1:0` with a per-run token and CORS headers; bind LAN remote server on `0.0.0.0:<port>` only when enabled, enforcing 10 KiB body cap and authoritative state reset when leaving live view.
