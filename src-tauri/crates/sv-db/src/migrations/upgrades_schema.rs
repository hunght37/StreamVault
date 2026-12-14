use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension};

use crate::error::{map_sqlite_err, DbResult};
use crate::migrations::tables::{favorites_table_sql, playlists_table_sql, PLAYLISTS_COLUMNS};

fn count_playlist_child_violations(conn: &Connection) -> DbResult<i64> {
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT m.name
             FROM sqlite_master AS m, pragma_foreign_key_list(m.name) AS f
             WHERE m.type = 'table' AND f.\"table\" = 'playlists'",
        )
        .map_err(map_sqlite_err)?;
    let children: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .map_err(map_sqlite_err)?
        .collect::<Result<_, _>>()
        .map_err(map_sqlite_err)?;
    drop(stmt);

    let mut total = 0i64;
    for child in children {
        let count: i64 = conn
            .query_row(
                &format!("SELECT COUNT(*) FROM pragma_foreign_key_check('{child}')"),
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        total += count;
    }
    Ok(total)
}

pub fn ensure_playlists_payload_last(conn: &mut Connection) -> DbResult<()> {
    let mut stmt = conn
        .prepare("SELECT name FROM pragma_table_info('playlists')")
        .map_err(map_sqlite_err)?;
    let names: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .map_err(map_sqlite_err)?
        .collect::<Result<_, _>>()
        .map_err(map_sqlite_err)?;
    drop(stmt);

    if names.is_empty() || names.last().map(String::as_str) == Some("payload") {
        return Ok(());
    }

    let canonical: Vec<&str> = PLAYLISTS_COLUMNS.iter().map(|(n, _)| *n).collect();
    if canonical.iter().any(|c| !names.iter().any(|n| n == c)) {
        return Ok(());
    }

    let col_list = canonical
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let before = count_playlist_child_violations(conn)?;
    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(map_sqlite_err)?;

    let res = (|| -> DbResult<()> {
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        tx.execute_batch("DROP TABLE IF EXISTS playlists_payload_rebuild;")
            .map_err(map_sqlite_err)?;
        tx.execute_batch(&playlists_table_sql("playlists_payload_rebuild"))
            .map_err(map_sqlite_err)?;
        tx.execute_batch(&format!(
            "INSERT INTO playlists_payload_rebuild ({col_list}) SELECT {col_list} FROM playlists;"
        ))
        .map_err(map_sqlite_err)?;

        let mut dep_stmt = tx
            .prepare(
                "SELECT sql FROM sqlite_master
                 WHERE tbl_name = 'playlists' AND type IN ('index', 'trigger') AND sql IS NOT NULL
                 ORDER BY type = 'trigger', name",
            )
            .map_err(map_sqlite_err)?;
        let dependents: Vec<String> = dep_stmt
            .query_map([], |r| r.get(0))
            .map_err(map_sqlite_err)?
            .collect::<Result<_, _>>()
            .map_err(map_sqlite_err)?;
        drop(dep_stmt);

        tx.execute_batch(
            "DROP TABLE playlists;
             ALTER TABLE playlists_payload_rebuild RENAME TO playlists;",
        )
        .map_err(map_sqlite_err)?;
        for dep in dependents {
            tx.execute_batch(&dep).map_err(map_sqlite_err)?;
        }
        let after = count_playlist_child_violations(&tx)?;
        if after > before {
            return Err(sv_core::AppError::database(
                "playlists rebuild introduced foreign key violations",
            ));
        }
        tx.commit().map_err(map_sqlite_err)
    })();

    let _ = conn.execute_batch("PRAGMA foreign_keys = ON;");
    res
}

pub fn ensure_durable_favorites(conn: &mut Connection) -> DbResult<()> {
    let mut stmt = conn
        .prepare("PRAGMA table_info('favorites')")
        .map_err(map_sqlite_err)?;
    let cols: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(map_sqlite_err)?
        .collect::<Result<_, _>>()
        .map_err(map_sqlite_err)?;
    drop(stmt);

    if cols.iter().any(|c| c == "xtream_id") {
        return Ok(());
    }

    let mut orphan_stmt = conn
        .prepare(
            "SELECT f.id FROM favorites f
             LEFT JOIN playlists p ON p.id = f.playlist_id
             WHERE p.id IS NULL",
        )
        .map_err(map_sqlite_err)?;
    let orphan_ids: HashSet<i64> = orphan_stmt
        .query_map([], |r| r.get(0))
        .map_err(map_sqlite_err)?
        .collect::<Result<_, _>>()
        .map_err(map_sqlite_err)?;
    drop(orphan_stmt);

    let mut content_stmt = conn
        .prepare("PRAGMA table_info('content')")
        .map_err(map_sqlite_err)?;
    let content_cols: HashSet<String> = content_stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(map_sqlite_err)?
        .collect::<Result<_, _>>()
        .map_err(map_sqlite_err)?;
    drop(content_stmt);
    let col_or_null = |name: &str| -> String {
        if content_cols.contains(name) {
            format!("c.{name}")
        } else {
            format!("NULL AS {name}")
        }
    };
    let sel_poster = col_or_null("poster_url");
    let sel_backdrop = col_or_null("backdrop_url");
    let sel_tmdb = col_or_null("tmdb_id");
    let sel_year = col_or_null("release_year");
    let sel_orig = col_or_null("original_title");

    let fk_on: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap_or(1);
    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(map_sqlite_err)?;

    let res = (|| -> DbResult<()> {
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        tx.execute_batch(&favorites_table_sql("favorites_durable"))
            .map_err(map_sqlite_err)?;
        tx.execute_batch(&format!(
            "INSERT INTO favorites_durable
            (id, content_id, playlist_id, xtream_id, type, title, poster_url,
             backdrop_url, tmdb_id, release_year, original_title, added_at, position)
            SELECT id, content_id, playlist_id, xtream_id, type, title, poster_url,
                   backdrop_url, tmdb_id, release_year, original_title, added_at, position
            FROM (
                SELECT f.id, c.id AS content_id, f.playlist_id,
                    COALESCE(c.xtream_id, -f.id) AS xtream_id,
                    COALESCE(c.type, 'movie') AS type,
                    COALESCE(c.title, 'Saved favorite') AS title,
                    {sel_poster}, {sel_backdrop}, {sel_tmdb}, {sel_year}, {sel_orig},
                    f.added_at, f.position,
                    ROW_NUMBER() OVER (
                        PARTITION BY f.playlist_id, COALESCE(c.type, 'movie'), COALESCE(c.xtream_id, -f.id)
                        ORDER BY f.id
                    ) AS identity_rank
                FROM favorites f LEFT JOIN content c ON c.id = f.content_id
            ) WHERE identity_rank = 1;
            DROP TABLE favorites;
            ALTER TABLE favorites_durable RENAME TO favorites;
            CREATE UNIQUE INDEX favorites_content_playlist_unique ON favorites(content_id, playlist_id);
            CREATE INDEX favorites_playlist_idx ON favorites(playlist_id);
            CREATE INDEX favorites_content_idx ON favorites(content_id);"
        ))
        .map_err(map_sqlite_err)?;

        let mut fk_stmt = tx
            .prepare("PRAGMA foreign_key_check(favorites)")
            .map_err(map_sqlite_err)?;
        let violations: Vec<(i64, String)> = fk_stmt
            .query_map([], |r| Ok((r.get(1)?, r.get(2)?)))
            .map_err(map_sqlite_err)?
            .collect::<Result<_, _>>()
            .map_err(map_sqlite_err)?;
        drop(fk_stmt);

        if violations
            .iter()
            .any(|(rowid, parent)| parent != "playlists" || !orphan_ids.contains(rowid))
        {
            return Err(sv_core::AppError::database(
                "Favorites migration introduced a foreign key violation",
            ));
        }

        tx.commit().map_err(map_sqlite_err)
    })();

    let _ = conn.execute_batch(&format!(
        "PRAGMA foreign_keys = {};",
        if fk_on != 0 { "ON" } else { "OFF" }
    ));
    res
}

pub(crate) fn table_sql_opt(conn: &Connection, name: &str) -> DbResult<Option<String>> {
    conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |row| row.get::<_, Option<String>>(0),
    )
    .optional()
    .map(|opt| opt.flatten())
    .map_err(map_sqlite_err)
}
