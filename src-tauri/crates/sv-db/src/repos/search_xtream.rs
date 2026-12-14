use std::collections::HashSet;

use rusqlite::{types::Value as SqlValue, Connection};

use crate::error::{map_sqlite_err, DbResult};
use crate::repos::search_text::{
    build_compound_fts_match_query, build_compound_like_patterns,
    build_content_title_fts_match_query, build_glob_prefix_patterns, build_like_patterns,
    get_compound_residual_token_groups, get_search_word_plans, is_short_search_token_group,
    should_use_content_title_fts, should_use_content_title_prefix_index,
};

#[derive(Debug, Clone)]
pub(crate) struct ContentCandidate {
    pub id: i64,
    pub category_id: i64,
    pub title: String,
    pub rating: Option<String>,
    pub added: Option<String>,
    pub poster_url: Option<String>,
    pub epg_channel_id: Option<String>,
    pub tv_archive: Option<i32>,
    pub tv_archive_duration: Option<i32>,
    pub direct_source: Option<String>,
    pub xtream_id: i64,
    pub content_type: String,
    pub playlist_id: String,
    pub playlist_name: String,
    pub playlist_type: String,
}

fn map_candidate(r: &rusqlite::Row<'_>) -> rusqlite::Result<ContentCandidate> {
    Ok(ContentCandidate {
        id: r.get("id")?,
        category_id: r.get("category_id")?,
        title: r.get("title")?,
        rating: r.get("rating")?,
        added: r.get("added")?,
        poster_url: r.get("poster_url")?,
        epg_channel_id: r.get("epg_channel_id")?,
        tv_archive: r.get("tv_archive")?,
        tv_archive_duration: r.get("tv_archive_duration")?,
        direct_source: r.get("direct_source")?,
        xtream_id: r.get("xtream_id")?,
        content_type: r.get("type")?,
        playlist_id: r.get("playlist_id")?,
        playlist_name: r.get("playlist_name")?,
        playlist_type: r.get("playlist_type")?,
    })
}

fn build_types_in_clause(types: &[String], bind: &mut Vec<SqlValue>) -> String {
    types
        .iter()
        .map(|t| {
            bind.push(SqlValue::Text(t.clone()));
            format!("?{}", bind.len())
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn build_residual_like_clauses(groups: &[Vec<String>], bind: &mut Vec<SqlValue>) -> Vec<String> {
    let mut clauses = Vec::new();
    for tokens in groups {
        let mut ors = Vec::new();
        for token in tokens {
            for pat in build_like_patterns(token, false) {
                bind.push(SqlValue::Text(pat));
                ors.push(format!("c.title LIKE ?{} ESCAPE '\\'", bind.len()));
            }
        }
        if !ors.is_empty() {
            clauses.push(format!("({})", ors.join(" OR ")));
        }
    }
    clauses
}

fn query_content_with_fts(
    conn: &Connection,
    match_query: &str,
    types: &[String],
    playlist_id: Option<&str>,
    exclude_hidden: bool,
    parental_lock_active: bool,
    residual_groups: &[Vec<String>],
    limit: usize,
) -> DbResult<Vec<ContentCandidate>> {
    let mut bind = vec![SqlValue::Text(match_query.to_string())];
    let type_placeholders = build_types_in_clause(types, &mut bind);
    let playlist_clause = if let Some(pid) = playlist_id {
        bind.push(SqlValue::Text(pid.to_string()));
        format!("AND cat.playlist_id = ?{}", bind.len())
    } else {
        String::new()
    };
    let hidden_clause = if exclude_hidden {
        "AND COALESCE(cat.hidden, 0) = 0"
    } else {
        ""
    };
    let lock_clause = if parental_lock_active {
        "AND COALESCE(cat.locked, 0) = 0"
    } else {
        ""
    };
    let residual_clauses = build_residual_like_clauses(residual_groups, &mut bind);
    let residual_sql = if residual_clauses.is_empty() {
        String::new()
    } else {
        format!("AND {}", residual_clauses.join(" AND "))
    };
    bind.push(SqlValue::Integer(limit as i64));
    let limit_idx = bind.len();

    let sql = format!(
        "SELECT c.id, c.category_id, c.title, c.rating, c.added, c.poster_url,
                c.epg_channel_id, c.tv_archive, c.tv_archive_duration, c.direct_source,
                c.xtream_id, c.type, cat.playlist_id, p.name AS playlist_name, p.type AS playlist_type
         FROM content_title_fts
         INNER JOIN content AS c ON c.id = content_title_fts.rowid
         INNER JOIN categories AS cat ON c.category_id = cat.id
         INNER JOIN playlists AS p ON cat.playlist_id = p.id
         WHERE content_title_fts MATCH ?1
           AND c.type IN ({type_placeholders})
           {playlist_clause}
           {hidden_clause}
           {lock_clause}
           {residual_sql}
         ORDER BY rank, c.title
         LIMIT ?{limit_idx}"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(bind), map_candidate)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

fn query_content_with_prefix_index(
    conn: &Connection,
    search_term: &str,
    types: &[String],
    playlist_id: Option<&str>,
    exclude_hidden: bool,
    parental_lock_active: bool,
    limit: usize,
) -> DbResult<Vec<ContentCandidate>> {
    let plans = get_search_word_plans(search_term);
    if plans.is_empty() {
        return Ok(Vec::new());
    }

    let mut bind = Vec::new();
    let type_placeholders = build_types_in_clause(types, &mut bind);
    let playlist_clause = if let Some(pid) = playlist_id {
        bind.push(SqlValue::Text(pid.to_string()));
        format!("AND cat.playlist_id = ?{}", bind.len())
    } else {
        String::new()
    };

    let mut word_clauses = Vec::new();
    let mut group_index = 0usize;
    for plan in &plans {
        let mut token_clauses = Vec::new();
        for tokens in &plan.token_groups {
            let mut ors = Vec::new();
            if group_index == 0 && is_short_search_token_group(tokens) {
                for tok in tokens {
                    for pat in build_glob_prefix_patterns(tok) {
                        bind.push(SqlValue::Text(pat));
                        ors.push(format!("c.title GLOB ?{}", bind.len()));
                    }
                }
            } else {
                for tok in tokens {
                    for pat in build_like_patterns(tok, false) {
                        bind.push(SqlValue::Text(pat));
                        ors.push(format!("c.title LIKE ?{} ESCAPE '\\'", bind.len()));
                    }
                }
            }
            group_index += 1;
            if !ors.is_empty() {
                token_clauses.push(format!("({})", ors.join(" OR ")));
            }
        }
        if !token_clauses.is_empty() {
            word_clauses.push(format!("({})", token_clauses.join(" AND ")));
        }
    }
    if word_clauses.is_empty() {
        return Ok(Vec::new());
    }

    let hidden_clause = if exclude_hidden {
        "AND COALESCE(cat.hidden, 0) = 0"
    } else {
        ""
    };
    let lock_clause = if parental_lock_active {
        "AND COALESCE(cat.locked, 0) = 0"
    } else {
        ""
    };
    bind.push(SqlValue::Integer(limit as i64));
    let limit_idx = bind.len();

    let sql = format!(
        "SELECT c.id, c.category_id, c.title, c.rating, c.added, c.poster_url,
                c.epg_channel_id, c.tv_archive, c.tv_archive_duration, c.direct_source,
                c.xtream_id, c.type, cat.playlist_id, p.name AS playlist_name, p.type AS playlist_type
         FROM content AS c INDEXED BY idx_content_title
         INNER JOIN categories AS cat ON c.category_id = cat.id
         INNER JOIN playlists AS p ON cat.playlist_id = p.id
         WHERE c.type IN ({type_placeholders})
           {playlist_clause}
           AND {}
           {hidden_clause}
           {lock_clause}
         ORDER BY c.title
         LIMIT ?{limit_idx}",
        word_clauses.join(" AND ")
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(bind), map_candidate)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

fn query_content_with_like_scan(
    conn: &Connection,
    search_term: &str,
    types: &[String],
    playlist_id: Option<&str>,
    exclude_hidden: bool,
    parental_lock_active: bool,
    limit: usize,
) -> DbResult<Vec<ContentCandidate>> {
    let plans = get_search_word_plans(search_term);
    if plans.is_empty() {
        return Ok(Vec::new());
    }

    let mut bind = Vec::new();
    let type_placeholders = build_types_in_clause(types, &mut bind);
    let playlist_clause = if let Some(pid) = playlist_id {
        bind.push(SqlValue::Text(pid.to_string()));
        format!("AND cat.playlist_id = ?{}", bind.len())
    } else {
        String::new()
    };

    let mut word_clauses = Vec::new();
    let mut group_index = 0usize;
    for plan in &plans {
        let mut token_clauses = Vec::new();
        for tokens in &plan.token_groups {
            let prefix_only = group_index == 0 && is_short_search_token_group(tokens);
            group_index += 1;
            let mut ors = Vec::new();
            for tok in tokens {
                for pat in build_like_patterns(tok, prefix_only) {
                    bind.push(SqlValue::Text(pat));
                    ors.push(format!("c.title LIKE ?{} ESCAPE '\\'", bind.len()));
                }
            }
            if !ors.is_empty() {
                token_clauses.push(format!("({})", ors.join(" OR ")));
            }
        }
        let token_arm = if token_clauses.is_empty() {
            None
        } else {
            Some(format!("({})", token_clauses.join(" AND ")))
        };
        if let Some(compound) = &plan.compound {
            let mut comp_ors = Vec::new();
            for pat in build_compound_like_patterns(compound) {
                bind.push(SqlValue::Text(pat));
                comp_ors.push(format!("c.title LIKE ?{} ESCAPE '\\'", bind.len()));
            }
            match (token_arm, comp_ors.is_empty()) {
                (Some(t), false) => word_clauses.push(format!("({t} OR {})", comp_ors.join(" OR "))),
                (Some(t), true) => word_clauses.push(t),
                (None, false) => word_clauses.push(format!("({})", comp_ors.join(" OR "))),
                (None, true) => {}
            }
        } else if let Some(t) = token_arm {
            word_clauses.push(t);
        }
    }
    if word_clauses.is_empty() {
        return Ok(Vec::new());
    }

    let hidden_clause = if exclude_hidden {
        "AND COALESCE(cat.hidden, 0) = 0"
    } else {
        ""
    };
    let lock_clause = if parental_lock_active {
        "AND COALESCE(cat.locked, 0) = 0"
    } else {
        ""
    };
    bind.push(SqlValue::Integer(limit as i64));
    let limit_idx = bind.len();

    let sql = format!(
        "SELECT c.id, c.category_id, c.title, c.rating, c.added, c.poster_url,
                c.epg_channel_id, c.tv_archive, c.tv_archive_duration, c.direct_source,
                c.xtream_id, c.type, cat.playlist_id, p.name AS playlist_name, p.type AS playlist_type
         FROM content AS c
         INNER JOIN categories AS cat ON c.category_id = cat.id
         INNER JOIN playlists AS p ON cat.playlist_id = p.id
         WHERE c.type IN ({type_placeholders})
           {playlist_clause}
           AND {}
           {hidden_clause}
           {lock_clause}
         ORDER BY c.title
         LIMIT ?{limit_idx}",
        word_clauses.join(" AND ")
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(bind), map_candidate)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub(crate) fn search_table_content(
    conn: &Connection,
    search_term: &str,
    types: &[String],
    playlist_id: Option<&str>,
    exclude_hidden: bool,
    parental_lock_active: bool,
    candidate_limit: usize,
) -> DbResult<Vec<ContentCandidate>> {
    if types.is_empty() {
        return Ok(Vec::new());
    }
    if should_use_content_title_prefix_index(search_term) {
        let mut candidates = query_content_with_prefix_index(
            conn,
            search_term,
            types,
            playlist_id,
            exclude_hidden,
            parental_lock_active,
            candidate_limit,
        )?;
        let compound_q = build_compound_fts_match_query(search_term);
        if !compound_q.is_empty() {
            let residual = get_compound_residual_token_groups(search_term);
            if let Ok(comp_rows) = query_content_with_fts(
                conn,
                &compound_q,
                types,
                playlist_id,
                exclude_hidden,
                parental_lock_active,
                &residual,
                candidate_limit,
            ) {
                let mut seen: HashSet<i64> = candidates.iter().map(|c| c.id).collect();
                for row in comp_rows {
                    if seen.insert(row.id) {
                        candidates.push(row);
                    }
                }
            }
        }
        return Ok(candidates);
    }

    if should_use_content_title_fts(search_term) {
        let fts_q = build_content_title_fts_match_query(search_term);
        if let Ok(rows) = query_content_with_fts(
            conn,
            &fts_q,
            types,
            playlist_id,
            exclude_hidden,
            parental_lock_active,
            &[],
            candidate_limit,
        ) {
            if !rows.is_empty() {
                return Ok(rows);
            }
        }
    }

    query_content_with_like_scan(
        conn,
        search_term,
        types,
        playlist_id,
        exclude_hidden,
        parental_lock_active,
        candidate_limit,
    )
}
