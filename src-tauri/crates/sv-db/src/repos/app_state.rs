use rusqlite::{Connection, OptionalExtension};

use crate::error::{map_sqlite_err, DbResult};

pub fn get_app_state(conn: &Connection, key: &str) -> DbResult<Option<String>> {
    conn.query_row(
        "SELECT value FROM app_state WHERE key = ?1",
        [key],
        |row| row.get(0),
    )
    .optional()
    .map_err(map_sqlite_err)
}

pub fn set_app_state(conn: &Connection, key: &str, value: &str) -> DbResult<()> {
    conn.execute(
        "INSERT INTO app_state (key, value, updated_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         ON CONFLICT(key) DO UPDATE SET
            value = excluded.value,
            updated_at = excluded.updated_at",
        [key, value],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn delete_app_state(conn: &Connection, key: &str) -> DbResult<()> {
    conn.execute("DELETE FROM app_state WHERE key = ?1", [key])
        .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn delete_app_state_prefix(conn: &Connection, prefix: &str) -> DbResult<()> {
    let escaped = prefix
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let pattern = format!("{escaped}%");
    conn.execute(
        "DELETE FROM app_state WHERE key LIKE ?1 ESCAPE '\\'",
        [pattern],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}
