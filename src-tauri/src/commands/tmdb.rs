use serde_json::Value;
use sv_core::{AppError, TmdbSettings};
use sv_db::tmdb::clear_tmdb_metadata;
use sv_portals::{TmdbClient, TmdbMediaType};
use tauri::State;

use crate::state::AppState;

fn build_tmdb_client(state: &AppState) -> TmdbClient {
    let settings = state.current_settings();
    TmdbClient::new(
        settings.tmdb,
        state.portal_http.clone(),
        Some(state.db.clone()),
    )
}

fn default_lang(state: &AppState, language: Option<String>) -> String {
    language
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| match state.current_settings().language {
            sv_core::Language::En => "en".to_string(),
            sv_core::Language::Vi => "vi".to_string(),
        })
}

#[tauri::command]
pub async fn tmdb_search(
    state: State<'_, AppState>,
    media_type: TmdbMediaType,
    query: String,
    year: Option<i32>,
    language: Option<String>,
) -> Result<Vec<Value>, AppError> {
    let client = build_tmdb_client(&state);
    let lang = default_lang(&state, language);
    match media_type {
        TmdbMediaType::Movie => client.search_movie(&query, year, &lang, None).await,
        TmdbMediaType::Tv => client.search_tv(&query, year, &lang, None).await,
    }
}

#[tauri::command]
pub async fn tmdb_details(
    state: State<'_, AppState>,
    media_type: TmdbMediaType,
    tmdb_id: i64,
    language: Option<String>,
) -> Result<Option<Value>, AppError> {
    let client = build_tmdb_client(&state);
    let lang = default_lang(&state, language);
    client.get_details(media_type, tmdb_id, &lang, None).await
}

#[tauri::command]
pub async fn tmdb_person(
    state: State<'_, AppState>,
    person_id: i64,
    language: Option<String>,
) -> Result<Option<Value>, AppError> {
    let client = build_tmdb_client(&state);
    let lang = default_lang(&state, language);
    client.get_person(person_id, &lang, None).await
}

#[tauri::command]
pub async fn tmdb_trending(
    state: State<'_, AppState>,
    media_type: TmdbMediaType,
    language: Option<String>,
) -> Result<Vec<Value>, AppError> {
    let client = build_tmdb_client(&state);
    let lang = default_lang(&state, language);
    client.get_trending(media_type, &lang, None).await
}

#[tauri::command]
pub async fn tmdb_recommendations(
    state: State<'_, AppState>,
    media_type: TmdbMediaType,
    tmdb_id: i64,
    language: Option<String>,
) -> Result<Vec<Value>, AppError> {
    let client = build_tmdb_client(&state);
    let lang = default_lang(&state, language);
    client
        .get_recommendations(media_type, tmdb_id, &lang, None)
        .await
}

#[tauri::command]
pub async fn tmdb_validate_key(
    state: State<'_, AppState>,
    api_key: Option<String>,
) -> Result<bool, AppError> {
    let effective_key = api_key
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| state.current_settings().tmdb.api_key);
    let client = TmdbClient::new(
        TmdbSettings {
            enabled: true,
            api_key: effective_key,
        },
        state.portal_http.clone(),
        None,
    );
    Ok(client.validate_api_key(None).await)
}

#[tauri::command]
pub async fn tmdb_clear_cache(state: State<'_, AppState>) -> Result<usize, AppError> {
    state
        .db
        .write("tmdb-clear-cache", |conn, _| clear_tmdb_metadata(conn))
        .await
}
