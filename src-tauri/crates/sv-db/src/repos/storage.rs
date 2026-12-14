use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use sv_core::{StoragePart, StoragePartItem, StoragePartKind, StorageUsage};

use crate::error::{map_sqlite_err, DbResult};

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn database_file_bytes(path: &Path) -> u64 {
    let wal_str = format!("{}-wal", path.display());
    file_size(path) + file_size(Path::new(&wal_str))
}

fn pragma_u64(conn: &Connection, name: &str) -> u64 {
    conn.query_row(&format!("PRAGMA {name}"), [], |r| r.get::<_, i64>(0))
        .unwrap_or(0)
        .max(0) as u64
}

fn storage_part_of_table(table: &str) -> &'static str {
    if table == "playlists" || table == "playlist_payloads" {
        "playlists"
    } else if table == "categories"
        || table == "content"
        || table.starts_with("content_title_fts")
    {
        "xtream"
    } else if table.starts_with("epg_") && table != "epg_channel_mappings" {
        "epg"
    } else if table == "tmdb_metadata" {
        "tmdb"
    } else {
        "personal"
    }
}

fn share_bytes(bytes: u64, weight: u64, total_weight: u64) -> u64 {
    if total_weight == 0 {
        0
    } else {
        ((bytes as u128 * weight as u128) / total_weight as u128) as u64
    }
}

fn measure_table_bytes(conn: &Connection) -> HashMap<&'static str, u64> {
    let mut totals = HashMap::from([
        ("xtream", 0u64),
        ("epg", 0u64),
        ("tmdb", 0u64),
        ("personal", 0u64),
        ("playlists", 0u64),
    ]);

    let mut owners = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT name, tbl_name FROM sqlite_schema") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for row in rows.flatten() {
                owners.insert(row.0, row.1);
            }
        }
    }

    if let Ok(mut stmt) = conn.prepare("SELECT name, pgsize FROM dbstat WHERE aggregate = TRUE") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
            for (name, bytes) in rows.flatten() {
                let owner = owners.get(&name).map(String::as_str).unwrap_or(&name);
                let bucket = storage_part_of_table(owner);
                if let Some(entry) = totals.get_mut(bucket) {
                    *entry += bytes.max(0) as u64;
                }
            }
            return totals;
        }
    }

    // Fallback when SQLite was built without SQLITE_ENABLE_DBSTAT_VTAB:
    let page_size = pragma_u64(conn, "page_size");
    let page_count = pragma_u64(conn, "page_count");
    let freelist = pragma_u64(conn, "freelist_count");
    let live = page_count.saturating_sub(freelist) * page_size;
    totals.insert("personal", live);
    totals
}

pub fn get_storage_usage(conn: &Connection, db_path: &Path) -> DbResult<StorageUsage> {
    let page_size = pragma_u64(conn, "page_size");
    let wal_str = format!("{}-wal", db_path.display());
    let free_bytes = pragma_u64(conn, "freelist_count") * page_size + file_size(Path::new(&wal_str));
    let tables = measure_table_bytes(conn);
    let db_bytes = database_file_bytes(db_path);

    let mut pl_stmt = conn
        .prepare(
            "SELECT pl.id, pl.name, pl.type,
                    LENGTH(CAST(COALESCE(pl.payload, '') AS BLOB))
                    + COALESCE((SELECT LENGTH(CAST(pp.payload AS BLOB))
                                FROM playlist_payloads pp WHERE pp.playlist_id = pl.id), 0)
             FROM playlists pl",
        )
        .map_err(map_sqlite_err)?;
    let playlists: Vec<(String, String, String, u64)> = pl_stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get::<_, i64>(3)?.max(0) as u64,
            ))
        })
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;

    let mut cat_counts: HashMap<String, u64> = HashMap::new();
    let mut cnt_stmt = conn
        .prepare(
            "SELECT cat.playlist_id, COUNT(*)
             FROM content c
             INNER JOIN categories cat ON cat.id = c.category_id
             GROUP BY cat.playlist_id",
        )
        .map_err(map_sqlite_err)?;
    let cnt_rows = cnt_stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .map_err(map_sqlite_err)?;
    for row in cnt_rows {
        let (pid, cnt) = row.map_err(map_sqlite_err)?;
        cat_counts.insert(pid, cnt.max(0) as u64);
    }

    let total_pl_weight: u64 = playlists.iter().map(|p| p.3 + 256).sum();
    let total_catalog: u64 = cat_counts.values().sum();
    let table_playlists = *tables.get("playlists").unwrap_or(&0);
    let table_xtream = *tables.get("xtream").unwrap_or(&0);
    let table_epg = *tables.get("epg").unwrap_or(&0);
    let table_tmdb = *tables.get("tmdb").unwrap_or(&0);
    let table_personal = *tables.get("personal").unwrap_or(&0);

    let mut xtream_items = Vec::new();
    let mut m3u_items = Vec::new();
    let mut stalker_items = Vec::new();
    let mut xtream_pl_bytes = 0u64;

    for (id, name, pt, payload_bytes) in &playlists {
        let row_bytes = share_bytes(table_playlists, payload_bytes + 256, total_pl_weight);
        if pt == "xtream" {
            let cnt = cat_counts.get(id).copied().unwrap_or(0);
            let bytes = row_bytes + share_bytes(table_xtream, cnt, total_catalog);
            xtream_pl_bytes += row_bytes;
            xtream_items.push(StoragePartItem {
                id: id.clone(),
                label: name.clone(),
                bytes,
                count: Some(cnt),
            });
        } else if pt.starts_with("m3u") {
            m3u_items.push(StoragePartItem {
                id: id.clone(),
                label: name.clone(),
                bytes: row_bytes,
                count: None,
            });
        } else if pt == "stalker" {
            stalker_items.push(StoragePartItem {
                id: id.clone(),
                label: name.clone(),
                bytes: row_bytes,
                count: None,
            });
        }
    }

    let mut prog_counts: Vec<(String, u64)> = Vec::new();
    let mut prog_stmt = conn
        .prepare("SELECT COALESCE(source_url, ''), COUNT(*) FROM epg_programs GROUP BY source_url")
        .map_err(map_sqlite_err)?;
    let prog_rows = prog_stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .map_err(map_sqlite_err)?;
    for row in prog_rows {
        let (src, cnt) = row.map_err(map_sqlite_err)?;
        if !src.is_empty() {
            prog_counts.push((src, cnt.max(0) as u64));
        }
    }
    let total_progs: u64 = prog_counts.iter().map(|(_, c)| *c).sum();
    let epg_items: Vec<StoragePartItem> = prog_counts
        .into_iter()
        .map(|(src, cnt)| StoragePartItem {
            id: src.clone(),
            label: src,
            bytes: share_bytes(table_epg, cnt, total_progs),
            count: Some(cnt),
        })
        .collect();

    let m3u_bytes: u64 = m3u_items.iter().map(|i| i.bytes).sum();
    let stalker_bytes: u64 = stalker_items.iter().map(|i| i.bytes).sum();
    let measured_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    Ok(StorageUsage {
        measured_at,
        database_bytes: db_bytes,
        data_directory: db_path
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        free_disk_bytes: None,
        parts: vec![
            StoragePart {
                kind: StoragePartKind::Xtream,
                bytes: table_xtream + xtream_pl_bytes,
                estimated: xtream_items.len() > 1,
                items: xtream_items,
            },
            StoragePart {
                kind: StoragePartKind::M3u,
                bytes: m3u_bytes,
                estimated: false,
                items: m3u_items,
            },
            StoragePart {
                kind: StoragePartKind::Stalker,
                bytes: stalker_bytes,
                estimated: false,
                items: stalker_items,
            },
            StoragePart {
                kind: StoragePartKind::Epg,
                bytes: table_epg,
                estimated: epg_items.len() > 1,
                items: epg_items,
            },
            StoragePart {
                kind: StoragePartKind::Tmdb,
                bytes: table_tmdb,
                estimated: false,
                items: Vec::new(),
            },
            StoragePart {
                kind: StoragePartKind::Personal,
                bytes: table_personal,
                estimated: false,
                items: Vec::new(),
            },
            StoragePart {
                kind: StoragePartKind::DbFree,
                bytes: free_bytes,
                estimated: false,
                items: Vec::new(),
            },
        ],
    })
}

pub fn compact_database(conn: &mut Connection) -> DbResult<()> {
    conn.execute_batch("PRAGMA temp_store = FILE;")
        .map_err(map_sqlite_err)?;
    let res = conn.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);");
    let _ = conn.execute_batch("PRAGMA temp_store = MEMORY;");
    res.map_err(map_sqlite_err)
}
