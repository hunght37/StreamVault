use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use crate::error::{map_sqlite_err, DbResult};
use crate::migrations::tables::{
    content_title_fts_statement, CONTENT_TITLE_FTS_TRIGGER_STATEMENTS,
};

pub const CONTENT_TITLE_FTS_MIGRATION_KEY: &str = "migration:content-title-fts-trigram:v1";
pub const CONTENT_TITLE_FTS_DIACRITICS_MIGRATION_KEY: &str =
    "migration:content-title-fts-remove-diacritics:v1";
pub const CONTENT_TITLE_FTS_BUILD_CURSOR_KEY: &str =
    "migration:content-title-fts-build-cursor:v1";

pub const CONTENT_TITLE_FTS_STARTUP_REBUILD_LIMIT: i64 = 50_000;

const LIVE: &str = "content_title_fts";
const NEXT: &str = "content_title_fts_next";
const LIVE_TRIGGERS: &[&str] = &[
    "content_title_fts_ai",
    "content_title_fts_ad",
    "content_title_fts_au",
];
const NEXT_TRIGGERS: &[&str] = &[
    "content_title_fts_next_ai",
    "content_title_fts_next_ad",
    "content_title_fts_next_au",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentTitleFtsStartup {
    Current,
    Rebuilt,
    Deferred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentTitleFtsBatch {
    Pending,
    Done,
    Idle,
}

fn table_sql(conn: &Connection, table: &str) -> DbResult<Option<String>> {
    conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [table],
        |row| row.get::<_, Option<String>>(0),
    )
    .optional()
    .map(|opt| opt.flatten())
    .map_err(map_sqlite_err)
}

fn folds_diacritics(conn: &Connection, table: &str) -> DbResult<bool> {
    Ok(table_sql(conn, table)?
        .is_some_and(|sql| sql.contains("remove_diacritics")))
}

fn supports_trigram_diacritic_folding(conn: &Connection) -> bool {
    let probe = conn.execute_batch(
        "CREATE VIRTUAL TABLE temp.content_title_fts_probe USING fts5(
            title, tokenize='trigram remove_diacritics 1'
        );
        DROP TABLE temp.content_title_fts_probe;",
    );
    probe.is_ok()
}

fn migration_done(conn: &Connection, key: &str) -> DbResult<bool> {
    let val: Option<String> = conn
        .query_row(
            "SELECT value FROM app_state WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()
        .map_err(map_sqlite_err)?;
    Ok(val.as_deref() == Some("done"))
}

fn mark_done(conn: &Connection, folded: bool) -> DbResult<()> {
    let mut stmt = conn
        .prepare(
            "INSERT INTO app_state (key, value, updated_at)
             VALUES (?1, 'done', datetime('now'))
             ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at = excluded.updated_at",
        )
        .map_err(map_sqlite_err)?;
    if folded {
        stmt.execute([CONTENT_TITLE_FTS_DIACRITICS_MIGRATION_KEY])
            .map_err(map_sqlite_err)?;
    }
    stmt.execute([CONTENT_TITLE_FTS_MIGRATION_KEY])
        .map_err(map_sqlite_err)?;
    Ok(())
}

fn drop_triggers(conn: &Connection, names: &[&str]) -> DbResult<()> {
    for name in names {
        conn.execute_batch(&format!("DROP TRIGGER IF EXISTS {name};"))
            .map_err(map_sqlite_err)?;
    }
    Ok(())
}

fn discard_build(conn: &Connection) -> DbResult<()> {
    drop_triggers(conn, NEXT_TRIGGERS)?;
    conn.execute_batch(&format!("DROP TABLE IF EXISTS {NEXT};"))
        .map_err(map_sqlite_err)?;
    conn.execute(
        "DELETE FROM app_state WHERE key = ?1",
        [CONTENT_TITLE_FTS_BUILD_CURSOR_KEY],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

fn catalog_is_small(conn: &Connection, limit: i64) -> DbResult<bool> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM (SELECT 1 FROM content LIMIT ?1)",
            [limit + 1],
            |row| row.get(0),
        )
        .map_err(map_sqlite_err)?;
    Ok(count <= limit)
}

fn next_trigger_statements() -> Vec<String> {
    let cursor = format!(
        "(SELECT CAST(value AS INTEGER) FROM app_state WHERE key = '{CONTENT_TITLE_FTS_BUILD_CURSOR_KEY}')"
    );
    vec![
        format!(
            "CREATE TRIGGER IF NOT EXISTS {NEXT}_ai AFTER INSERT ON content
             WHEN new.id <= {cursor} BEGIN
                 INSERT INTO {NEXT}(rowid, title) VALUES (new.id, new.title);
             END"
        ),
        format!(
            "CREATE TRIGGER IF NOT EXISTS {NEXT}_ad AFTER DELETE ON content
             WHEN old.id <= {cursor} BEGIN
                 INSERT INTO {NEXT}({NEXT}, rowid, title) VALUES ('delete', old.id, old.title);
             END"
        ),
        format!(
            "CREATE TRIGGER IF NOT EXISTS {NEXT}_au AFTER UPDATE ON content BEGIN
                 INSERT INTO {NEXT}({NEXT}, rowid, title)
                 SELECT 'delete', old.id, old.title WHERE old.id <= {cursor};
                 INSERT INTO {NEXT}(rowid, title)
                 SELECT new.id, new.title WHERE new.id <= {cursor};
             END"
        ),
    ]
}

pub fn prepare_content_title_fts(
    conn: &mut Connection,
    startup_rebuild_limit: Option<i64>,
) -> DbResult<ContentTitleFtsStartup> {
    let limit = startup_rebuild_limit.unwrap_or(CONTENT_TITLE_FTS_STARTUP_REBUILD_LIMIT);
    let folded = migration_done(conn, CONTENT_TITLE_FTS_DIACRITICS_MIGRATION_KEY)?
        && folds_diacritics(conn, LIVE)?;
    let built = migration_done(conn, CONTENT_TITLE_FTS_MIGRATION_KEY)?;
    let fold = !folded && supports_trigram_diacritic_folding(conn);
    let current = folded || (!fold && built);

    if current {
        if table_sql(conn, NEXT)?.is_some() {
            let tx = conn.transaction().map_err(map_sqlite_err)?;
            discard_build(&tx)?;
            tx.commit().map_err(map_sqlite_err)?;
        }
        return Ok(ContentTitleFtsStartup::Current);
    }

    if catalog_is_small(conn, limit)? {
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        discard_build(&tx)?;
        tx.execute_batch(&format!("DROP TABLE IF EXISTS {LIVE};"))
            .map_err(map_sqlite_err)?;
        tx.execute_batch(&content_title_fts_statement(fold, LIVE))
            .map_err(map_sqlite_err)?;
        tx.execute(&format!("INSERT INTO {LIVE}({LIVE}) VALUES ('rebuild')"), [])
            .map_err(map_sqlite_err)?;
        mark_done(&tx, fold)?;
        tx.commit().map_err(map_sqlite_err)?;
        return Ok(ContentTitleFtsStartup::Rebuilt);
    }

    let tx = conn.transaction().map_err(map_sqlite_err)?;
    if let Some(pending) = table_sql(&tx, NEXT)? {
        if pending.contains("remove_diacritics") != fold {
            discard_build(&tx)?;
        }
    }
    tx.execute_batch(&content_title_fts_statement(fold, NEXT))
        .map_err(map_sqlite_err)?;
    tx.execute(
        "INSERT INTO app_state (key, value, updated_at)
         VALUES (?1, '0', datetime('now'))
         ON CONFLICT(key) DO NOTHING",
        [CONTENT_TITLE_FTS_BUILD_CURSOR_KEY],
    )
    .map_err(map_sqlite_err)?;
    for stmt in next_trigger_statements() {
        tx.execute_batch(&stmt).map_err(map_sqlite_err)?;
    }
    if !built {
        drop_triggers(&tx, LIVE_TRIGGERS)?;
    }
    tx.commit().map_err(map_sqlite_err)?;
    Ok(ContentTitleFtsStartup::Deferred)
}

pub fn is_content_title_fts_build_pending(conn: &Connection) -> DbResult<bool> {
    Ok(table_sql(conn, NEXT)?.is_some())
}

pub fn build_content_title_fts_batch(
    conn: &mut Connection,
    batch_size: i64,
) -> DbResult<ContentTitleFtsBatch> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(map_sqlite_err)?;
    if table_sql(&tx, NEXT)?.is_none() {
        return Ok(ContentTitleFtsBatch::Idle);
    }
    let cursor_str: Option<String> = tx
        .query_row(
            "SELECT value FROM app_state WHERE key = ?1",
            [CONTENT_TITLE_FTS_BUILD_CURSOR_KEY],
            |row| row.get(0),
        )
        .optional()
        .map_err(map_sqlite_err)?;
    let Some(cursor) = cursor_str.and_then(|s| s.parse::<i64>().ok()) else {
        discard_build(&tx)?;
        tx.commit().map_err(map_sqlite_err)?;
        return Ok(ContentTitleFtsBatch::Idle);
    };

    let offset = (batch_size - 1).max(0);
    let upper: Option<i64> = tx
        .query_row(
            "SELECT id FROM content WHERE id > ?1 ORDER BY id LIMIT 1 OFFSET ?2",
            [cursor, offset],
            |row| row.get(0),
        )
        .optional()
        .map_err(map_sqlite_err)?
        .or_else(|| {
            tx.query_row(
                "SELECT MAX(id) FROM content WHERE id > ?1",
                [cursor],
                |row| row.get::<_, Option<i64>>(0),
            )
            .ok()
            .flatten()
        });

    let Some(upper_id) = upper else {
        swap_in_built_index(&tx)?;
        tx.commit().map_err(map_sqlite_err)?;
        return Ok(ContentTitleFtsBatch::Done);
    };

    tx.execute(
        &format!(
            "INSERT INTO {NEXT}(rowid, title)
             SELECT id, title FROM content WHERE id > ?1 AND id <= ?2"
        ),
        [cursor, upper_id],
    )
    .map_err(map_sqlite_err)?;
    tx.execute(
        "UPDATE app_state SET value = ?1 WHERE key = ?2",
        rusqlite::params![upper_id.to_string(), CONTENT_TITLE_FTS_BUILD_CURSOR_KEY],
    )
    .map_err(map_sqlite_err)?;
    tx.commit().map_err(map_sqlite_err)?;
    Ok(ContentTitleFtsBatch::Pending)
}

fn swap_in_built_index(conn: &Connection) -> DbResult<()> {
    let folded = folds_diacritics(conn, NEXT)?;
    drop_triggers(conn, NEXT_TRIGGERS)?;
    drop_triggers(conn, LIVE_TRIGGERS)?;
    conn.execute_batch(&format!(
        "DROP TABLE IF EXISTS {LIVE};
         ALTER TABLE {NEXT} RENAME TO {LIVE};"
    ))
    .map_err(map_sqlite_err)?;
    for stmt in CONTENT_TITLE_FTS_TRIGGER_STATEMENTS {
        conn.execute_batch(stmt).map_err(map_sqlite_err)?;
    }
    conn.execute(
        "DELETE FROM app_state WHERE key = ?1",
        [CONTENT_TITLE_FTS_BUILD_CURSOR_KEY],
    )
    .map_err(map_sqlite_err)?;
    mark_done(conn, folded)
}
