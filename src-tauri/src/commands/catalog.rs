use std::collections::HashSet;

use sv_core::{AppError, StorageUsage, VodAlternativeSource, XtreamCatalogItemType, XtreamContentType};
use sv_db::{
    categories::{
        set_category_locks as db_set_category_locks,
        set_category_visibility as db_set_category_visibility,
    },
    CategoryRow, ContentPage, ContentPageQuery, GlobalSearchOptions, GlobalSearchResult,
    RecentlyAddedItem,
};
use sv_portals::VodMultisourceService;
use tauri::State;

use crate::state::AppState;

#[tauri::command]
pub async fn get_categories(
    state: State<'_, AppState>,
    playlist_id: String,
    content_type: XtreamContentType,
    include_hidden: Option<bool>,
) -> Result<Vec<CategoryRow>, AppError> {
    if include_hidden.unwrap_or(false) {
        return state
            .db
            .get_all_categories(playlist_id, content_type)
            .await;
    }
    state.db.get_categories(playlist_id, content_type).await
}

#[tauri::command]
pub async fn set_category_visibility(
    state: State<'_, AppState>,
    category_ids: Vec<i64>,
    hidden: bool,
) -> Result<(), AppError> {
    state
        .db
        .write("set-category-visibility", move |conn, _| {
            db_set_category_visibility(conn, &category_ids, hidden)
        })
        .await
}

#[tauri::command]
pub async fn set_category_locks(
    state: State<'_, AppState>,
    playlist_id: String,
    content_type: XtreamContentType,
    locked_xtream_ids: Vec<i64>,
) -> Result<(), AppError> {
    if state.db.is_parental_lock_active() {
        return state
            .db
            .write(format!("set-locks:{playlist_id}"), move |conn, _| {
                let requested: HashSet<i64> = locked_xtream_ids.iter().copied().collect();
                let mut stmt = conn
                    .prepare(
                        "SELECT xtream_id FROM categories
                         WHERE playlist_id = ?1 AND type = ?2 AND COALESCE(locked, 0) = 1",
                    )
                    .map_err(|e| AppError::database(e.to_string()))?;
                let currently_locked = stmt
                    .query_map(
                        [playlist_id.as_str(), content_type.as_category_type()],
                        |r| r.get::<_, i64>(0),
                    )
                    .map_err(|e| AppError::database(e.to_string()))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| AppError::database(e.to_string()))?;
                drop(stmt);

                if currently_locked.iter().any(|id| !requested.contains(id)) {
                    return Err(AppError::auth(
                        "Parental lock must be unlocked before unlocking categories",
                    ));
                }

                db_set_category_locks(conn, &playlist_id, content_type, &locked_xtream_ids)
            })
            .await;
    }

    state
        .db
        .set_category_locks(playlist_id, content_type, locked_xtream_ids)
        .await
}

#[tauri::command]
pub async fn get_content_page(
    state: State<'_, AppState>,
    query: ContentPageQuery,
) -> Result<ContentPage, AppError> {
    state.db.get_content_page(query).await
}

#[tauri::command]
pub async fn get_xtream_recently_added(
    state: State<'_, AppState>,
    kind: Option<XtreamCatalogItemType>,
    limit: Option<usize>,
    playlist_type: Option<String>,
) -> Result<Vec<RecentlyAddedItem>, AppError> {
    state
        .db
        .get_xtream_recently_added(kind, limit.unwrap_or(40), playlist_type)
        .await
}

#[tauri::command]
pub async fn global_search(
    state: State<'_, AppState>,
    options: GlobalSearchOptions,
) -> Result<Vec<GlobalSearchResult>, AppError> {
    state.db.global_search(options).await
}

#[tauri::command]
pub async fn get_vod_alternatives(
    state: State<'_, AppState>,
    title: String,
    tmdb_id: Option<i64>,
    exclude_playlist_id: Option<String>,
) -> Result<Vec<VodAlternativeSource>, AppError> {
    state
        .db
        .get_vod_alternatives(title, tmdb_id, exclude_playlist_id)
        .await
}

#[tauri::command]
pub async fn pin_vod_source(
    state: State<'_, AppState>,
    tmdb_id: Option<i64>,
    title: Option<String>,
    year: Option<i32>,
    playlist_id: String,
    content_id: i64,
    portal_type: String,
) -> Result<Vec<String>, AppError> {
    let svc = VodMultisourceService::new(state.db.clone());
    svc.pin_source(
        tmdb_id,
        title.as_deref(),
        year,
        playlist_id,
        content_id,
        portal_type,
    )
    .await
}

#[tauri::command]
pub async fn clear_vod_source_pin(
    state: State<'_, AppState>,
    tmdb_id: Option<i64>,
    title: Option<String>,
    year: Option<i32>,
) -> Result<(), AppError> {
    let svc = VodMultisourceService::new(state.db.clone());
    svc.clear_pin(tmdb_id, title.as_deref(), year).await
}

#[tauri::command]
pub async fn get_storage_usage(state: State<'_, AppState>) -> Result<StorageUsage, AppError> {
    let mut usage = state.db.get_storage_usage().await?;
    usage.free_disk_bytes = sv_media::available_disk_bytes(&state.app_data_dir).ok();
    Ok(usage)
}
