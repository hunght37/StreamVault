use sv_core::{AppError, VodAlternativeSource};
use sv_db::vod_pins::{
    clear_vod_source_pin, get_vod_alternatives, get_vod_source_pin, pin_vod_source,
};
use sv_db::{DbHandle, VodSourcePin};

pub use crate::title_norm::{
    normalize_title, normalize_title_keys, release_tag_year, NormalizedTitleKeys,
};

const TMDB_PREFIX: &str = "tmdb:";
const TITLE_PREFIX: &str = "title:";

pub fn build_vod_source_match_key(
    tmdb_id: Option<i64>,
    title: Option<&str>,
    year: Option<i32>,
) -> Option<String> {
    if let Some(id) = tmdb_id.filter(|&id| id > 0) {
        return Some(format!("{TMDB_PREFIX}{id}"));
    }
    let base = normalize_title_keys(title).base;
    if base.is_empty() {
        return None;
    }
    let year_part = year.map(|y| y.to_string()).unwrap_or_default();
    Some(format!("{TITLE_PREFIX}{base}:{year_part}"))
}

pub fn build_vod_source_match_key_candidates(
    tmdb_id: Option<i64>,
    title: Option<&str>,
    year: Option<i32>,
) -> Vec<String> {
    let mut keys = Vec::new();
    let mut push = |k: Option<String>| {
        if let Some(key) = k {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    };
    if let Some(id) = tmdb_id.filter(|&id| id > 0) {
        push(Some(format!("{TMDB_PREFIX}{id}")));
    }
    push(build_vod_source_match_key(None, title, year));
    push(build_vod_source_match_key(None, title, None));
    keys
}

pub fn build_vod_source_match_key_write_keys(
    tmdb_id: Option<i64>,
    title: Option<&str>,
    year: Option<i32>,
) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(id) = tmdb_id.filter(|&id| id > 0) {
        keys.push(format!("{TMDB_PREFIX}{id}"));
    }
    if let Some(title_key) = build_vod_source_match_key(None, title, year) {
        let is_ambiguous = title_key.ends_with(':');
        let has_precise = !keys.is_empty();
        if !keys.contains(&title_key) && !(is_ambiguous && has_precise) {
            keys.push(title_key);
        }
    }
    keys
}

pub fn is_tmdb_match_key(key: &str) -> bool {
    key.starts_with(TMDB_PREFIX)
}

#[derive(Clone)]
pub struct VodMultisourceService {
    db: DbHandle,
}

impl VodMultisourceService {
    pub fn new(db: DbHandle) -> Self {
        Self { db }
    }

    pub async fn find_alternatives(
        &self,
        title: &str,
        tmdb_id: Option<i64>,
        exclude_playlist_id: Option<&str>,
    ) -> Result<Vec<VodAlternativeSource>, AppError> {
        let title = title.to_string();
        let exclude = exclude_playlist_id.map(str::to_string);
        let locked = self.db.is_parental_lock_active();
        self.db
            .read(move |conn| {
                get_vod_alternatives(conn, &title, tmdb_id, exclude.as_deref(), locked)
            })
            .await
    }

    pub async fn get_pinned_source(
        &self,
        tmdb_id: Option<i64>,
        title: Option<&str>,
        year: Option<i32>,
    ) -> Result<Option<VodSourcePin>, AppError> {
        let keys = build_vod_source_match_key_candidates(tmdb_id, title, year);
        if keys.is_empty() {
            return Ok(None);
        }
        self.db
            .read(move |conn| {
                let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
                get_vod_source_pin(conn, &refs)
            })
            .await
    }

    pub async fn pin_source(
        &self,
        tmdb_id: Option<i64>,
        title: Option<&str>,
        year: Option<i32>,
        playlist_id: String,
        content_id: i64,
        portal_type: String,
    ) -> Result<Vec<String>, AppError> {
        let keys = build_vod_source_match_key_write_keys(tmdb_id, title, year);
        if keys.is_empty() {
            return Err(AppError::validation(
                "Cannot pin VOD source without a TMDB id or normalized title",
            ));
        }
        let keys_clone = keys.clone();
        self.db
            .write("vod-pin-source", move |conn, _ctx| {
                for match_key in keys_clone {
                    pin_vod_source(
                        conn,
                        &VodSourcePin {
                            match_key,
                            playlist_id: playlist_id.clone(),
                            content_id,
                            portal_type: portal_type.clone(),
                            updated_at: None,
                        },
                    )?;
                }
                Ok(())
            })
            .await?;
        Ok(keys)
    }

    pub async fn clear_pin(
        &self,
        tmdb_id: Option<i64>,
        title: Option<&str>,
        year: Option<i32>,
    ) -> Result<(), AppError> {
        let keys = build_vod_source_match_key_write_keys(tmdb_id, title, year);
        if keys.is_empty() {
            return Ok(());
        }
        self.db
            .write("vod-clear-pin", move |conn, _ctx| {
                let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
                clear_vod_source_pin(conn, &refs)
            })
            .await
    }
}
