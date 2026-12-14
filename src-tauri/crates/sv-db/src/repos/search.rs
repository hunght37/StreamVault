use rusqlite::Connection;

use crate::error::DbResult;
use crate::repos::m3u_search::search_m3u_channels;
use crate::repos::search_stalker::search_stalker_payloads;
use crate::repos::search_text::{normalize_search_match_text, score_search_text_match};
use crate::repos::search_xtream::{search_table_content, ContentCandidate};
use crate::repos::types::{GlobalSearchOptions, GlobalSearchResult, SearchSource};

const MAX_GLOBAL_SEARCH_LIMIT: usize = 500;
const MAX_CANDIDATE_LIMIT: usize = 5_000;

fn candidate_to_result(c: ContentCandidate, src: SearchSource) -> GlobalSearchResult {
    GlobalSearchResult {
        source_type: src,
        content_type: c.content_type,
        playlist_id: c.playlist_id,
        playlist_name: c.playlist_name,
        id: c.id.to_string(),
        content_id: Some(c.id),
        category_id: Some(c.category_id),
        xtream_id: Some(c.xtream_id),
        title: c.title,
        rating: c.rating,
        added: c.added,
        poster_url: c.poster_url,
        epg_channel_id: c.epg_channel_id,
        tv_archive: c.tv_archive,
        tv_archive_duration: c.tv_archive_duration,
        direct_source: c.direct_source,
        stream_url: None,
        group_title: None,
        channel_id: None,
        radio: None,
        channel: None,
    }
}

pub fn global_search(
    conn: &Connection,
    opts: &GlobalSearchOptions,
    parental_lock_active: bool,
) -> DbResult<Vec<GlobalSearchResult>> {
    if opts.types.is_empty() || normalize_search_match_text(&opts.search_term).is_empty() {
        return Ok(Vec::new());
    }
    let limit = opts.limit.clamp(1, MAX_GLOBAL_SEARCH_LIMIT);
    let include_source = |src: SearchSource| {
        opts.sources
            .as_ref()
            .is_none_or(|list| list.is_empty() || list.contains(&src))
    };

    let mut scored: Vec<(u32, GlobalSearchResult)> = Vec::new();

    if include_source(SearchSource::Xtream) || include_source(SearchSource::Stalker) {
        let candidates = search_table_content(
            conn,
            &opts.search_term,
            &opts.types,
            None,
            opts.exclude_hidden,
            parental_lock_active,
            MAX_CANDIDATE_LIMIT,
        )?;
        for c in candidates {
            let src = if c.playlist_type == "stalker" {
                SearchSource::Stalker
            } else {
                SearchSource::Xtream
            };
            if !include_source(src) {
                continue;
            }
            if let Some(score) = score_search_text_match(&c.title, &opts.search_term) {
                scored.push((score, candidate_to_result(c, src)));
            }
        }
    }

    if include_source(SearchSource::M3u) && opts.types.iter().any(|t| t == "live") {
        let (m3u_rows, _) =
            search_m3u_channels(conn, &opts.search_term, opts.exclude_hidden, MAX_CANDIDATE_LIMIT)?;
        scored.extend(m3u_rows);
    }

    if include_source(SearchSource::Stalker) {
        scored.extend(search_stalker_payloads(
            conn,
            &opts.search_term,
            &opts.types,
            opts.exclude_hidden,
            parental_lock_active,
            MAX_CANDIDATE_LIMIT,
        )?);
    }

    scored.sort_by(|(sa, a), (sb, b)| {
        sa.cmp(sb)
            .then_with(|| a.playlist_name.cmp(&b.playlist_name))
            .then_with(|| a.playlist_id.cmp(&b.playlist_id))
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.id.cmp(&b.id))
    });

    Ok(scored
        .into_iter()
        .skip(opts.offset)
        .take(limit)
        .map(|(_, r)| r)
        .collect())
}

pub fn search_playlist_content(
    conn: &Connection,
    playlist_id: &str,
    search_term: &str,
    types: &[String],
    exclude_hidden: bool,
    parental_lock_active: bool,
    limit: usize,
) -> DbResult<Vec<GlobalSearchResult>> {
    if types.is_empty() || normalize_search_match_text(search_term).is_empty() {
        return Ok(Vec::new());
    }
    let candidates = search_table_content(
        conn,
        search_term,
        types,
        Some(playlist_id),
        exclude_hidden,
        parental_lock_active,
        limit.clamp(1, 500),
    )?;
    let mut scored: Vec<(u32, GlobalSearchResult)> = candidates
        .into_iter()
        .filter_map(|c| {
            let score = score_search_text_match(&c.title, search_term)?;
            Some((score, candidate_to_result(c, SearchSource::Xtream)))
        })
        .collect();
    scored.sort_by(|(sa, a), (sb, b)| sa.cmp(sb).then_with(|| a.title.cmp(&b.title)));
    Ok(scored.into_iter().take(limit).map(|(_, r)| r).collect())
}
