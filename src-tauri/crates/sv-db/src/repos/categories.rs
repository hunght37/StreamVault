use std::collections::HashSet;

use rusqlite::{params, types::Value as SqlValue, Connection};
use sv_core::XtreamContentType;

use crate::error::{map_sqlite_err, DbResult};
use crate::repos::types::{CategoryRow, XtreamCategoryInput};

fn map_category_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CategoryRow> {
    Ok(CategoryRow {
        id: row.get("id")?,
        playlist_id: row.get("playlist_id")?,
        name: row.get("name")?,
        category_type: row.get("type")?,
        xtream_id: row.get("xtream_id")?,
        hidden: row.get::<_, Option<i64>>("hidden")?.unwrap_or(0) != 0,
        locked: row.get::<_, Option<i64>>("locked")?.unwrap_or(0) != 0,
        provider_order: row.get("provider_order")?,
    })
}

pub fn has_categories(
    conn: &Connection,
    playlist_id: &str,
    cat_type: XtreamContentType,
) -> DbResult<bool> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM categories WHERE playlist_id = ?1 AND type = ?2",
            [playlist_id, cat_type.as_category_type()],
            |r| r.get(0),
        )
        .map_err(map_sqlite_err)?;
    Ok(count > 0)
}

pub fn get_categories(
    conn: &Connection,
    playlist_id: &str,
    cat_type: XtreamContentType,
    parental_lock_active: bool,
) -> DbResult<Vec<CategoryRow>> {
    let lock_clause = if parental_lock_active {
        "AND COALESCE(locked, 0) = 0"
    } else {
        ""
    };
    let sql = format!(
        "SELECT id, playlist_id, name, type, xtream_id, hidden, locked, provider_order
         FROM categories
         WHERE playlist_id = ?1
           AND type = ?2
           AND COALESCE(hidden, 0) = 0
           {lock_clause}
         ORDER BY COALESCE(provider_order, id), id"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map([playlist_id, cat_type.as_category_type()], map_category_row)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub fn get_all_categories(
    conn: &Connection,
    playlist_id: &str,
    cat_type: XtreamContentType,
) -> DbResult<Vec<CategoryRow>> {
    get_all_categories_filtered(conn, playlist_id, cat_type, false)
}

pub fn get_all_categories_filtered(
    conn: &Connection,
    playlist_id: &str,
    cat_type: XtreamContentType,
    parental_lock_active: bool,
) -> DbResult<Vec<CategoryRow>> {
    let lock_clause = if parental_lock_active {
        "AND COALESCE(locked, 0) = 0"
    } else {
        ""
    };
    let sql = format!(
        "SELECT id, playlist_id, name, type, xtream_id, hidden, locked, provider_order
         FROM categories
         WHERE playlist_id = ?1 AND type = ?2
           {lock_clause}
         ORDER BY name COLLATE NOCASE"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map([playlist_id, cat_type.as_category_type()], map_category_row)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub fn save_xtream_categories(
    conn: &mut Connection,
    playlist_id: &str,
    cat_type: XtreamContentType,
    categories: &[XtreamCategoryInput],
    hidden_xtream_ids: &[i64],
    locked_xtream_ids: &[i64],
) -> DbResult<usize> {
    if categories.is_empty() {
        return Ok(0);
    }
    let hidden_set: HashSet<i64> = hidden_xtream_ids.iter().copied().collect();
    let locked_set: HashSet<i64> = locked_xtream_ids.iter().copied().collect();
    let type_str = cat_type.as_category_type();

    let tx = conn.transaction().map_err(map_sqlite_err)?;
    let mut inserted = 0usize;
    {
        let mut stmt = tx
            .prepare(
                "INSERT INTO categories (playlist_id, name, type, xtream_id, hidden, locked, provider_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(playlist_id, type, xtream_id) DO UPDATE SET
                    name = excluded.name,
                    provider_order = excluded.provider_order",
            )
            .map_err(map_sqlite_err)?;

        for (order, cat) in categories.iter().enumerate() {
            let hidden = i64::from(hidden_set.contains(&cat.category_id));
            let locked = i64::from(locked_set.contains(&cat.category_id));
            let changed = stmt
                .execute(params![
                    playlist_id,
                    cat.category_name,
                    type_str,
                    cat.category_id,
                    hidden,
                    locked,
                    order as i64,
                ])
                .map_err(map_sqlite_err)?;
            inserted += changed;
        }
    }
    tx.commit().map_err(map_sqlite_err)?;
    Ok(inserted)
}

pub fn set_category_visibility(
    conn: &mut Connection,
    category_ids: &[i64],
    hidden: bool,
) -> DbResult<()> {
    if category_ids.is_empty() {
        return Ok(());
    }
    let hidden_val = i64::from(hidden);
    let tx = conn.transaction().map_err(map_sqlite_err)?;
    for chunk in category_ids.chunks(500) {
        let placeholders = (1..=chunk.len())
            .map(|i| format!("?{}", i + 1))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!("UPDATE categories SET hidden = ?1 WHERE id IN ({placeholders})");
        let mut bind: Vec<SqlValue> = Vec::with_capacity(chunk.len() + 1);
        bind.push(SqlValue::Integer(hidden_val));
        for &id in chunk {
            bind.push(SqlValue::Integer(id));
        }
        tx.execute(&sql, rusqlite::params_from_iter(bind))
            .map_err(map_sqlite_err)?;
    }
    tx.commit().map_err(map_sqlite_err)
}

pub fn set_category_locks(
    conn: &mut Connection,
    playlist_id: &str,
    cat_type: XtreamContentType,
    locked_xtream_ids: &[i64],
) -> DbResult<()> {
    let type_str = cat_type.as_category_type();
    let unique_ids: Vec<i64> = locked_xtream_ids
        .iter()
        .copied()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    let tx = conn.transaction().map_err(map_sqlite_err)?;
    tx.execute(
        "UPDATE categories SET locked = 0 WHERE playlist_id = ?1 AND type = ?2",
        [playlist_id, type_str],
    )
    .map_err(map_sqlite_err)?;

    for chunk in unique_ids.chunks(500) {
        let placeholders = (1..=chunk.len())
            .map(|i| format!("?{}", i + 2))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "UPDATE categories SET locked = 1
             WHERE playlist_id = ?1 AND type = ?2 AND xtream_id IN ({placeholders})"
        );
        let mut bind: Vec<SqlValue> = Vec::with_capacity(chunk.len() + 2);
        bind.push(SqlValue::Text(playlist_id.to_string()));
        bind.push(SqlValue::Text(type_str.to_string()));
        for &xid in chunk {
            bind.push(SqlValue::Integer(xid));
        }
        tx.execute(&sql, rusqlite::params_from_iter(bind))
            .map_err(map_sqlite_err)?;
    }

    tx.commit().map_err(map_sqlite_err)
}
