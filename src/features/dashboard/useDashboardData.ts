import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
    getXtreamRecentlyAdded,
    listContinueWatching,
    listFavorites,
    listRecentlyViewed,
    tmdbRecommendations,
    tmdbTrending,
} from '../../ipc/tauriBridge';
import { useNavigationStore, useParentalStore, useSourcesStore } from '../../state';
import type {
    ContinueWatchingItem,
    FavoriteRow,
    RecentlyAddedItem,
    RecentlyViewedRow,
    Settings,
} from '../../types';
import type { HeroBannerItem } from './HeroBanner';
import type { MediaRailCardItem } from './MediaRail';

function tmdbImageUrl(path: unknown): string | undefined {
    if (typeof path !== 'string' || !path.trim()) {
        return undefined;
    }
    return path.startsWith('http')
        ? path
        : `https://image.tmdb.org/t/p/w500${path}`;
}

export function useDashboardData(settings: Settings) {
    const { t } = useTranslation();
    const playlists = useSourcesStore((s) => s.playlists);
    const setActivePlaylist = useSourcesStore((s) => s.setActivePlaylist);
    const navigate = useNavigationStore((s) => s.navigate);
    const parentalActive = useParentalStore((s) => s.status?.active ?? false);

    const [continueItems, setContinueItems] = useState<ContinueWatchingItem[]>([]);
    const [favorites, setFavorites] = useState<FavoriteRow[]>([]);
    const [recentViewed, setRecentViewed] = useState<RecentlyViewedRow[]>([]);
    const [xtreamAdded, setXtreamAdded] = useState<RecentlyAddedItem[]>([]);
    const [trendingItems, setTrendingItems] = useState<Record<string, unknown>[]>([]);
    const [recItems, setRecItems] = useState<Record<string, unknown>[]>([]);

    const rails = settings.dashboardRails;

    useEffect(() => {
        let cancelled = false;
        const load = async () => {
            const [cw, favs, recent, xtream] = await Promise.all([
                rails.continueWatching || rails.hero
                    ? listContinueWatching({ limit: 20 }).catch(() => [])
                    : Promise.resolve([]),
                rails.liveFavorites || rails.favoriteMoviesAndSeries
                    ? listFavorites({ limit: 40 }).catch(() => [])
                    : Promise.resolve([]),
                rails.recentlyWatchedLive
                    ? listRecentlyViewed({ limit: 20 }).catch(() => [])
                    : Promise.resolve([]),
                rails.xtreamRecentlyAdded
                    ? getXtreamRecentlyAdded({ limit: 20 }).catch(() => [])
                    : Promise.resolve([]),
            ]);
            if (cancelled) {
                return;
            }
            setContinueItems(cw);
            setFavorites(favs);
            setRecentViewed(recent);
            setXtreamAdded(xtream);

            if (settings.tmdb.enabled && rails.tmdbTrending) {
                const trending = await tmdbTrending({ mediaType: 'movie' }).catch(() => []);
                if (!cancelled) {
                    setTrendingItems(trending);
                }
            } else {
                setTrendingItems([]);
            }

            const seedTmdbId =
                favs.find((f) => typeof f.tmdbId === 'number')?.tmdbId ??
                xtream.find((x) => typeof x.tmdbId === 'number')?.tmdbId;

            if (settings.tmdb.enabled && rails.tmdbRecommendations && seedTmdbId) {
                const recs = await tmdbRecommendations({
                    mediaType: 'movie',
                    tmdbId: seedTmdbId,
                }).catch(() => []);
                if (!cancelled) {
                    setRecItems(recs);
                }
            } else {
                setRecItems([]);
            }
        };
        void load();
        return () => {
            cancelled = true;
        };
    }, [
        rails.continueWatching,
        rails.favoriteMoviesAndSeries,
        rails.hero,
        rails.liveFavorites,
        rails.recentlyWatchedLive,
        rails.tmdbRecommendations,
        rails.tmdbTrending,
        rails.xtreamRecentlyAdded,
        settings.tmdb.enabled,
        parentalActive,
    ]);

    const liveFavoriteCards = useMemo<MediaRailCardItem[]>(
        () =>
            favorites
                .filter((f) => f.type === 'live')
                .map((f) => ({
                    id: `fav-live:${f.playlistId}:${f.xtreamId}`,
                    title: f.title,
                    subtitle: f.playlistName,
                    posterUrl: f.posterUrl ?? f.backdropUrl,
                    badge: t('EPG.LIVE_STREAM'),
                    onClick: () => {
                        setActivePlaylist(f.playlistId);
                        navigate('live', String(f.xtreamId));
                    },
                })),
        [favorites, navigate, setActivePlaylist, t]
    );

    const favoriteVodCards = useMemo<MediaRailCardItem[]>(
        () =>
            favorites
                .filter((f) => f.type === 'movie' || f.type === 'series')
                .map((f) => ({
                    id: `fav-vod:${f.playlistId}:${f.type}:${f.xtreamId}`,
                    title: f.title,
                    subtitle: f.playlistName,
                    posterUrl: f.posterUrl ?? f.backdropUrl,
                    onClick: () => {
                        setActivePlaylist(f.playlistId);
                        navigate(
                            f.type === 'series' ? 'series' : 'movies',
                            String(f.xtreamId)
                        );
                    },
                })),
        [favorites, navigate, setActivePlaylist]
    );

    const recentLiveCards = useMemo<MediaRailCardItem[]>(
        () =>
            recentViewed
                .filter((r) => r.type === 'live')
                .map((r) => ({
                    id: `recent-live:${r.playlistId}:${r.id}`,
                    title: r.title,
                    subtitle: r.playlistName,
                    posterUrl: r.posterUrl ?? r.backdropUrl,
                    onClick: () => {
                        setActivePlaylist(r.playlistId);
                        navigate('live', String(r.xtreamId));
                    },
                })),
        [recentViewed, navigate, setActivePlaylist]
    );

    const recentSourceCards = useMemo<MediaRailCardItem[]>(
        () =>
            [...playlists]
                .sort((a, b) => (b.lastUsage || '').localeCompare(a.lastUsage || ''))
                .slice(0, 12)
                .map((pl) => ({
                    id: `source:${pl._id}`,
                    title: pl.title,
                    subtitle: t('HOME.PLAYLISTS.CHANNELS_COUNT', { count: pl.count }),
                    badge: (pl.type ?? 'm3u').toUpperCase(),
                    onClick: () => {
                        setActivePlaylist(pl._id);
                        navigate('live');
                    },
                })),
        [playlists, navigate, setActivePlaylist, t]
    );

    const xtreamAddedCards = useMemo<MediaRailCardItem[]>(
        () =>
            xtreamAdded.map((item) => ({
                id: `xtream-added:${item.playlistId}:${item.id}`,
                title: item.title,
                subtitle: item.playlistName,
                posterUrl: item.posterUrl ?? item.backdropUrl,
                onClick: () => {
                    setActivePlaylist(item.playlistId);
                    navigate(
                        item.type === 'series'
                            ? 'series'
                            : item.type === 'live'
                              ? 'live'
                              : 'movies',
                        String(item.xtreamId)
                    );
                },
            })),
        [xtreamAdded, navigate, setActivePlaylist]
    );

    const tmdbTrendingCards = useMemo<MediaRailCardItem[]>(
        () =>
            trendingItems.map((entry, idx) => ({
                id: `tmdb-trend:${String(entry.id ?? idx)}`,
                title: String(entry.title ?? entry.name ?? `TMDB #${idx + 1}`),
                subtitle:
                    typeof entry.release_date === 'string'
                        ? entry.release_date.slice(0, 4)
                        : undefined,
                posterUrl: tmdbImageUrl(entry.poster_path),
                onClick: () => navigate('discover', String(entry.id ?? '')),
            })),
        [trendingItems, navigate]
    );

    const tmdbRecCards = useMemo<MediaRailCardItem[]>(
        () =>
            recItems.map((entry, idx) => ({
                id: `tmdb-rec:${String(entry.id ?? idx)}`,
                title: String(entry.title ?? entry.name ?? `TMDB #${idx + 1}`),
                subtitle:
                    typeof entry.release_date === 'string'
                        ? entry.release_date.slice(0, 4)
                        : undefined,
                posterUrl: tmdbImageUrl(entry.poster_path),
                onClick: () => navigate('discover', String(entry.id ?? '')),
            })),
        [recItems, navigate]
    );

    const heroItem = useMemo<HeroBannerItem | null>(() => {
        const firstCw = continueItems[0];
        if (firstCw) {
            return {
                title: firstCw.title ?? `#${firstCw.contentXtreamId}`,
                subtitle: firstCw.playlistName,
                backdropUrl: firstCw.backdropUrl,
                posterUrl: firstCw.posterUrl,
                badge: t('WORKSPACE.DASHBOARD.CONTINUE_WATCHING'),
                onPlay: () => {
                    setActivePlaylist(firstCw.playlistId);
                    navigate(
                        firstCw.contentType === 'episode' ? 'series' : 'movies',
                        String(
                            firstCw.contentType === 'episode'
                                ? (firstCw.seriesXtreamId ?? firstCw.contentXtreamId)
                                : firstCw.contentXtreamId
                        )
                    );
                },
            };
        }
        const firstAdded = xtreamAdded[0];
        if (firstAdded) {
            return {
                title: firstAdded.title,
                subtitle: firstAdded.playlistName,
                backdropUrl: firstAdded.backdropUrl,
                posterUrl: firstAdded.posterUrl,
                badge: t('WORKSPACE.DASHBOARD.XTREAM_RECENTLY_ADDED'),
                onPlay: () => {
                    setActivePlaylist(firstAdded.playlistId);
                    navigate(
                        firstAdded.type === 'series'
                            ? 'series'
                            : firstAdded.type === 'live'
                              ? 'live'
                              : 'movies',
                        String(firstAdded.xtreamId)
                    );
                },
            };
        }
        return null;
    }, [continueItems, xtreamAdded, navigate, setActivePlaylist, t]);

    return {
        continueItems,
        liveFavoriteCards,
        recentLiveCards,
        favoriteVodCards,
        recentSourceCards,
        xtreamAddedCards,
        tmdbTrendingCards,
        tmdbRecCards,
        heroItem,
    };
}
