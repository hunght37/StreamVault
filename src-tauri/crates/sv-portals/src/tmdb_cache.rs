use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sv_core::{redact_error, AppError, TmdbSettings};
use sv_db::tmdb::{get_tmdb_metadata, set_tmdb_metadata};
use sv_db::{DbHandle, TmdbCacheEntry};

use crate::http::{PortalCancelToken, PortalHttpClient, PortalRequestOptions};
use crate::tmdb::TmdbClient;

pub const TMDB_DEFAULT_BASE_URL: &str = "https://api.themoviedb.org/3";
pub const TMDB_DETAILS_CACHE_TTL_SECS: i64 = 30 * 24 * 60 * 60;
pub const TMDB_NEGATIVE_CACHE_TTL_SECS: i64 = 7 * 24 * 60 * 60;
pub const TMDB_TRENDING_CACHE_TTL_SECS: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TmdbMediaType {
    Movie,
    Tv,
}

impl TmdbMediaType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Movie => "movie",
            Self::Tv => "tv",
        }
    }
}

impl TmdbClient {
    pub async fn get_trending(
        &self,
        media_type: TmdbMediaType,
        language: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        let api_key = require_tmdb_api_key(&self.settings)?;
        let lang = normalize_tmdb_language(language);
        let lookup_key = "trending:week|v1".to_string();

        if let Some(entry) = read_tmdb_cache(&self.db, media_type.as_str(), &lookup_key, &lang).await? {
            if is_tmdb_entry_fresh(&entry, TMDB_TRENDING_CACHE_TTL_SECS) {
                if let Some(Value::Array(arr)) = entry.payload.as_deref().and_then(|p| serde_json::from_str(p).ok()) {
                    return Ok(arr);
                }
            }
        }

        let path = format!("/trending/{}/week", media_type.as_str());
        let val = tmdb_get_json(&self.http, &self.base_url, &path, &[("language".to_string(), lang.clone())], api_key, cancel).await?;
        let results = val.get("results").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        write_tmdb_cache(
            &self.db,
            TmdbCacheEntry {
                media_type: media_type.as_str().to_string(),
                lookup_key,
                language: lang,
                tmdb_id: Some(1),
                payload: serde_json::to_string(&results).ok(),
                fetched_at: None,
            },
        )
        .await?;
        Ok(results)
    }

    pub async fn get_recommendations(
        &self,
        media_type: TmdbMediaType,
        tmdb_id: i64,
        language: &str,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Vec<Value>, AppError> {
        let api_key = require_tmdb_api_key(&self.settings)?;
        if tmdb_id <= 0 {
            return Err(AppError::validation("TMDB id must be positive"));
        }
        let lang = normalize_tmdb_language(language);
        let lookup_key = format!("recommendations:{tmdb_id}|v1");

        if let Some(entry) = read_tmdb_cache(&self.db, media_type.as_str(), &lookup_key, &lang).await? {
            let ttl = if entry.tmdb_id.is_none() { TMDB_NEGATIVE_CACHE_TTL_SECS } else { TMDB_TRENDING_CACHE_TTL_SECS };
            if is_tmdb_entry_fresh(&entry, ttl) {
                if entry.tmdb_id.is_none() {
                    return Ok(Vec::new());
                }
                if let Some(Value::Array(arr)) = entry.payload.as_deref().and_then(|p| serde_json::from_str(p).ok()) {
                    return Ok(arr);
                }
            }
        }

        let path = format!("/{}/{tmdb_id}/recommendations", media_type.as_str());
        match tmdb_get_json(&self.http, &self.base_url, &path, &[("language".to_string(), lang.clone())], api_key, cancel).await {
            Ok(val) => {
                let results = val.get("results").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                write_tmdb_cache(
                    &self.db,
                    TmdbCacheEntry {
                        media_type: media_type.as_str().to_string(),
                        lookup_key,
                        language: lang,
                        tmdb_id: if results.is_empty() { None } else { Some(tmdb_id) },
                        payload: serde_json::to_string(&results).ok(),
                        fetched_at: None,
                    },
                )
                .await?;
                Ok(results)
            }
            Err(AppError::NotFound { .. }) => {
                write_tmdb_cache(
                    &self.db,
                    TmdbCacheEntry {
                        media_type: media_type.as_str().to_string(),
                        lookup_key,
                        language: lang,
                        tmdb_id: None,
                        payload: None,
                        fetched_at: None,
                    },
                )
                .await?;
                Ok(Vec::new())
            }
            Err(err) => Err(err),
        }
    }

    pub async fn validate_api_key(&self, cancel: Option<&PortalCancelToken>) -> bool {
        let Ok(api_key) = require_tmdb_api_key(&self.settings) else {
            return false;
        };
        tmdb_get_json(&self.http, &self.base_url, "/configuration", &[], api_key, cancel)
            .await
            .is_ok()
    }
}

pub(crate) async fn read_tmdb_cache(
    db: &Option<DbHandle>,
    media_type: &str,
    lookup_key: &str,
    language: &str,
) -> Result<Option<TmdbCacheEntry>, AppError> {
    let Some(db_handle) = db else { return Ok(None); };
    let (mt, lk, lang) = (media_type.to_string(), lookup_key.to_string(), language.to_string());
    db_handle.read(move |conn| get_tmdb_metadata(conn, &mt, &lk, &lang)).await
}

pub(crate) async fn write_tmdb_cache(db: &Option<DbHandle>, entry: TmdbCacheEntry) -> Result<(), AppError> {
    let Some(db_handle) = db else { return Ok(()); };
    db_handle.write("tmdb-cache-write", move |conn, _ctx| set_tmdb_metadata(conn, &entry)).await
}

pub(crate) async fn tmdb_get_json(
    http: &PortalHttpClient,
    base_url: &str,
    path: &str,
    params: &[(String, String)],
    api_key: &str,
    cancel: Option<&PortalCancelToken>,
) -> Result<Value, AppError> {
    let mut url = reqwest::Url::parse(&format!("{base_url}{path}"))
        .map_err(|_| AppError::validation("Invalid TMDB base URL"))?;

    let is_bearer = api_key.starts_with("eyJ");
    {
        let mut pairs = url.query_pairs_mut();
        for (k, v) in params {
            pairs.append_pair(k, v);
        }
        if !is_bearer {
            pairs.append_pair("api_key", api_key);
        }
    }

    let mut headers = BTreeMap::new();
    headers.insert("Accept".to_string(), "application/json".to_string());
    if is_bearer {
        headers.insert("Authorization".to_string(), format!("Bearer {api_key}"));
    }

    let resp = http.get_text(url.as_str(), PortalRequestOptions::with_headers(&headers), cancel).await?;
    if resp.status == 404 { return Err(AppError::not_found("TMDB resource not found")); }
    if resp.status == 401 || resp.status == 403 { return Err(AppError::auth("TMDB API key was rejected")); }
    if resp.status >= 400 {
        return Err(AppError::portal(format!("TMDB API returned HTTP {}", resp.status)));
    }
    serde_json::from_str(&resp.body).map_err(|e| {
        AppError::portal(format!("Invalid JSON from TMDB: {}", redact_error(&e.to_string())))
    })
}

pub(crate) fn require_tmdb_api_key(settings: &TmdbSettings) -> Result<&str, AppError> {
    if !settings.enabled {
        return Err(AppError::validation("TMDB integration is disabled"));
    }
    settings
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::validation("TMDB API key is not configured"))
}

pub(crate) fn normalize_tmdb_language(language: &str) -> String {
    let trimmed = language.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("en") {
        "en-US".to_string()
    } else if trimmed.eq_ignore_ascii_case("vi") {
        "vi-VN".to_string()
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn is_tmdb_entry_fresh(entry: &TmdbCacheEntry, ttl_secs: i64) -> bool {
    let Some(fetched_at) = entry.fetched_at.as_deref() else { return false; };
    let Ok(parsed) = DateTime::parse_from_rfc3339(fetched_at) else { return false; };
    let age = Utc::now().signed_duration_since(parsed.to_utc()).num_seconds();
    age >= 0 && age <= ttl_secs
}
