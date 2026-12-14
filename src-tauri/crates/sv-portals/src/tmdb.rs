use serde_json::Value;
use sv_core::{AppError, TmdbSettings};
use sv_db::{DbHandle, TmdbCacheEntry};

use crate::http::{PortalCancelToken, PortalHttpClient};
use crate::tmdb_cache::{
    is_tmdb_entry_fresh, normalize_tmdb_language, read_tmdb_cache, require_tmdb_api_key,
    tmdb_get_json, write_tmdb_cache, TmdbMediaType, TMDB_DEFAULT_BASE_URL,
    TMDB_DETAILS_CACHE_TTL_SECS, TMDB_NEGATIVE_CACHE_TTL_SECS,
};

#[derive(Clone)]
pub struct TmdbClient {
    pub(crate) base_url: String,
    pub(crate) settings: TmdbSettings,
    pub(crate) http: PortalHttpClient,
    pub(crate) db: Option<DbHandle>,
}

impl TmdbClient {
    pub fn new(settings: TmdbSettings, http: PortalHttpClient, db: Option<DbHandle>) -> Self {
        Self::with_base_url(TMDB_DEFAULT_BASE_URL, settings, http, db)
    }

    pub fn with_base_url(
        base_url: impl Into<String>,
        settings: TmdbSettings,
        http: PortalHttpClient,
        db: Option<DbHandle>,
    ) -> Self {
        let trimmed = base_url.into().trim().trim_end_matches('/').to_string();
        Self {
            base_url: if trimmed.is_empty() {
                TMDB_DEFAULT_BASE_URL.to_string()
            } else {
                trimmed
            },
            settings,
            http,
            db,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.settings.enabled
            && self.settings.api_key.as_deref().is_some_and(|k| !k.trim().is_empty())
    }

    pub async fn search_movie(
        &self,
        query: &str,
        year: Option<i32>,
        language: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        self.search(TmdbMediaType::Movie, query, year, language, cancel).await
    }

    pub async fn search_tv(
        &self,
        query: &str,
        year: Option<i32>,
        language: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        self.search(TmdbMediaType::Tv, query, year, language, cancel).await
    }

    async fn search(
        &self,
        media_type: TmdbMediaType,
        query: &str,
        year: Option<i32>,
        language: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        let api_key = require_tmdb_api_key(&self.settings)?;
        let clean_query = query.trim();
        if clean_query.is_empty() {
            return Ok(Vec::new());
        }
        let lang = normalize_tmdb_language(language);
        let lookup_key = format!(
            "title:{}|year:{}|v5",
            clean_query.to_lowercase(),
            year.map(|y| y.to_string()).unwrap_or_default()
        );

        if let Some(entry) = read_tmdb_cache(&self.db, media_type.as_str(), &lookup_key, &lang).await? {
            let ttl = if entry.tmdb_id.is_none() {
                TMDB_NEGATIVE_CACHE_TTL_SECS
            } else {
                TMDB_DETAILS_CACHE_TTL_SECS
            };
            if is_tmdb_entry_fresh(&entry, ttl) {
                if entry.tmdb_id.is_none() {
                    return Ok(Vec::new());
                }
                if let Some(Value::Array(arr)) = entry.payload.as_deref().and_then(|p| serde_json::from_str(p).ok()) {
                    return Ok(arr);
                }
            }
        }

        let path = format!("/search/{}", media_type.as_str());
        let mut params = vec![
            ("query".to_string(), clean_query.to_string()),
            ("language".to_string(), lang.clone()),
        ];
        if let Some(y) = year {
            let key = match media_type {
                TmdbMediaType::Movie => "year",
                TmdbMediaType::Tv => "first_air_date_year",
            };
            params.push((key.to_string(), y.to_string()));
        }

        let val = tmdb_get_json(&self.http, &self.base_url, &path, &params, api_key, cancel).await?;
        let results = val.get("results").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let top_id = results.first().and_then(|r| r.get("id")).and_then(|v| v.as_i64()).filter(|&id| id > 0);
        write_tmdb_cache(
            &self.db,
            TmdbCacheEntry {
                media_type: media_type.as_str().to_string(),
                lookup_key,
                language: lang,
                tmdb_id: top_id,
                payload: serde_json::to_string(&results).ok(),
                fetched_at: None,
            },
        )
        .await?;

        Ok(results)
    }

    pub async fn get_details(
        &self,
        media_type: TmdbMediaType,
        tmdb_id: i64,
        language: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Option<Value>, AppError> {
        let api_key = require_tmdb_api_key(&self.settings)?;
        if tmdb_id <= 0 {
            return Err(AppError::validation("TMDB id must be positive"));
        }
        let lang = normalize_tmdb_language(language);
        let lookup_key = format!("id:{tmdb_id}|v2");

        if let Some(entry) = read_tmdb_cache(&self.db, media_type.as_str(), &lookup_key, &lang).await? {
            let ttl = if entry.tmdb_id.is_none() {
                TMDB_NEGATIVE_CACHE_TTL_SECS
            } else {
                TMDB_DETAILS_CACHE_TTL_SECS
            };
            if is_tmdb_entry_fresh(&entry, ttl) {
                if entry.tmdb_id.is_none() {
                    return Ok(None);
                }
                if let Some(parsed) = entry.payload.as_deref().and_then(|p| serde_json::from_str(p).ok()) {
                    return Ok(Some(parsed));
                }
            }
        }

        let append = match media_type {
            TmdbMediaType::Movie => "credits,videos,recommendations,release_dates",
            TmdbMediaType::Tv => "credits,aggregate_credits,videos,recommendations,content_ratings",
        };
        let path = format!("/{}/{tmdb_id}", media_type.as_str());
        let params = vec![
            ("language".to_string(), lang.clone()),
            ("append_to_response".to_string(), append.to_string()),
        ];

        self.fetch_and_cache_entity(media_type.as_str(), &lookup_key, &lang, tmdb_id, &path, &params, api_key, cancel).await
    }

    pub async fn get_person(
        &self,
        person_id: i64,
        language: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Option<Value>, AppError> {
        let api_key = require_tmdb_api_key(&self.settings)?;
        if person_id <= 0 {
            return Err(AppError::validation("TMDB person id must be positive"));
        }
        let lang = normalize_tmdb_language(language);
        let lookup_key = format!("person:{person_id}|v1");

        if let Some(entry) = read_tmdb_cache(&self.db, "person", &lookup_key, &lang).await? {
            let ttl = if entry.tmdb_id.is_none() {
                TMDB_NEGATIVE_CACHE_TTL_SECS
            } else {
                TMDB_DETAILS_CACHE_TTL_SECS
            };
            if is_tmdb_entry_fresh(&entry, ttl) {
                if entry.tmdb_id.is_none() {
                    return Ok(None);
                }
                if let Some(parsed) = entry.payload.as_deref().and_then(|p| serde_json::from_str(p).ok()) {
                    return Ok(Some(parsed));
                }
            }
        }

        let path = format!("/person/{person_id}");
        let params = vec![
            ("language".to_string(), lang.clone()),
            ("append_to_response".to_string(), "combined_credits".to_string()),
        ];

        self.fetch_and_cache_entity("person", &lookup_key, &lang, person_id, &path, &params, api_key, cancel).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn fetch_and_cache_entity(
        &self,
        media_type: &str,
        lookup_key: &str,
        lang: &str,
        entity_id: i64,
        path: &str,
        params: &[(String, String)],
        api_key: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Option<Value>, AppError> {
        match tmdb_get_json(&self.http, &self.base_url, path, params, api_key, cancel).await {
            Ok(details) => {
                write_tmdb_cache(
                    &self.db,
                    TmdbCacheEntry {
                        media_type: media_type.to_string(),
                        lookup_key: lookup_key.to_string(),
                        language: lang.to_string(),
                        tmdb_id: Some(entity_id),
                        payload: serde_json::to_string(&details).ok(),
                        fetched_at: None,
                    },
                )
                .await?;
                Ok(Some(details))
            }
            Err(AppError::NotFound { .. }) => {
                write_tmdb_cache(
                    &self.db,
                    TmdbCacheEntry {
                        media_type: media_type.to_string(),
                        lookup_key: lookup_key.to_string(),
                        language: lang.to_string(),
                        tmdb_id: None,
                        payload: None,
                        fetched_at: None,
                    },
                )
                .await?;
                Ok(None)
            }
            Err(err) => Err(err),
        }
    }
}
