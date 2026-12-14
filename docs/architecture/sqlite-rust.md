# StreamVault SQLite & Rust Persistence (`sv-db`)

`sv-db` owns all SQLite persistence, schema creation, idempotent startup migrations, FTS5 trigram indexing, single-writer batching, and read pools using `rusqlite` (`bundled` SQLite 3.45+ with `functions` enabled).

## Connection & Concurrency Model

- **Connection Pragmas (Writer & Readers):** Every connection runs `configure_connection()` (`src-tauri/crates/sv-db/src/udfs.rs`):
  - `PRAGMA journal_mode = WAL;` (enabled on writer open before readers open)
  - `PRAGMA busy_timeout = 5000;`
  - `PRAGMA synchronous = NORMAL;`
  - `PRAGMA foreign_keys = ON;`
  - `PRAGMA cache_size = -64000;`, `PRAGMA temp_store = MEMORY;`, `PRAGMA mmap_size = 268435456;`
- **Deterministic UDFs (Every Connection):**
  - `epg_fold_channel_key(text)`: Unicode lowercase for non-ASCII EPG channel IDs and display names.
  - `xmltv_legacy_epoch(text)`: Parses compact XMLTV (`YYYYMMDDHHmmss ±HHMM`, including negative half-hour `-0030`), named offsets (`Z/UT/UTC/GMT/BST/EST/EDT/CST/CDT/MST/MDT/PST/PDT`), and ISO timestamps into Unix epoch seconds (`f64`).
- **Single-Writer Actor (`src-tauri/crates/sv-db/src/writer.rs`):**
  - Dedicated OS thread (`sv-db-writer`) owning a single read-write `rusqlite::Connection` fed via `tokio::sync::mpsc::unbounded_channel`.
  - Batches large imports and deletes into `BATCH_SIZE = 5,000` rows per transaction.
  - Supports cooperative cancellation via `AtomicBool` keyed by `operationId` (`DbHandle::cancel_operation`) checked between transactions.
  - Emits `DbOperationEvent` via a progress callback throttled to `>= 100 ms` (`PROGRESS_THROTTLE_MS`), flushing on phase transitions and completion.
- **Split Read-Only Pools (`src-tauri/crates/sv-db/src/reader.rs`):**
  - `read`: pool of `SQLITE_OPEN_READ_ONLY` connections for general catalog, collections, and search queries.
  - `read_epg`: dedicated independent `SQLITE_OPEN_READ_ONLY` connection exclusively for EPG queries (`get_epg_programs`, `get_now_playing_batch`), preventing 300k-row catalog writes or heavy FTS searches from causing `SQLITE_BUSY` on live EPG reads.

## Schema, Migrations & Durability

- **Tables (`src-tauri/crates/sv-db/src/migrations/`):**
  - `playlists`, `playlist_payloads` (out-of-row M3U payloads), `playlist_document_meta` (with reset triggers), `app_state`.
  - `categories` (`idx_categories_visible` partial covering index where `hidden = 0`), `content`, `content_title_fts` (`trigram remove_diacritics 1` + AI/AD/AU triggers).
  - `m3u_search_index`, `m3u_search_fts` (stores `sv_core::fold_search_text`-normalized `name`, `tvg_name`, `group_title`, lazily rebuilding `Stale` ranges with direct document fallback while stale/building).
  - `recently_viewed` (chronology expression index), `favorites` (`favorites_receipts_playlist_delete` trigger), `playback_positions`, `vod_source_pins`, `tmdb_metadata`.
  - `epg_channels`, `epg_channel_sources`, `epg_channel_names`, `epg_programs` (`idx_epg_programs_start_instant_v1` built with pure deterministic SQLite built-ins, never `xmltv_legacy_epoch`), `epg_channel_mappings`.
  - `downloads` + `download_archive_finalizations`, and `recordings`: neither carries a foreign key to `playlists(id)` so offline downloads and DVR recordings survive `delete_playlist`.
- **Idempotent Upgrade Passes (`upgrades_tables.rs`, `upgrades_schema.rs`, `upgrades_data.rs`, `fts.rs`):**
  - Drops obsolete `epg_programs_fts`, widens `tmdb_metadata` `media_type` CHECK (`'person'`), cleans retired TMDB lookup keys, upgrades legacy `downloads` and `recordings` schemas transactionally, runs `COLUMN_MIGRATION_STATEMENTS`, rebuilds `playlists` with `payload` last (`ensure_playlists_payload_last`), upgrades `content_title_fts` to `trigram remove_diacritics 1` (synchronous `<= 50,000` rows, deferred `content_title_fts_next` cursor build above that), ensures durable `favorites`, deduplicates Xtream cache rows, normalizes millisecond `added` epochs, backfills EPG `source_url`, and reconciles external M3U payloads.

## Search & Parental Lock Enforcement

- **`global_search` (`src-tauri/crates/sv-db/src/repos/search.rs`):**
  - Combines Xtream (`content_title_fts` trigram, `GLOB` prefix index for `<= 2` char queries, compound token lookup for `A&E` / `X-Men`, Turkish `İ` / diacritic folding via `fold_search_text` and NFKD scoring), M3U (`m3u_search_fts` + document fallback), and Stalker cached search.
- **Parental Lock Boundary:**
  - `DbHandle::set_parental_lock_active(bool)` controls query-level filtering across `get_categories`, `get_content_page`, `get_xtream_recently_added`, `get_vod_alternatives`, `list_favorites`, `list_recently_viewed`, `list_continue_watching`, `global_search`, and `search_playlist_content`, appending `COALESCE(locked, 0) = 0` inside SQLite queries so locked items never leak when active.
