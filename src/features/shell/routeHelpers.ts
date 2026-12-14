import {
    getContentPage,
    stalkerGetSeasons,
    stalkerResolveEpisode,
    xtreamGetSeriesInfo,
} from '../../ipc/tauriBridge';
import type {
    ContentRow,
    GlobalSearchResult,
    PlaybackTarget,
    Playlist,
    RemotePortal,
    XtreamCatalogItemType,
} from '../../types';
import type { NormalizedSeriesEpisode } from '../vod/types';
import {
    buildPlaylistHeaders,
    normalizeStalkerSeriesCatalog,
    normalizeXtreamSeriesInfo,
} from '../vod/vodHelpers';

export function toRemotePortal(playlistType?: Playlist['type']): RemotePortal {
    if (playlistType === 'xtream') return 'xtream';
    if (playlistType === 'stalker') return 'stalker';
    if (
        playlistType === 'm3u-file' ||
        playlistType === 'm3u-text' ||
        playlistType === 'm3u-url'
    ) {
        return 'm3u';
    }
    return 'unknown';
}

export function searchHitToContentRow(hit: GlobalSearchResult): ContentRow {
    return {
        id: hit.contentId ?? (Number(hit.id) || 0),
        categoryId: hit.categoryId ?? 0,
        title: hit.title,
        rating: hit.rating,
        added: hit.added,
        posterUrl: hit.posterUrl,
        epgChannelId: hit.epgChannelId,
        tvArchive: hit.tvArchive,
        tvArchiveDuration: hit.tvArchiveDuration,
        directSource: hit.directSource ?? hit.streamUrl,
        xtreamId: hit.xtreamId ?? (Number(hit.id) || 0),
        type: hit.contentType,
    };
}

export async function resolveContentRowByParam(
    playlistId: string,
    contentType: XtreamCatalogItemType,
    param: string
): Promise<ContentRow | null> {
    const targetId = Number(param);
    if (!Number.isFinite(targetId) || targetId <= 0) {
        return null;
    }
    const pageLimit = 1000;
    let offset = 0;
    let total = Number.POSITIVE_INFINITY;
    while (offset < total) {
        const page = await getContentPage({
            playlistId,
            contentType,
            offset,
            limit: pageLimit,
        });
        const match = page.items.find(
            (row) => row.xtreamId === targetId || row.id === targetId
        );
        if (match) {
            return match;
        }
        if (page.items.length === 0) {
            break;
        }
        total = page.total;
        offset += page.items.length;
    }
    return null;
}

export async function resolveNextEpisodeTarget(
    target: PlaybackTarget,
    playlist: Playlist
): Promise<PlaybackTarget | null> {
    if (target.contentType !== 'episode' || !target.seriesId) {
        return null;
    }

    const baseTitle = target.title.split(' · ')[0] || target.title;
    const seriesData =
        playlist.type === 'stalker'
            ? normalizeStalkerSeriesCatalog(
                  await stalkerGetSeasons({
                      playlistId: playlist._id,
                      itemId: String(target.seriesId),
                      title: baseTitle,
                      rawItem: { id: String(target.seriesId), name: baseTitle },
                      fallbackPoster: target.posterUrl,
                  }),
                  baseTitle,
                  target.posterUrl
              )
            : normalizeXtreamSeriesInfo(
                  await xtreamGetSeriesInfo(playlist._id, target.seriesId),
                  playlist,
                  baseTitle,
                  target.posterUrl
              );

    const orderedEpisodes: NormalizedSeriesEpisode[] = [];
    for (const season of seriesData.seasons) {
        if (season.isExtras && target.seasonNumber !== season.seasonNumber) {
            continue;
        }
        orderedEpisodes.push(...season.episodes);
    }

    const currentIdx = orderedEpisodes.findIndex(
        (ep) =>
            (typeof target.seasonNumber === 'number' &&
                typeof target.episodeNumber === 'number' &&
                ep.seasonNumber === target.seasonNumber &&
                ep.episodeNumber === target.episodeNumber) ||
            (typeof target.xtreamId === 'number' &&
                (ep.xtreamEpisodeId === target.xtreamId ||
                    Number(ep.id) === target.xtreamId))
    );
    if (currentIdx < 0 || currentIdx + 1 >= orderedEpisodes.length) {
        return null;
    }

    const nextEp = orderedEpisodes[currentIdx + 1];
    const baseHeaders = buildPlaylistHeaders(playlist);
    let streamUrl = nextEp.streamUrl;
    let headers = baseHeaders;
    if (!streamUrl && nextEp.stalkerEpisode) {
        const resolved = await stalkerResolveEpisode(
            playlist._id,
            nextEp.stalkerEpisode
        );
        streamUrl = resolved.streamUrl;
        headers = { ...baseHeaders, ...resolved.headers };
    }
    if (!streamUrl) {
        return null;
    }

    const nextXtreamId =
        nextEp.xtreamEpisodeId ??
        (Number(nextEp.id) > 0 ? Number(nextEp.id) : nextEp.episodeNumber);

    return {
        streamUrl,
        title: `${seriesData.title} · ${nextEp.title}`,
        headers,
        isLive: false,
        playlistId: playlist._id,
        contentId: target.contentId,
        xtreamId: nextXtreamId,
        contentType: 'episode',
        posterUrl: nextEp.stillUrl ?? seriesData.posterUrl ?? target.posterUrl,
        seriesId: target.seriesId,
        seasonNumber: nextEp.seasonNumber,
        episodeNumber: nextEp.episodeNumber,
    };
}
