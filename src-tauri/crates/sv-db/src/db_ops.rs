use sv_core::{
    DownloadItem, DownloadStatus, EpgChannel, EpgChannelMapping, EpgNowPlayingEntry, EpgProgram,
    Playlist, RecordingItem, RecordingStatus, StorageUsage, VodAlternativeSource,
    XtreamCatalogItemType, XtreamContentType,
};

use crate::error::DbResult;
use crate::repos;
use crate::repos::{
    CategoryRow, ContentPage, ContentPageQuery, ContinueWatchingItem, FavoriteRow,
    GlobalSearchOptions, GlobalSearchResult, PlaybackPositionInput, RecentlyAddedItem,
    RecentlyViewedRow, XtreamCategoryInput, XtreamContentInput,
};
use crate::DbHandle;

impl DbHandle {
    pub async fn upsert_playlist(&self, playlist: Playlist) -> DbResult<()> {
        self.write(format!("upsert-playlist:{}", playlist.id), move |conn, _| {
            repos::playlists::upsert_playlist(conn, &playlist)
        })
        .await
    }

    pub async fn get_playlist(&self, playlist_id: String) -> DbResult<Option<Playlist>> {
        self.read(move |conn| repos::playlists::get_playlist(conn, &playlist_id))
            .await
    }

    pub async fn list_playlists(&self) -> DbResult<Vec<Playlist>> {
        self.read(repos::playlists::list_playlists).await
    }

    pub async fn delete_playlist(
        &self,
        op_id: impl Into<String>,
        playlist_id: String,
    ) -> DbResult<()> {
        self.write(op_id, move |conn, ctx| {
            repos::playlists::delete_playlist(conn, ctx, &playlist_id)
        })
        .await
    }

    pub async fn save_xtream_categories(
        &self,
        playlist_id: String,
        cat_type: XtreamContentType,
        categories: Vec<XtreamCategoryInput>,
        hidden_xtream_ids: Vec<i64>,
        locked_xtream_ids: Vec<i64>,
    ) -> DbResult<usize> {
        self.write(format!("save-categories:{playlist_id}"), move |conn, _| {
            repos::categories::save_xtream_categories(
                conn,
                &playlist_id,
                cat_type,
                &categories,
                &hidden_xtream_ids,
                &locked_xtream_ids,
            )
        })
        .await
    }

    pub async fn get_categories(
        &self,
        playlist_id: String,
        cat_type: XtreamContentType,
    ) -> DbResult<Vec<CategoryRow>> {
        let locked = self.is_parental_lock_active();
        self.read(move |conn| {
            repos::categories::get_categories(conn, &playlist_id, cat_type, locked)
        })
        .await
    }

    pub async fn get_all_categories(
        &self,
        playlist_id: String,
        cat_type: XtreamContentType,
    ) -> DbResult<Vec<CategoryRow>> {
        let locked = self.is_parental_lock_active();
        self.read(move |conn| {
            repos::categories::get_all_categories_filtered(conn, &playlist_id, cat_type, locked)
        })
        .await
    }

    pub async fn set_category_locks(
        &self,
        playlist_id: String,
        cat_type: XtreamContentType,
        locked_xtream_ids: Vec<i64>,
    ) -> DbResult<()> {
        self.write(format!("set-locks:{playlist_id}"), move |conn, _| {
            repos::categories::set_category_locks(conn, &playlist_id, cat_type, &locked_xtream_ids)
        })
        .await
    }

    pub async fn save_xtream_content(
        &self,
        op_id: impl Into<String>,
        playlist_id: String,
        content_type: XtreamCatalogItemType,
        items: Vec<XtreamContentInput>,
    ) -> DbResult<usize> {
        self.write(op_id, move |conn, ctx| {
            repos::content::save_xtream_content(conn, ctx, &playlist_id, content_type, &items)
        })
        .await
    }

    pub async fn get_content_page(&self, query: ContentPageQuery) -> DbResult<ContentPage> {
        let locked = self.is_parental_lock_active();
        self.read(move |conn| repos::content::get_content_page(conn, &query, locked))
            .await
    }

    pub async fn get_xtream_recently_added(
        &self,
        kind: Option<XtreamCatalogItemType>,
        limit: usize,
        playlist_type: Option<String>,
    ) -> DbResult<Vec<RecentlyAddedItem>> {
        let locked = self.is_parental_lock_active();
        self.read(move |conn| {
            repos::content::get_xtream_recently_added(
                conn,
                kind,
                limit,
                playlist_type.as_deref(),
                locked,
            )
        })
        .await
    }

    pub async fn global_search(
        &self,
        opts: GlobalSearchOptions,
    ) -> DbResult<Vec<GlobalSearchResult>> {
        let locked = self.is_parental_lock_active();
        self.read(move |conn| repos::search::global_search(conn, &opts, locked))
            .await
    }

    pub async fn rebuild_m3u_search_indexes(&self) -> DbResult<usize> {
        self.write("rebuild-m3u-search-index", |conn, _| {
            repos::m3u_search::rebuild_stale_m3u_search_indexes(conn)
        })
        .await
    }

    pub async fn toggle_favorite(&self, content_id: i64, playlist_id: String) -> DbResult<bool> {
        self.write(
            format!("toggle-fav:{playlist_id}:{content_id}"),
            move |conn, _| repos::collections::toggle_favorite(conn, content_id, &playlist_id),
        )
        .await
    }

    pub async fn list_favorites(
        &self,
        playlist_id: Option<String>,
        content_type: Option<String>,
        limit: usize,
    ) -> DbResult<Vec<FavoriteRow>> {
        let locked = self.is_parental_lock_active();
        self.read(move |conn| {
            repos::collections::list_favorites(
                conn,
                playlist_id.as_deref(),
                content_type.as_deref(),
                false,
                locked,
                limit,
            )
        })
        .await
    }

    pub async fn record_recently_viewed(
        &self,
        content_id: i64,
        playlist_id: String,
    ) -> DbResult<()> {
        self.write(format!("recent:{playlist_id}:{content_id}"), move |conn, _| {
            repos::collections::record_recently_viewed(conn, content_id, &playlist_id)
        })
        .await
    }

    pub async fn list_recently_viewed(
        &self,
        playlist_id: Option<String>,
        limit: usize,
    ) -> DbResult<Vec<RecentlyViewedRow>> {
        let locked = self.is_parental_lock_active();
        self.read(move |conn| {
            repos::collections::list_recently_viewed(conn, playlist_id.as_deref(), locked, limit)
        })
        .await
    }

    pub async fn save_playback_position(
        &self,
        playlist_id: String,
        input: PlaybackPositionInput,
    ) -> DbResult<()> {
        self.write(
            format!("pos:{playlist_id}:{}", input.content_xtream_id),
            move |conn, _| repos::collections::save_playback_position(conn, &playlist_id, &input),
        )
        .await
    }

    pub async fn list_continue_watching(
        &self,
        playlist_id: Option<String>,
        limit: usize,
    ) -> DbResult<Vec<ContinueWatchingItem>> {
        let locked = self.is_parental_lock_active();
        self.read(move |conn| {
            repos::collections::list_continue_watching(conn, playlist_id.as_deref(), locked, limit)
        })
        .await
    }

    pub async fn upsert_epg_batch(
        &self,
        op_id: impl Into<String>,
        source_url: String,
        channels: Vec<EpgChannel>,
        programs: Vec<EpgProgram>,
        refresh_source: bool,
    ) -> DbResult<(usize, usize)> {
        self.write(op_id, move |conn, ctx| {
            repos::epg::upsert_epg_batch(
                conn,
                ctx,
                &source_url,
                &channels,
                &programs,
                refresh_source,
            )
        })
        .await
    }

    pub async fn get_epg_programs(
        &self,
        channel_id: String,
        from_epoch_secs: Option<f64>,
        to_epoch_secs: Option<f64>,
        limit: usize,
    ) -> DbResult<Vec<EpgProgram>> {
        self.read_epg(move |conn| {
            repos::epg::get_epg_programs(conn, &channel_id, from_epoch_secs, to_epoch_secs, limit)
        })
        .await
    }

    pub async fn get_now_playing_batch(
        &self,
        channel_ids: Vec<String>,
        now_epoch_secs: f64,
    ) -> DbResult<Vec<EpgNowPlayingEntry>> {
        self.read_epg(move |conn| {
            repos::epg::get_now_playing_batch(conn, &channel_ids, now_epoch_secs)
        })
        .await
    }

    pub async fn save_epg_mapping(
        &self,
        channel_key: String,
        epg_channel_id: String,
        playlist_id: Option<String>,
    ) -> DbResult<()> {
        self.write(format!("epg-map:{channel_key}"), move |conn, _| {
            repos::epg::save_epg_mapping(
                conn,
                &channel_key,
                &epg_channel_id,
                playlist_id.as_deref(),
            )
        })
        .await
    }

    pub async fn get_epg_mapping(
        &self,
        channel_key: String,
    ) -> DbResult<Option<EpgChannelMapping>> {
        self.read_epg(move |conn| repos::epg::get_epg_mapping(conn, &channel_key))
            .await
    }

    pub async fn enqueue_download(&self, item: DownloadItem) -> DbResult<i64> {
        self.write(format!("dl-enqueue:{}", item.xtream_id), move |conn, _| {
            repos::downloads::enqueue_download(conn, &item)
        })
        .await
    }

    pub async fn list_downloads(&self) -> DbResult<Vec<DownloadItem>> {
        self.read(repos::downloads::list_downloads).await
    }

    pub async fn update_download_status(
        &self,
        id: i64,
        status: DownloadStatus,
        file_path: Option<String>,
        error_message: Option<String>,
    ) -> DbResult<()> {
        self.write(format!("dl-status:{id}"), move |conn, _| {
            repos::downloads::update_download_status(
                conn,
                id,
                status,
                file_path.as_deref(),
                error_message.as_deref(),
            )
        })
        .await
    }

    pub async fn create_recording(&self, item: RecordingItem) -> DbResult<i64> {
        self.write("dvr-create", move |conn, _| {
            repos::recordings::create_recording(conn, &item)
        })
        .await
    }

    pub async fn list_recordings(&self) -> DbResult<Vec<RecordingItem>> {
        self.read(repos::recordings::list_recordings).await
    }

    pub async fn update_recording_status(
        &self,
        id: i64,
        status: RecordingStatus,
        file_size_bytes: Option<u64>,
        ended_at: Option<String>,
        programs_json: Option<String>,
        error_message: Option<String>,
    ) -> DbResult<()> {
        self.write(format!("dvr-status:{id}"), move |conn, _| {
            repos::recordings::update_recording_status(
                conn,
                id,
                status,
                file_size_bytes,
                ended_at.as_deref(),
                programs_json.as_deref(),
                error_message.as_deref(),
            )
        })
        .await
    }

    pub async fn get_vod_alternatives(
        &self,
        title: String,
        tmdb_id: Option<i64>,
        exclude_playlist_id: Option<String>,
    ) -> DbResult<Vec<VodAlternativeSource>> {
        let locked = self.is_parental_lock_active();
        self.read(move |conn| {
            repos::vod_pins::get_vod_alternatives(
                conn,
                &title,
                tmdb_id,
                exclude_playlist_id.as_deref(),
                locked,
            )
        })
        .await
    }

    pub async fn get_storage_usage(&self) -> DbResult<StorageUsage> {
        let db_path = (*self.path).clone();
        self.read(move |conn| repos::storage::get_storage_usage(conn, &db_path))
            .await
    }
}
