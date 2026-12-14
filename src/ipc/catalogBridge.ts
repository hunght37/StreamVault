import type {
    BackupImportSummary,
    BackupManifest,
    CategoryRow,
    ContentPage,
    ContentPageQuery,
    ContinueWatchingItem,
    FavoriteReorderItem,
    FavoriteRow,
    GlobalSearchOptions,
    GlobalSearchResult,
    PlaybackPositionInput,
    PlaybackPositionRow,
    Playlist,
    RecentlyAddedItem,
    RecentlyViewedRow,
    StorageUsage,
    VodAlternativeSource,
    XtreamCatalogItemType,
    XtreamContentType,
} from '../types';
import { tauriInvoke } from './core';

export const importM3uUrl = (params: {
    url: string;
    title?: string;
    userAgent?: string;
    referrer?: string;
    origin?: string;
    operationId?: string;
}): Promise<Playlist> => tauriInvoke<Playlist>('import_m3u_url', params);

export const importM3uFile = (params: {
    filePath: string;
    title?: string;
    operationId?: string;
}): Promise<Playlist> => tauriInvoke<Playlist>('import_m3u_file', params);

export const importM3uText = (params: {
    text: string;
    title?: string;
    operationId?: string;
}): Promise<Playlist> => tauriInvoke<Playlist>('import_m3u_text', params);

export const addXtreamSource = (params: {
    title: string;
    serverUrl: string;
    username: string;
    password: string;
    userAgent?: string;
    referrer?: string;
    origin?: string;
    operationId?: string;
}): Promise<Playlist> => tauriInvoke<Playlist>('add_xtream_source', params);

export const addStalkerSource = (params: {
    title: string;
    portalUrl: string;
    macAddress: string;
    username?: string;
    password?: string;
    userAgent?: string;
    referrer?: string;
    origin?: string;
    serialNumber?: string;
    deviceId1?: string;
    deviceId2?: string;
    signature1?: string;
    signature2?: string;
    operationId?: string;
}): Promise<Playlist> => tauriInvoke<Playlist>('add_stalker_source', params);

export const listPlaylists = (): Promise<Playlist[]> =>
    tauriInvoke<Playlist[]>('list_playlists');

export const getPlaylist = (playlistId: string): Promise<Playlist | null> =>
    tauriInvoke<Playlist | null>('get_playlist', { playlistId });

export const updatePlaylist = (playlist: Playlist): Promise<Playlist> =>
    tauriInvoke<Playlist>('update_playlist', { playlist });

export const refreshPlaylist = (
    playlistId: string,
    operationId?: string
): Promise<Playlist> =>
    tauriInvoke<Playlist>('refresh_playlist', { playlistId, operationId });

export const deletePlaylist = (
    playlistId: string,
    operationId?: string
): Promise<void> =>
    tauriInvoke<void>('delete_playlist', { playlistId, operationId });

export const exportM3u = (playlistId: string): Promise<string> =>
    tauriInvoke<string>('export_m3u', { playlistId });

export const cancelDbOperation = (operationId: string): Promise<boolean> =>
    tauriInvoke<boolean>('cancel_db_operation', { operationId });

export const exportBackupJson = (
    includeSecrets: boolean
): Promise<BackupManifest> =>
    tauriInvoke<BackupManifest>('export_backup_json', { includeSecrets });

export const importBackupJson = (
    manifest: BackupManifest
): Promise<BackupImportSummary> =>
    tauriInvoke<BackupImportSummary>('import_backup_json', { manifest });

export const consumePendingOpenFile = (): Promise<string | null> =>
    tauriInvoke<string | null>('consume_pending_open_file');

export const getCategories = (params: {
    playlistId: string;
    contentType: XtreamContentType;
    includeHidden?: boolean;
}): Promise<CategoryRow[]> => tauriInvoke<CategoryRow[]>('get_categories', params);

export const setCategoryVisibility = (
    categoryIds: number[],
    hidden: boolean
): Promise<void> =>
    tauriInvoke<void>('set_category_visibility', { categoryIds, hidden });

export const setCategoryLocks = (params: {
    playlistId: string;
    contentType: XtreamContentType;
    lockedXtreamIds: number[];
}): Promise<void> => tauriInvoke<void>('set_category_locks', params);

export const getContentPage = (query: ContentPageQuery): Promise<ContentPage> =>
    tauriInvoke<ContentPage>('get_content_page', { query });

export const getXtreamRecentlyAdded = (params?: {
    kind?: XtreamCatalogItemType;
    limit?: number;
    playlistType?: string;
}): Promise<RecentlyAddedItem[]> =>
    tauriInvoke<RecentlyAddedItem[]>('get_xtream_recently_added', params ?? {});

export const globalSearch = (
    options: GlobalSearchOptions
): Promise<GlobalSearchResult[]> =>
    tauriInvoke<GlobalSearchResult[]>('global_search', { options });

export const getVodAlternatives = (params: {
    title: string;
    tmdbId?: number;
    excludePlaylistId?: string;
}): Promise<VodAlternativeSource[]> =>
    tauriInvoke<VodAlternativeSource[]>('get_vod_alternatives', params);

export const pinVodSource = (params: {
    tmdbId?: number;
    title?: string;
    year?: number;
    playlistId: string;
    contentId: number;
    portalType: string;
}): Promise<string[]> => tauriInvoke<string[]>('pin_vod_source', params);

export const clearVodSourcePin = (params: {
    tmdbId?: number;
    title?: string;
    year?: number;
}): Promise<void> => tauriInvoke<void>('clear_vod_source_pin', params);

export const getStorageUsage = (): Promise<StorageUsage> =>
    tauriInvoke<StorageUsage>('get_storage_usage');

export const toggleFavorite = (
    contentId: number,
    playlistId: string
): Promise<boolean> =>
    tauriInvoke<boolean>('toggle_favorite', { contentId, playlistId });

export const listFavorites = (params?: {
    playlistId?: string;
    contentType?: string;
    includeLocked?: boolean;
    limit?: number;
}): Promise<FavoriteRow[]> =>
    tauriInvoke<FavoriteRow[]>('list_favorites', params ?? {});

export const reorderFavorites = (
    updates: FavoriteReorderItem[]
): Promise<void> => tauriInvoke<void>('reorder_favorites', { updates });

export const recordRecentlyViewed = (
    contentId: number,
    playlistId: string
): Promise<void> =>
    tauriInvoke<void>('record_recently_viewed', { contentId, playlistId });

export const listRecentlyViewed = (params?: {
    playlistId?: string;
    limit?: number;
}): Promise<RecentlyViewedRow[]> =>
    tauriInvoke<RecentlyViewedRow[]>('list_recently_viewed', params ?? {});

export const clearRecentlyViewed = (playlistId?: string): Promise<void> =>
    tauriInvoke<void>('clear_recently_viewed', { playlistId });

export const savePlaybackPosition = (
    playlistId: string,
    input: PlaybackPositionInput
): Promise<void> =>
    tauriInvoke<void>('save_playback_position', { playlistId, input });

export const getPlaybackPosition = (params: {
    playlistId: string;
    contentXtreamId: number;
    contentType: string;
}): Promise<PlaybackPositionRow | null> =>
    tauriInvoke<PlaybackPositionRow | null>('get_playback_position', params);

export const listContinueWatching = (params?: {
    playlistId?: string;
    limit?: number;
}): Promise<ContinueWatchingItem[]> =>
    tauriInvoke<ContinueWatchingItem[]>('list_continue_watching', params ?? {});
