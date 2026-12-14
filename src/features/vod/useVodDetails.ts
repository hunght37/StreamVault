import { useEffect, useMemo, useState } from 'react';
import {
    artworkCacheUrl,
    getPlaybackPosition,
    listFavorites,
    stalkerCreateLink,
    tmdbDetails,
    xtreamGetVodInfo,
} from '../../ipc/tauriBridge';
import { useSettingsStore } from '../../state';
import type { ContentRow, Playlist } from '../../types';
import type { TmdbCastItem } from './VodCastGrid';
import {
    buildPlaylistHeaders,
    buildXtreamVodUrl,
    formatRuntimeSeconds,
    tmdbImageUrl,
} from './vodHelpers';

export function useVodDetails(activeItem: ContentRow, activePlaylist: Playlist) {
    const settings = useSettingsStore((s) => s.settings);
    const [vodInfo, setVodInfo] = useState<Record<string, unknown> | null>(null);
    const [tmdbData, setTmdbData] = useState<Record<string, unknown> | null>(null);
    const [cachedPoster, setCachedPoster] = useState<string | undefined>(
        activeItem.posterUrl
    );
    const [resumeSeconds, setResumeSeconds] = useState(0);
    const [isFavorite, setIsFavorite] = useState(false);
    const [loading, setLoading] = useState(false);

    useEffect(() => {
        setCachedPoster(activeItem.posterUrl);
    }, [activeItem.posterUrl]);

    useEffect(() => {
        let cancelled = false;
        setLoading(true);

        const loadMeta = async () => {
            if (activeItem.posterUrl) {
                void artworkCacheUrl(activeItem.posterUrl)
                    .then((url) => {
                        if (!cancelled && url) setCachedPoster(url);
                    })
                    .catch(() => {});
            }

            const [posRes, favRes, xtreamRes] = await Promise.allSettled([
                getPlaybackPosition({
                    playlistId: activePlaylist._id,
                    contentXtreamId: activeItem.xtreamId,
                    contentType: 'vod',
                }),
                listFavorites({
                    playlistId: activePlaylist._id,
                    contentType: 'movie',
                }),
                activePlaylist.type === 'xtream'
                    ? xtreamGetVodInfo(activePlaylist._id, activeItem.xtreamId)
                    : Promise.resolve(null),
            ]);

            if (cancelled) return;

            if (posRes.status === 'fulfilled' && posRes.value) {
                setResumeSeconds(posRes.value.positionSeconds);
            }
            if (favRes.status === 'fulfilled') {
                setIsFavorite(
                    favRes.value.some(
                        (f) =>
                            f.id === activeItem.id ||
                            f.xtreamId === activeItem.xtreamId
                    )
                );
            }

            let effectiveTmdbId = activeItem.tmdbId;
            if (xtreamRes.status === 'fulfilled' && xtreamRes.value) {
                setVodInfo(xtreamRes.value);
                const info = xtreamRes.value.info as
                    | Record<string, unknown>
                    | undefined;
                const infoTmdb = Number(info?.tmdb_id ?? info?.tmdb);
                if (!effectiveTmdbId && Number.isFinite(infoTmdb) && infoTmdb > 0) {
                    effectiveTmdbId = infoTmdb;
                }
            }

            if (settings.tmdb.enabled && effectiveTmdbId) {
                try {
                    const details = await tmdbDetails({
                        mediaType: 'movie',
                        tmdbId: effectiveTmdbId,
                        language: settings.language,
                    });
                    if (!cancelled) setTmdbData(details);
                } catch {
                    // Best-effort TMDB enrichment
                }
            }
            if (!cancelled) setLoading(false);
        };

        void loadMeta();
        return () => {
            cancelled = true;
        };
    }, [activeItem, activePlaylist, settings.tmdb.enabled, settings.language]);

    const xtreamInfo = (vodInfo?.info as Record<string, unknown> | undefined) ?? {};
    const movieData =
        (vodInfo?.movie_data as Record<string, unknown> | undefined) ?? {};

    const plot =
        (typeof tmdbData?.overview === 'string' && tmdbData.overview) ||
        (typeof xtreamInfo.plot === 'string' && xtreamInfo.plot) ||
        (typeof xtreamInfo.description === 'string'
            ? xtreamInfo.description
            : '');

    const trailerUrl = useMemo(() => {
        if (
            typeof xtreamInfo.youtube_trailer === 'string' &&
            xtreamInfo.youtube_trailer.trim()
        ) {
            return xtreamInfo.youtube_trailer;
        }
        const videos = tmdbData?.videos as
            | { results?: Array<Record<string, unknown>> }
            | undefined;
        const yt = videos?.results?.find(
            (v) => v.site === 'YouTube' && typeof v.key === 'string'
        );
        return yt && typeof yt.key === 'string' ? yt.key : undefined;
    }, [xtreamInfo.youtube_trailer, tmdbData]);

    const backdropUrl =
        tmdbImageUrl(
            typeof tmdbData?.backdrop_path === 'string'
                ? tmdbData.backdrop_path
                : undefined,
            'w780'
        ) ??
        activeItem.backdropUrl ??
        (typeof xtreamInfo.backdrop_path === 'string'
            ? xtreamInfo.backdrop_path
            : undefined);

    const posterUrl =
        cachedPoster ??
        tmdbImageUrl(
            typeof tmdbData?.poster_path === 'string'
                ? tmdbData.poster_path
                : undefined,
            'w500'
        ) ??
        activeItem.posterUrl;

    const castList: TmdbCastItem[] = useMemo(() => {
        const credits = tmdbData?.credits as
            | { cast?: Array<Record<string, unknown>> }
            | undefined;
        if (!Array.isArray(credits?.cast)) return [];
        return credits.cast.slice(0, 10).map((c) => ({
            id: Number(c.id ?? 0),
            name: String(c.name ?? ''),
            character: typeof c.character === 'string' ? c.character : undefined,
            profilePath: tmdbImageUrl(
                typeof c.profile_path === 'string' ? c.profile_path : undefined,
                'w185'
            ),
        }));
    }, [tmdbData]);

    const runtimeSec = Number(xtreamInfo.duration_secs ?? 0);
    const runtimeLabel = formatRuntimeSeconds(
        runtimeSec ||
            (typeof tmdbData?.runtime === 'number' ? tmdbData.runtime * 60 : 0)
    );

    const resolveStreamUrl = async () => {
        const headers = buildPlaylistHeaders(activePlaylist);
        if (activePlaylist.type === 'xtream') {
            const ext =
                typeof movieData.container_extension === 'string'
                    ? movieData.container_extension
                    : 'mp4';
            return {
                url: buildXtreamVodUrl(activePlaylist, activeItem.xtreamId, ext),
                headers,
            };
        }
        if (activePlaylist.type === 'stalker') {
            const cmd = activeItem.directSource ?? String(activeItem.xtreamId);
            const resolved = await stalkerCreateLink({
                playlistId: activePlaylist._id,
                mediaType: 'vod',
                cmd,
            });
            return {
                url: resolved.streamUrl,
                headers: { ...headers, ...resolved.headers },
            };
        }
        if (activeItem.directSource) {
            return { url: activeItem.directSource, headers };
        }
        return null;
    };

    return {
        plot,
        trailerUrl,
        backdropUrl,
        posterUrl,
        castList,
        runtimeLabel,
        resumeSeconds,
        isFavorite,
        setIsFavorite,
        loading,
        resolveStreamUrl,
    };
}
