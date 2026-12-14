---
name: streamvault-sqlite-rust
description: Use when modifying SQLite schemas, rusqlite migrations, FTS5 trigram search, writer actor batching, or parental lock query filtering.
---

# StreamVault SQLite & Rust Persistence

All persistence lives in `src-tauri/crates/sv-db` using `rusqlite` with `bundled` SQLite 3.45+ (enabling `trigram remove_diacritics 1`).

## Concurrency Model

- Open every connection with `PRAGMA journal_mode = WAL`, `PRAGMA busy_timeout = 5000`, `PRAGMA synchronous = NORMAL`, and `PRAGMA foreign_keys = ON`.
- Register deterministic UDFs `epg_fold_channel_key` and `xmltv_legacy_epoch` on every read and write connection.
- Route all mutations through one dedicated writer thread fed by `tokio::sync::mpsc`.
- Keep read-only connections split between general catalog/search queries and a dedicated EPG read connection so large Xtream imports never block live EPG reads.
- Batch large imports/deletes in 5,000-row transactions with cooperative cancellation checkpoints keyed by `operationId` and progress events throttled to >= 100 ms.

## Schema & Query Rules

- Preserve `iptvnator`-compatible table layouts, indexes, triggers, and startup migration passes idempotently across repeated opens.
- Never concatenate user input into SQL strings; always use parameterized bindings.
- Never attach foreign keys from `downloads.playlist_id` or `recordings.playlist_id` to `playlists(id)` so offline downloads and DVR recordings survive source deletion.
- While parental lock is active, enforce `categories.locked = 0` inside every catalog, search, favorite, recently-viewed, and continue-watching SQLite query.
- Support `fold_search_text` normalization (preserving Turkish `İ` -> `i` and valid precomposed diacritics) plus short-query `LIKE` prefix and compound-token branches.
