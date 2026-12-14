import type { ChannelDrm, PlaybackStreamSourceKind } from './channel';
import type { StalkerAccountInfo, XtreamCatalogItemType } from './playlist';

export interface DbOperationEvent {
    operationId: string;
    phase: string;
    processed: number;
    total?: number;
}

export interface ResolvedStreamInfo {
    streamUrl: string;
    headers: Record<string, string>;
    drm?: ChannelDrm;
    sourceKind?: PlaybackStreamSourceKind;
}

export interface ResolvedPortalPlayback {
    streamUrl: string;
    requiresFreshStreamUrl?: boolean;
    liveAutoTsUrl?: string;
    title: string;
    thumbnail?: string;
    isLive?: boolean;
    startTime?: number;
    headers?: Record<string, string>;
    userAgent?: string;
    referer?: string;
    origin?: string;
    drm?: ChannelDrm;
    sourceKind?: PlaybackStreamSourceKind;
}

export interface VodAlternativeSource {
    playlistId: string;
    playlistTitle: string;
    contentId: number;
    xtreamId: number;
    title: string;
    streamUrl?: string;
}

export type StoragePartKind =
    | 'xtream'
    | 'm3u'
    | 'stalker'
    | 'epg'
    | 'tmdb'
    | 'personal'
    | 'downloads'
    | 'image-cache'
    | 'db-free';

export interface StoragePartItem {
    id: string;
    label: string;
    bytes: number;
    count?: number;
}

export interface StoragePart {
    kind: StoragePartKind;
    bytes: number;
    estimated: boolean;
    items: StoragePartItem[];
}

export interface StorageUsage {
    measuredAt: number;
    databaseBytes: number;
    dataDirectory: string;
    freeDiskBytes?: number;
    parts: StoragePart[];
}

export interface CategoryRow {
    id: number;
    playlistId: string;
    name: string;
    type: string;
    xtreamId: number;
    hidden: boolean;
    locked: boolean;
    providerOrder?: number;
}

export interface ContentRow {
    id: number;
    categoryId: number;
    title: string;
    rating?: string;
    added?: string;
    catalogAdded?: number;
    posterUrl?: string;
    backdropUrl?: string;
    tmdbId?: number;
    releaseYear?: number;
    originalTitle?: string;
    epgChannelId?: string;
    tvArchive?: number;
    tvArchiveDuration?: number;
    directSource?: string;
    xtreamId: number;
    type: string;
}

export type ContentSort =
    | 'default'
    | 'title-asc'
    | 'title-desc'
    | 'added-desc'
    | 'rating-desc';

export interface ContentPageQuery {
    playlistId: string;
    contentType: XtreamCatalogItemType;
    categoryId?: number;
    offset?: number;
    limit?: number;
    sortBy?: ContentSort;
}

export interface ContentPage {
    items: ContentRow[];
    total: number;
    offset: number;
    limit: number;
}

export interface RecentlyAddedItem extends ContentRow {
    playlistId: string;
    playlistName: string;
}

export interface FavoriteRow {
    favoriteId: number;
    id?: number;
    categoryId?: number;
    playlistId: string;
    playlistName: string;
    xtreamId: number;
    type: string;
    title: string;
    posterUrl?: string;
    backdropUrl?: string;
    tmdbId?: number;
    releaseYear?: number;
    originalTitle?: string;
    identityConflict: boolean;
    addedAt?: string;
    position: number;
    tvArchive?: number;
    tvArchiveDuration?: number;
}

export interface FavoriteReorderItem {
    favoriteId?: number;
    contentId?: number;
    playlistId: string;
    position: number;
}

export interface RecentlyViewedRow {
    id: number;
    categoryId: number;
    playlistId: string;
    playlistName: string;
    xtreamId: number;
    type: string;
    title: string;
    rating?: string;
    added?: string;
    posterUrl?: string;
    backdropUrl?: string;
    tmdbId?: number;
    releaseYear?: number;
    originalTitle?: string;
    tvArchive?: number;
    tvArchiveDuration?: number;
    viewedAt?: string;
}

export interface PlaybackPositionInput {
    contentXtreamId: number;
    contentType: 'vod' | 'episode';
    seriesXtreamId?: number;
    seasonNumber?: number;
    episodeNumber?: number;
    positionSeconds: number;
    durationSeconds?: number;
}

export interface PlaybackPositionRow {
    id: number;
    playlistId: string;
    contentXtreamId: number;
    contentType: string;
    seriesXtreamId?: number;
    seasonNumber?: number;
    episodeNumber?: number;
    positionSeconds: number;
    durationSeconds?: number;
    updatedAt?: string;
}

export interface ContinueWatchingItem extends PlaybackPositionRow {
    playlistName: string;
    contentId?: number;
    title?: string;
    posterUrl?: string;
    backdropUrl?: string;
    categoryId?: number;
}

export interface XtreamConnection {
    serverUrl: string;
    username: string;
    password: string;
    userAgent?: string;
    origin?: string;
    referrer?: string;
}

export type XtreamPortalStatus = 'active' | 'inactive' | 'expired' | 'unavailable';

export interface XtreamAccountResponse {
    user_info?: {
        username?: string;
        status?: string;
        auth?: unknown;
        exp_date?: unknown;
        is_trial?: unknown;
        active_cons?: unknown;
        max_connections?: unknown;
        created_at?: unknown;
        allowed_output_formats?: string[];
    };
    server_info?: {
        url?: string;
        port?: unknown;
        https_port?: unknown;
        server_protocol?: string;
        rtmp_port?: unknown;
        timezone?: string;
        timestamp_now?: unknown;
        time_now?: string;
    };
}

export interface NormalizedXtreamEpgItem {
    id: string;
    epgId: string;
    title: string;
    description: string;
    lang: string;
    start: string;
    stop: string;
    channelId: string;
    startTimestamp?: number;
    stopTimestamp?: number;
    hasArchive: boolean;
}

export interface StalkerIdentity {
    serialNumber?: string;
    deviceId1?: string;
    deviceId2?: string;
    signature1?: string;
    signature2?: string;
}

export interface StalkerConfig {
    portalUrl: string;
    macAddress: string;
    username?: string;
    password?: string;
    identity: StalkerIdentity;
    isFullPortal?: boolean;
    token?: string;
    sessionIdentity?: string;
    watchdogTimeout?: number;
    timeslot?: number;
    userAgent?: string;
    origin?: string;
    referrer?: string;
}

export interface StalkerDiscoveryResult {
    portalUrl: string;
    isFullPortal: boolean;
}

export interface StalkerAuthResult {
    token: string;
    sessionIdentity: string;
    reusedStoredToken: boolean;
    watchdogTimeoutSeconds: number;
    timeslotSeconds: number;
    accountInfo?: StalkerAccountInfo;
}

export interface StalkerResolvedStream {
    streamUrl: string;
    headers: Record<string, string>;
}

export type StalkerSeriesMode =
    | 'regular-series'
    | 'vod-embedded-series'
    | 'vod-lazy-series';

export interface StalkerVodEpisodeCoords {
    movieId: string;
    seasonId: string;
    episodeId: string;
}

export interface StalkerResolvedEpisode {
    id: string;
    episodeNum: number;
    seasonNumber: number;
    seasonKey: string;
    title: string;
    customSid: string;
    seasonUnknown: boolean;
    originalCmd?: string;
    vodEpisode?: StalkerVodEpisodeCoords;
    posterUrl?: string;
    description?: string;
    duration?: string;
}

export interface StalkerSeasonGroup {
    id: string;
    videoId: string;
    name: string;
    seasonNumber: number;
    seasonKey: string;
    episodes: StalkerResolvedEpisode[];
}

export type TmdbMediaType = 'movie' | 'tv';

export interface StalkerSeriesCatalog {
    mode: StalkerSeriesMode;
    seasons: StalkerSeasonGroup[];
}
