import { useCallback, useEffect, useMemo, useState } from 'react';
import {
    artworkCacheUrl,
    getPlaybackPosition,
    listFavorites,
    stalkerGetSeasons,
    stalkerResolveEpisode,
    tmdbDetails,
    xtreamGetSeriesInfo,
} from '../../ipc/tauriBridge';
import { useSettingsStore } from '../../state';
import type { ContentRow, PlaybackPositionRow, Playlist } from '../../types';
import type { NormalizedSeriesData, NormalizedSeriesEpisode } from './types';
import {
    buildPlaylistHeaders,
    normalizeStalkerSeriesCatalog,
    normalizeXtreamSeriesInfo,
    tmdbImageUrl,
} from './vodHelpers';

export function useSeriesLoader(
    item: ContentRow,
    playlist: Playlist,
    rawStalkerItem?: Record<string, unknown>
) {
    const settings = useSettingsStore((s) => s.settings);
    const [seriesData, setSeriesData] = useState<NormalizedSeriesData | null>(null);
    const [selectedSeasonKey, setSelectedSeasonKey] = useState('');
    const [positions, setPositions] = useState<
        Record<string, PlaybackPositionRow | null>
    >({});
    const [tmdbData, setTmdbData] = useState<Record<string, unknown> | null>(null);
    const [cachedPoster, setCachedPoster] = useState<string | undefined>(
        item.posterUrl
    );
    const [isFavorite, setIsFavorite] = useState(false);
    const [loading, setLoading] = useState(true);
    const [error, setError] = useState<string | null>(null);

    const loadSeries = useCallback(async () => {
        setLoading(true);
        setError(null);
        try {
            if (item.posterUrl) {
                void artworkCacheUrl(item.posterUrl)
                    .then((u) => u && setCachedPoster(u))
                    .catch(() => {});
            }

            void listFavorites({ playlistId: playlist._id, contentType: 'series' })
                .then((favs) => {
                    setIsFavorite(
                        favs.some(
                            (f) => f.id === item.id || f.xtreamId === item.xtreamId
                        )
                    );
                })
                .catch(() => {});

            let normalized: NormalizedSeriesData;
            if (playlist.type === 'stalker') {
                const catalog = await stalkerGetSeasons({
                    playlistId: playlist._id,
                    itemId: item.directSource ?? String(item.xtreamId),
                    title: item.title,
                    rawItem: rawStalkerItem ?? {
                        id: item.directSource ?? String(item.xtreamId),
                        name: item.title,
                    },
                    fallbackPoster: item.posterUrl,
                });
                normalized = normalizeStalkerSeriesCatalog(
                    catalog,
                    item.title,
                    item.posterUrl
                );
            } else {
                const raw = await xtreamGetSeriesInfo(playlist._id, item.xtreamId);
                normalized = normalizeXtreamSeriesInfo(
                    raw,
                    playlist,
                    item.title,
                    item.posterUrl
                );
            }

            setSeriesData(normalized);
            if (normalized.seasons.length > 0) {
                setSelectedSeasonKey((prev) =>
                    normalized.seasons.some((s) => s.seasonKey === prev)
                        ? prev
                        : normalized.seasons[0].seasonKey
                );
            }

            const effectiveTmdb = item.tmdbId ?? normalized.tmdbId;
            if (settings.tmdb.enabled && effectiveTmdb) {
                void tmdbDetails({
                    mediaType: 'tv',
                    tmdbId: effectiveTmdb,
                    language: settings.language,
                })
                    .then((details) => setTmdbData(details))
                    .catch(() => {});
            }
        } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
        } finally {
            setLoading(false);
        }
    }, [item, playlist, rawStalkerItem, settings.tmdb.enabled, settings.language]);

    useEffect(() => {
        void loadSeries();
    }, [loadSeries]);

    const activeSeason = useMemo(() => {
        if (!seriesData || seriesData.seasons.length === 0) return null;
        return (
            seriesData.seasons.find((s) => s.seasonKey === selectedSeasonKey) ??
            seriesData.seasons[0]
        );
    }, [seriesData, selectedSeasonKey]);

    useEffect(() => {
        if (!activeSeason) return;
        let cancelled = false;
        const loadPositions = async () => {
            const entries = await Promise.all(
                activeSeason.episodes.map(async (ep) => {
                    const epXtreamId =
                        ep.xtreamEpisodeId ??
                        (Number(ep.id) > 0 ? Number(ep.id) : ep.episodeNumber);
                    try {
                        const pos = await getPlaybackPosition({
                            playlistId: playlist._id,
                            contentXtreamId: epXtreamId,
                            contentType: 'episode',
                        });
                        return [ep.id, pos] as const;
                    } catch {
                        return [ep.id, null] as const;
                    }
                })
            );
            if (!cancelled) {
                setPositions((prev) => ({
                    ...prev,
                    ...Object.fromEntries(entries),
                }));
            }
        };
        void loadPositions();
        return () => {
            cancelled = true;
        };
    }, [activeSeason, playlist._id]);

    const resolveEpisodeStream = useCallback(
        async (ep: NormalizedSeriesEpisode) => {
            const baseHeaders = buildPlaylistHeaders(playlist);
            if (ep.streamUrl) {
                return { url: ep.streamUrl, headers: baseHeaders };
            }
            if (ep.stalkerEpisode) {
                const resolved = await stalkerResolveEpisode(
                    playlist._id,
                    ep.stalkerEpisode
                );
                return {
                    url: resolved.streamUrl,
                    headers: { ...baseHeaders, ...resolved.headers },
                };
            }
            return null;
        },
        [playlist]
    );

    const backdropUrl =
        tmdbImageUrl(
            typeof tmdbData?.backdrop_path === 'string'
                ? tmdbData.backdrop_path
                : undefined,
            'w780'
        ) ?? seriesData?.backdropUrl;
    const posterUrl = cachedPoster ?? seriesData?.posterUrl ?? item.posterUrl;
    const plot =
        (typeof tmdbData?.overview === 'string' && tmdbData.overview) ||
        seriesData?.plot;

    return {
        seriesData,
        selectedSeasonKey,
        setSelectedSeasonKey,
        activeSeason,
        positions,
        backdropUrl,
        posterUrl,
        plot,
        isFavorite,
        setIsFavorite,
        loading,
        error,
        loadSeries,
        resolveEpisodeStream,
    };
}
