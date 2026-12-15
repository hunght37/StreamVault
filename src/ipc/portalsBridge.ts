import type {
    EpgChannel,
    EpgNowPlayingEntry,
    EpgProgram,
    NormalizedXtreamEpgItem,
    StalkerAccountInfo,
    StalkerDiscoveryResult,
    StalkerResolvedEpisode,
    StalkerResolvedStream,
    StalkerSeriesCatalog,
    TmdbMediaType,
    XmltvImportResult,
    XtreamAccountResponse,
} from '../types';
import { tauriInvoke } from './core';

export const xtreamGetAccountInfo = (
    playlistId: string
): Promise<XtreamAccountResponse> =>
    tauriInvoke<XtreamAccountResponse>('xtream_get_account_info', { playlistId });

export const xtreamGetVodInfo = (
    playlistId: string,
    vodId: number
): Promise<Record<string, unknown>> =>
    tauriInvoke<Record<string, unknown>>('xtream_get_vod_info', { playlistId, vodId });

export const xtreamGetSeriesInfo = (
    playlistId: string,
    seriesId: number
): Promise<Record<string, unknown>> =>
    tauriInvoke<Record<string, unknown>>('xtream_get_series_info', {
        playlistId,
        seriesId,
    });

export const xtreamGetShortEpg = (
    playlistId: string,
    streamId: number,
    limit?: number
): Promise<NormalizedXtreamEpgItem[]> =>
    tauriInvoke<NormalizedXtreamEpgItem[]>('xtream_get_short_epg', {
        playlistId,
        streamId,
        limit,
    });

export const xtreamGetFullEpg = (
    playlistId: string
): Promise<XmltvImportResult> =>
    tauriInvoke<XmltvImportResult>('xtream_get_full_epg', { playlistId });

export const stalkerDiscover = (params: {
    portalUrl: string;
    macAddress: string;
    username?: string;
    password?: string;
    userAgent?: string;
}): Promise<StalkerDiscoveryResult> =>
    tauriInvoke<StalkerDiscoveryResult>('stalker_discover', params);

export const stalkerGetAccountInfo = (
    playlistId: string
): Promise<StalkerAccountInfo | null> =>
    tauriInvoke<StalkerAccountInfo | null>('stalker_get_account_info', { playlistId });

export const stalkerGetOrderedList = (params: {
    playlistId: string;
    mediaType: string;
    category: string;
    page: number;
    query?: string;
}): Promise<Record<string, unknown>> =>
    tauriInvoke<Record<string, unknown>>('stalker_get_ordered_list', params);

export const stalkerGetSeasons = (params: {
    playlistId: string;
    itemId: string;
    title: string;
    rawItem: unknown;
    fallbackPoster?: string;
}): Promise<StalkerSeriesCatalog> =>
    tauriInvoke<StalkerSeriesCatalog>('stalker_get_seasons', params);

export const stalkerResolveEpisode = (
    playlistId: string,
    episode: StalkerResolvedEpisode
): Promise<StalkerResolvedStream> =>
    tauriInvoke<StalkerResolvedStream>('stalker_resolve_episode', {
        playlistId,
        episode,
    });

export const stalkerCreateLink = (params: {
    playlistId: string;
    mediaType: string;
    cmd: string;
    seriesNum?: number;
}): Promise<StalkerResolvedStream> =>
    tauriInvoke<StalkerResolvedStream>('stalker_create_link', params);

export const stalkerGetShortEpg = (params: {
    playlistId: string;
    channelId: string;
    size?: number;
}): Promise<unknown[]> => tauriInvoke<unknown[]>('stalker_get_short_epg', params);

export const stalkerGetEpgInfo = (
    playlistId: string,
    periodHours?: number
): Promise<Record<string, unknown>> =>
    tauriInvoke<Record<string, unknown>>('stalker_get_epg_info', {
        playlistId,
        periodHours,
    });

export const resetHostConnectivityGuard = (url?: string): Promise<boolean> =>
    tauriInvoke<boolean>('reset_host_connectivity_guard', { url });

export const importXmltv = (
    url: string,
    operationId?: string
): Promise<XmltvImportResult> =>
    tauriInvoke<XmltvImportResult>('import_xmltv', { url, operationId });

export const importXmltvText = (
    text: string,
    sourceLabel?: string,
    operationId?: string
): Promise<XmltvImportResult> =>
    tauriInvoke<XmltvImportResult>('import_xmltv_text', { text, sourceLabel, operationId });

export const importXmltvFile = (
    filePath: string,
    operationId?: string
): Promise<XmltvImportResult> =>
    tauriInvoke<XmltvImportResult>('import_xmltv_file', { filePath, operationId });

export const getEpgChannels = (params?: {
    limit?: number;
    offset?: number;
    search?: string;
}): Promise<EpgChannel[]> =>
    tauriInvoke<EpgChannel[]>('get_epg_channels', params ?? {});

export const getEpgPrograms = (params: {
    channelId: string;
    fromEpochSecs?: number;
    toEpochSecs?: number;
    limit?: number;
}): Promise<EpgProgram[]> => tauriInvoke<EpgProgram[]>('get_epg_programs', params);

export const getNowPlayingBatch = (
    channelIds: string[],
    nowEpochSecs?: number
): Promise<EpgNowPlayingEntry[]> =>
    tauriInvoke<EpgNowPlayingEntry[]>('get_now_playing_batch', {
        channelIds,
        nowEpochSecs,
    });

export const saveEpgMapping = (params: {
    channelKey: string;
    epgChannelId: string;
    playlistId?: string;
}): Promise<void> => tauriInvoke<void>('save_epg_mapping', params);

export const deleteEpgMapping = (channelKey: string): Promise<void> =>
    tauriInvoke<void>('delete_epg_mapping', { channelKey });

export const tmdbSearch = (params: {
    mediaType: TmdbMediaType;
    query: string;
    year?: number;
    language?: string;
}): Promise<Record<string, unknown>[]> =>
    tauriInvoke<Record<string, unknown>[]>('tmdb_search', params);

export const tmdbDetails = (params: {
    mediaType: TmdbMediaType;
    tmdbId: number;
    language?: string;
}): Promise<Record<string, unknown> | null> =>
    tauriInvoke<Record<string, unknown> | null>('tmdb_details', params);

export const tmdbPerson = (params: {
    personId: number;
    language?: string;
}): Promise<Record<string, unknown> | null> =>
    tauriInvoke<Record<string, unknown> | null>('tmdb_person', params);

export const tmdbTrending = (params: {
    mediaType: TmdbMediaType;
    language?: string;
}): Promise<Record<string, unknown>[]> =>
    tauriInvoke<Record<string, unknown>[]>('tmdb_trending', params);

export const tmdbRecommendations = (params: {
    mediaType: TmdbMediaType;
    tmdbId: number;
    language?: string;
}): Promise<Record<string, unknown>[]> =>
    tauriInvoke<Record<string, unknown>[]>('tmdb_recommendations', params);

export const tmdbValidateKey = (apiKey?: string): Promise<boolean> =>
    tauriInvoke<boolean>('tmdb_validate_key', { apiKey });

export const tmdbClearCache = (): Promise<number> =>
    tauriInvoke<number>('tmdb_clear_cache');
