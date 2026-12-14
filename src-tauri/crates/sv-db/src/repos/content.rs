use std::collections::HashMap;

use rusqlite::params;
use sv_core::{XtreamCatalogItemType, XtreamContentType};

use crate::error::{map_sqlite_err, DbResult};
use crate::repos::app_state::set_app_state;
use crate::repos::types::{
    ContentPage, ContentPageQuery, ContentRow, ContentSort, RecentlyAddedItem, XtreamContentInput,
};
use crate::writer::{OperationContext, BATCH_SIZE};

fn catalog_item_type_str(t: XtreamCatalogItemType) -> &'static str {
    match t {
        XtreamCatalogItemType::Live => "live",
        XtreamCatalogItemType::Movie => "movie",
        XtreamCatalogItemType::Series => "series",
    }
}

fn catalog_to_category_type(t: XtreamCatalogItemType) -> XtreamContentType {
    match t {
        XtreamCatalogItemType::Live => XtreamContentType::Live,
        XtreamCatalogItemType::Movie => XtreamContentType::Movies,
        XtreamCatalogItemType::Series => XtreamContentType::Series,
    }
}

pub(crate) fn map_content_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ContentRow> {
    Ok(ContentRow {
        id: row.get("id")?,
        category_id: row.get("category_id")?,
        title: row.get("title")?,
        rating: row.get("rating")?,
        added: row.get("added")?,
        catalog_added: row.get("catalog_added")?,
        poster_url: row.get("poster_url")?,
        backdrop_url: row.get("backdrop_url")?,
        tmdb_id: row.get("tmdb_id")?,
        release_year: row.get("release_year")?,
        original_title: row.get("original_title")?,
        epg_channel_id: row.get("epg_channel_id")?,
        tv_archive: row.get("tv_archive")?,
        tv_archive_duration: row.get("tv_archive_duration")?,
        direct_source: row.get("direct_source")?,
        xtream_id: row.get("xtream_id")?,
        content_type: row.get("type")?,
    })
}

pub fn save_xtream_content(
    conn: &mut rusqlite::Connection,
    ctx: &mut OperationContext,
    playlist_id: &str,
    content_type: XtreamCatalogItemType,
    items: &[XtreamContentInput],
) -> DbResult<usize> {
    let cat_type = catalog_to_category_type(content_type);
    let type_str = catalog_item_type_str(content_type);

    let category_map: HashMap<i64, i64> = {
        let mut stmt = conn
            .prepare(
                "SELECT xtream_id, id FROM categories WHERE playlist_id = ?1 AND type = ?2",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map([playlist_id, cat_type.as_category_type()], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(map_sqlite_err)?
            .collect::<Result<HashMap<_, _>, _>>()
            .map_err(map_sqlite_err)?;
        rows
    };

    let resolved: Vec<(i64, &XtreamContentInput)> = items
        .iter()
        .filter_map(|item| {
            category_map
                .get(&item.category_xtream_id)
                .map(|&cat_id| (cat_id, item))
        })
        .collect();

    set_app_state(
        conn,
        &format!("xtream-import-status:{playlist_id}:{type_str}"),
        "importing",
    )?;

    let total = resolved.len() as u64;
    let mut processed: u64 = 0;

    for chunk in resolved.chunks(BATCH_SIZE) {
        ctx.check_cancelled()?;
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO content (
                        category_id, title, rating, added, catalog_added,
                        poster_url, backdrop_url, tmdb_id, release_year, original_title,
                        epg_channel_id, tv_archive, tv_archive_duration, direct_source,
                        xtream_id, type
                    ) VALUES (
                        ?1, ?2, ?3, ?4, ?5,
                        ?6, ?7, ?8, ?9, ?10,
                        ?11, ?12, ?13, ?14,
                        ?15, ?16
                    )
                    ON CONFLICT(category_id, type, xtream_id) DO NOTHING",
                )
                .map_err(map_sqlite_err)?;

            for &(cat_id, item) in chunk {
                stmt.execute(params![
                    cat_id,
                    item.title,
                    item.rating,
                    item.added,
                    item.catalog_added,
                    item.poster_url,
                    item.backdrop_url,
                    item.tmdb_id,
                    item.release_year,
                    item.original_title,
                    item.epg_channel_id,
                    item.tv_archive,
                    item.tv_archive_duration,
                    item.direct_source,
                    item.xtream_id,
                    type_str,
                ])
                .map_err(map_sqlite_err)?;
            }
        }
        tx.commit().map_err(map_sqlite_err)?;
        processed += chunk.len() as u64;
        ctx.report_progress("saving-content", processed, Some(total));
    }

    set_app_state(
        conn,
        &format!("xtream-import-status:{playlist_id}:{type_str}"),
        "completed",
    )?;
    Ok(processed as usize)
}

pub fn has_content(
    conn: &rusqlite::Connection,
    playlist_id: &str,
    content_type: XtreamCatalogItemType,
) -> DbResult<bool> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM content c
             INNER JOIN categories cat ON cat.id = c.category_id
             WHERE cat.playlist_id = ?1 AND c.type = ?2",
            [playlist_id, catalog_item_type_str(content_type)],
            |r| r.get(0),
        )
        .map_err(map_sqlite_err)?;
    Ok(count > 0)
}

pub fn get_content_page(
    conn: &rusqlite::Connection,
    query: &ContentPageQuery,
    parental_lock_active: bool,
) -> DbResult<ContentPage> {
    let type_str = catalog_item_type_str(query.content_type);
    let lock_clause = if parental_lock_active {
        "AND COALESCE(cat.locked, 0) = 0"
    } else {
        ""
    };
    let cat_clause = if query.category_id.is_some() {
        "AND c.category_id = ?3"
    } else {
        ""
    };
    let order_by = match query.sort_by.unwrap_or(ContentSort::Default) {
        ContentSort::TitleAsc => "c.title COLLATE NOCASE ASC, c.id ASC",
        ContentSort::TitleDesc => "c.title COLLATE NOCASE DESC, c.id DESC",
        ContentSort::AddedDesc => "c.added DESC, c.id DESC",
        ContentSort::RatingDesc => "CAST(COALESCE(NULLIF(c.rating, ''), '0') AS REAL) DESC, c.id ASC",
        ContentSort::Default => {
            if query.content_type == XtreamCatalogItemType::Live {
                "c.id ASC"
            } else {
                "c.added DESC, c.id ASC"
            }
        }
    };

    let where_sql = format!(
        "FROM content c
         INNER JOIN categories cat ON cat.id = c.category_id
         WHERE cat.playlist_id = ?1
           AND c.type = ?2
           AND COALESCE(cat.hidden, 0) = 0
           {lock_clause}
           {cat_clause}"
    );

    let total: u64 = if let Some(cat_id) = query.category_id {
        conn.query_row(
            &format!("SELECT COUNT(*) {where_sql}"),
            params![query.playlist_id, type_str, cat_id],
            |r| r.get::<_, i64>(0),
        )
    } else {
        conn.query_row(
            &format!("SELECT COUNT(*) {where_sql}"),
            params![query.playlist_id, type_str],
            |r| r.get::<_, i64>(0),
        )
    }
    .map_err(map_sqlite_err)?
    .max(0) as u64;

    let limit = query.limit.clamp(1, 1000) as i64;
    let offset = query.offset as i64;

    let select_sql = format!(
        "SELECT c.* {where_sql} ORDER BY {order_by} LIMIT ?{} OFFSET ?{}",
        if query.category_id.is_some() { 4 } else { 3 },
        if query.category_id.is_some() { 5 } else { 4 }
    );

    let mut stmt = conn.prepare(&select_sql).map_err(map_sqlite_err)?;
    let items: Vec<ContentRow> = if let Some(cat_id) = query.category_id {
        stmt.query_map(
            params![query.playlist_id, type_str, cat_id, limit, offset],
            map_content_row,
        )
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?
    } else {
        stmt.query_map(
            params![query.playlist_id, type_str, limit, offset],
            map_content_row,
        )
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?
    };

    Ok(ContentPage {
        items,
        total,
        offset: query.offset,
        limit: query.limit,
    })
}

pub fn get_xtream_recently_added(
    conn: &rusqlite::Connection,
    kind: Option<XtreamCatalogItemType>,
    limit: usize,
    playlist_type: Option<&str>,
    parental_lock_active: bool,
) -> DbResult<Vec<RecentlyAddedItem>> {
    let clamped_limit = limit.clamp(1, 200) as i64;
    let lock_clause = if parental_lock_active {
        "AND COALESCE(cat.locked, 0) = 0"
    } else {
        ""
    };
    let type_clause = match kind {
        Some(XtreamCatalogItemType::Movie) => "AND c.type = 'movie'",
        Some(XtreamCatalogItemType::Series) => "AND c.type = 'series'",
        _ => "AND c.type IN ('movie', 'series')",
    };
    let playlist_type_clause = if playlist_type.is_some() {
        "AND p.type = ?2"
    } else {
        ""
    };

    let sql = format!(
        "SELECT c.*, p.id AS playlist_id, p.name AS playlist_name
         FROM content c
         INNER JOIN categories cat ON cat.id = c.category_id
         INNER JOIN playlists p ON p.id = cat.playlist_id
         WHERE COALESCE(cat.hidden, 0) = 0
           {lock_clause}
           {type_clause}
           {playlist_type_clause}
           AND c.added IS NOT NULL
           AND c.added <> ''
         ORDER BY c.added DESC
         LIMIT ?1"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let map_item = |r: &rusqlite::Row<'_>| {
        Ok(RecentlyAddedItem {
            content: map_content_row(r)?,
            playlist_id: r.get("playlist_id")?,
            playlist_name: r.get("playlist_name")?,
        })
    };

    let rows = if let Some(pt) = playlist_type {
        stmt.query_map(params![clamped_limit, pt], map_item)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?
    } else {
        stmt.query_map(params![clamped_limit], map_item)
            .map_err(map_sqlite_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sqlite_err)?
    };
    Ok(rows)
}
