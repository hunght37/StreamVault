import {
    getPlaylist,
    stalkerCreateLink,
    xtreamGetVodInfo,
} from '../../ipc/tauriBridge';
import type { Channel, ChannelDrm, Playlist, StreamFormat } from '../../types';
import { buildXtreamLiveStreamUrl } from '../live/types';
import {
    buildPlaylistHeaders,
    buildXtreamEpisodeUrl,
    buildXtreamVodUrl,
} from '../vod/vodHelpers';

export interface CollectionPlaybackSource {
    playlistId: string;
    title: string;
    contentType: 'live' | 'vod' | 'episode';
    xtreamId?: number;
    contentId?: number;
    directSource?: string;
    streamUrl?: string;
    sourceType?: 'xtream' | 'm3u' | 'stalker';
    channel?: unknown;
}

export interface ResolvedCollectionPlayback {
    streamUrl: string;
    headers?: Record<string, string>;
    drm?: ChannelDrm;
}

function mergeChannelHeaders(
    baseHeaders: Record<string, string> | undefined,
    channel?: Partial<Channel>
): Record<string, string> | undefined {
    const merged: Record<string, string> = { ...(baseHeaders ?? {}) };
    if (channel?.http?.['user-agent'] && !merged['User-Agent']) {
        merged['User-Agent'] = channel.http['user-agent'];
    }
    if (channel?.http?.referrer && !merged.Referer) {
        merged.Referer = channel.http.referrer;
    }
    if (channel?.http?.origin && !merged.Origin) {
        merged.Origin = channel.http.origin;
    }
    return Object.keys(merged).length > 0 ? merged : undefined;
}

function isHttpUrl(url?: string): boolean {
    return Boolean(url && /^https?:\/\//iu.test(url.trim()));
}

function resolveFromPlaylistSync(
    source: CollectionPlaybackSource,
    playlist: Playlist | null,
    streamFormat: StreamFormat
): ResolvedCollectionPlayback | null {
    const rawChannel =
        source.channel && typeof source.channel === 'object'
            ? (source.channel as Partial<Channel>)
            : undefined;
    const headers = mergeChannelHeaders(buildPlaylistHeaders(playlist), rawChannel);
    const drm = rawChannel?.drm;

    const directCandidate =
        source.streamUrl?.trim() ||
        source.directSource?.trim() ||
        rawChannel?.url?.trim();

    const isStalker =
        playlist?.type === 'stalker' || source.sourceType === 'stalker';

    if (!isStalker && directCandidate && isHttpUrl(directCandidate)) {
        return { streamUrl: directCandidate, headers, drm };
    }

    if (isStalker) {
        const trimmedStreamUrl = source.streamUrl?.trim();
        if (trimmedStreamUrl && isHttpUrl(trimmedStreamUrl)) {
            return { streamUrl: trimmedStreamUrl, headers, drm };
        }
        return null;
    }

    if (playlist?.type === 'xtream' && source.xtreamId !== undefined) {
        const hasBase = Boolean((playlist.serverUrl ?? playlist.url ?? '').trim());
        if (hasBase) {
            if (source.contentType === 'live') {
                const liveUrl = buildXtreamLiveStreamUrl(
                    playlist,
                    source.xtreamId,
                    streamFormat === 'm3u8' ? 'm3u8' : 'ts'
                );
                if (liveUrl) {
                    return { streamUrl: liveUrl, headers, drm };
                }
            } else if (source.contentType === 'episode') {
                const epUrl = buildXtreamEpisodeUrl(
                    playlist,
                    source.xtreamId,
                    'mp4'
                );
                if (epUrl) {
                    return { streamUrl: epUrl, headers, drm };
                }
            }
        }
    }

    if (Array.isArray(playlist?.items)) {
        const channels = playlist.items as Channel[];
        const matched = channels.find(
            (ch) =>
                (source.title &&
                    (ch.name === source.title || ch.tvg?.name === source.title)) ||
                (source.contentId !== undefined &&
                    ch.id === String(source.contentId))
        );
        if (matched?.url?.trim()) {
            return {
                streamUrl: matched.url.trim(),
                headers: mergeChannelHeaders(headers, matched),
                drm: matched.drm ?? drm,
            };
        }
    }

    return null;
}

export function resolveCollectionPlaybackSync(
    source: CollectionPlaybackSource,
    playlists: Playlist[],
    streamFormat: StreamFormat = 'auto'
): ResolvedCollectionPlayback | null {
    const playlist = playlists.find((p) => p._id === source.playlistId) ?? null;
    return resolveFromPlaylistSync(source, playlist, streamFormat);
}

export async function resolveCollectionPlayback(
    source: CollectionPlaybackSource,
    playlists: Playlist[],
    streamFormat: StreamFormat = 'auto'
): Promise<ResolvedCollectionPlayback | null> {
    let playlist = playlists.find((p) => p._id === source.playlistId) ?? null;
    if (!playlist) {
        playlist = await getPlaylist(source.playlistId).catch(() => null);
    }

    const syncHit = resolveFromPlaylistSync(source, playlist, streamFormat);
    if (syncHit) {
        return syncHit;
    }

    const rawChannel =
        source.channel && typeof source.channel === 'object'
            ? (source.channel as Partial<Channel>)
            : undefined;
    const headers = mergeChannelHeaders(buildPlaylistHeaders(playlist), rawChannel);
    const drm = rawChannel?.drm;

    const isStalker =
        playlist?.type === 'stalker' || source.sourceType === 'stalker';

    if (isStalker) {
        const cmd =
            source.directSource?.trim() ||
            source.streamUrl?.trim() ||
            String(source.xtreamId ?? source.contentId ?? '');
        if (!cmd) {
            return null;
        }
        const resolved = await stalkerCreateLink({
            playlistId: source.playlistId,
            mediaType:
                source.contentType === 'live'
                    ? 'itv'
                    : source.contentType === 'episode'
                      ? 'series'
                      : 'vod',
            cmd,
        });
        if (!resolved?.streamUrl) {
            return null;
        }
        const combinedHeaders = { ...(headers ?? {}), ...resolved.headers };
        return {
            streamUrl: resolved.streamUrl,
            headers:
                Object.keys(combinedHeaders).length > 0
                    ? combinedHeaders
                    : undefined,
            drm,
        };
    }

    if (
        playlist?.type === 'xtream' &&
        source.xtreamId !== undefined &&
        source.contentType === 'vod' &&
        Boolean((playlist.serverUrl ?? playlist.url ?? '').trim())
    ) {
        let ext = 'mp4';
        try {
            const info = await xtreamGetVodInfo(playlist._id, source.xtreamId);
            const movieData = info?.movie_data as
                | Record<string, unknown>
                | undefined;
            if (
                typeof movieData?.container_extension === 'string' &&
                movieData.container_extension.trim()
            ) {
                ext = movieData.container_extension.trim();
            }
        } catch {
            // Fallback to mp4 when vod_info is unavailable
        }
        const vodUrl = buildXtreamVodUrl(playlist, source.xtreamId, ext);
        if (vodUrl) {
            return { streamUrl: vodUrl, headers, drm };
        }
    }

    const directCandidate =
        source.streamUrl?.trim() ||
        source.directSource?.trim() ||
        rawChannel?.url?.trim();
    if (directCandidate) {
        return { streamUrl: directCandidate, headers, drm };
    }
    return null;
}
