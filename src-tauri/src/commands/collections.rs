use sv_core::AppError;
use sv_db::{
    collections::{
        clear_recently_viewed as db_clear_recently_viewed,
        get_playback_position as db_get_playback_position,
        reorder_favorites as db_reorder_favorites,
    },
    ContinueWatchingItem, FavoriteReorderItem, FavoriteRow, PlaybackPositionInput,
    PlaybackPositionRow, RecentlyViewedRow,
};
use tauri::State;

use crate::state::AppState;

#[tauri::command]
pub async fn toggle_favorite(
    state: State<'_, AppState>,
    content_id: i64,
    playlist_id: String,
) -> Result<bool, AppError> {
    state.db.toggle_favorite(content_id, playlist_id).await
}

#[tauri::command]
pub async fn list_favorites(
    state: State<'_, AppState>,
    playlist_id: Option<String>,
    content_type: Option<String>,
    include_locked: Option<bool>,
    limit: Option<usize>,
) -> Result<Vec<FavoriteRow>, AppError> {
    state
        .db
        .list_favorites(
            playlist_id,
            content_type,
            include_locked.unwrap_or(false),
            limit.unwrap_or(200),
        )
        .await
}

#[tauri::command]
pub async fn reorder_favorites(
    state: State<'_, AppState>,
    updates: Vec<FavoriteReorderItem>,
) -> Result<(), AppError> {
    state
        .db
        .write("reorder-favorites", move |conn, _| {
            db_reorder_favorites(conn, &updates)
        })
        .await
}

#[tauri::command]
pub async fn record_recently_viewed(
    state: State<'_, AppState>,
    content_id: i64,
    playlist_id: String,
) -> Result<(), AppError> {
    state
        .db
        .record_recently_viewed(content_id, playlist_id)
        .await
}

#[tauri::command]
pub async fn list_recently_viewed(
    state: State<'_, AppState>,
    playlist_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<RecentlyViewedRow>, AppError> {
    state
        .db
        .list_recently_viewed(playlist_id, limit.unwrap_or(100))
        .await
}

#[tauri::command]
pub async fn clear_recently_viewed(
    state: State<'_, AppState>,
    playlist_id: Option<String>,
) -> Result<(), AppError> {
    state
        .db
        .write("clear-recently-viewed", move |conn, _| {
            db_clear_recently_viewed(conn, playlist_id.as_deref())
        })
        .await
}

#[tauri::command]
pub async fn save_playback_position(
    state: State<'_, AppState>,
    playlist_id: String,
    input: PlaybackPositionInput,
) -> Result<(), AppError> {
    state.db.save_playback_position(playlist_id, input).await
}

#[tauri::command]
pub async fn get_playback_position(
    state: State<'_, AppState>,
    playlist_id: String,
    content_xtream_id: i64,
    content_type: String,
) -> Result<Option<PlaybackPositionRow>, AppError> {
    state
        .db
        .read(move |conn| {
            db_get_playback_position(conn, &playlist_id, content_xtream_id, &content_type)
        })
        .await
}

#[tauri::command]
pub async fn list_continue_watching(
    state: State<'_, AppState>,
    playlist_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<ContinueWatchingItem>, AppError> {
    state
        .db
        .list_continue_watching(playlist_id, limit.unwrap_or(50))
        .await
}
