import { Suspense, lazy, useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { StateView } from '../../components/ui';
import {
    recordRecentlyViewed,
    stalkerCreateLink,
} from '../../ipc/tauriBridge';
import {
    useNavigationStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
    type WorkspaceRoute,
} from '../../state';
import type { EpgProgram, GlobalSearchResult } from '../../types';
import type { LiveChannelItem } from '../live/types';
import { searchHitToContentRow } from './routeHelpers';
import { useRouteSync, type SelectedMedia } from './useRouteSync';
import { setAppWindowFullscreen } from './windowControls';

const DashboardPage = lazy(() =>
    import('../dashboard/DashboardPage').then((m) => ({
        default: m.DashboardPage,
    }))
);
const SourcesPage = lazy(() =>
    import('../sources/SourcesPage').then((m) => ({ default: m.SourcesPage }))
);
const LiveLayout = lazy(() =>
    import('../live/LiveLayout').then((m) => ({ default: m.LiveLayout }))
);
const EpgPage = lazy(() =>
    import('../epg/EpgPage').then((m) => ({ default: m.EpgPage }))
);
const CatalogGrid = lazy(() =>
    import('../vod/CatalogGrid').then((m) => ({ default: m.CatalogGrid }))
);
const VodDetailPage = lazy(() =>
    import('../vod/VodDetailPage').then((m) => ({ default: m.VodDetailPage }))
);
const SeriesDetailPage = lazy(() =>
    import('../vod/SeriesDetailPage').then((m) => ({
        default: m.SeriesDetailPage,
    }))
);
const ActorPage = lazy(() =>
    import('../vod/ActorPage').then((m) => ({ default: m.ActorPage }))
);
const DiscoverPage = lazy(() =>
    import('../vod/DiscoverPage').then((m) => ({ default: m.DiscoverPage }))
);
const PlayerStage = lazy(() =>
    import('../player/PlayerStage').then((m) => ({ default: m.PlayerStage }))
);
const MultiviewManager = lazy(() =>
    import('../player/MultiviewManager').then((m) => ({
        default: m.MultiviewManager,
    }))
);
const GlobalFavoritesPage = lazy(() =>
    import('../collections/GlobalFavoritesPage').then((m) => ({
        default: m.GlobalFavoritesPage,
    }))
);
const RecentlyViewedPage = lazy(() =>
    import('../collections/RecentlyViewedPage').then((m) => ({
        default: m.RecentlyViewedPage,
    }))
);
const GlobalSearchPage = lazy(() =>
    import('../collections/GlobalSearchPage').then((m) => ({
        default: m.GlobalSearchPage,
    }))
);
const DownloadsPage = lazy(() =>
    import('../downloads/DownloadsPage').then((m) => ({
        default: m.DownloadsPage,
    }))
);
const DvrPage = lazy(() =>
    import('../dvr/DvrPage').then((m) => ({ default: m.DvrPage }))
);
const SettingsPage = lazy(() =>
    import('../settings/SettingsPage').then((m) => ({
        default: m.SettingsPage,
    }))
);

export function AppRouteView({ route }: { route: WorkspaceRoute }) {
    const { t } = useTranslation();
    const navigate = useNavigationStore((s) => s.navigate);
    const goBack = useNavigationStore((s) => s.goBack);
    const canGoBack = useNavigationStore((s) => s.canGoBack);
    const routeParam = useNavigationStore((s) => s.current.param);
    const settings = useSettingsStore((s) => s.settings);
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const playerOpen = usePlayerStore((s) => s.playerOpen);
    const isFullscreen = usePlayerStore((s) => s.isFullscreen);
    const playbackTarget = usePlayerStore((s) => s.playbackTarget);
    const nextTarget = usePlayerStore((s) => s.nextTarget);
    const setNextTarget = usePlayerStore((s) => s.setNextTarget);
    const setFullscreen = usePlayerStore((s) => s.setFullscreen);
    const closePlayback = usePlayerStore((s) => s.closePlayback);
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const pushToast = useToastStore((s) => s.pushToast);

    const overviewRoute: WorkspaceRoute = settings.showDashboard
        ? 'dashboard'
        : 'sources';
    const prevRouteRef = useRef<WorkspaceRoute>(route);
    useEffect(() => {
        const prev = prevRouteRef.current;
        prevRouteRef.current = route;
        if (prev === 'live' && route !== 'live' && playerOpen && playbackTarget?.isLive) {
            setFullscreen(false);
            void setAppWindowFullscreen(false);
            closePlayback();
        }
    }, [route, playerOpen, playbackTarget?.isLive, setFullscreen, closePlayback]);

    const [activeLiveId, setActiveLiveId] = useState<string | null>(null);
    const [selectedVod, setSelectedVod] = useState<SelectedMedia | null>(null);
    const [selectedSeries, setSelectedSeries] = useState<SelectedMedia | null>(
        null
    );
    const [selectedActorId, setSelectedActorId] = useState<number | null>(null);

    const activePlaylist =
        playlists.find((p) => p._id === activePlaylistId) ?? playlists[0] ?? null;

    const clearActor = useCallback(() => setSelectedActorId(null), []);

    useRouteSync({
        route,
        routeParam,
        activePlaylist,
        playlists,
        playerOpen,
        playbackTarget,
        settings,
        setNextTarget,
        onSelectVod: setSelectedVod,
        onSelectSeries: setSelectedSeries,
        onClearActor: clearActor,
    });

    const handlePlayChannel = useCallback(
        async (ch: LiveChannelItem) => {
            setActiveLiveId(ch.id);
            let streamUrl = ch.streamUrl;
            let headers = ch.headers;

            if (
                ch.sourceType === 'stalker' &&
                (!streamUrl || !/^https?:\/\//i.test(streamUrl))
            ) {
                try {
                    const resolved = await stalkerCreateLink({
                        playlistId: ch.playlistId,
                        mediaType: 'itv',
                        cmd: streamUrl || String(ch.xtreamId ?? ch.id),
                    });
                    streamUrl = resolved.streamUrl;
                    headers = { ...headers, ...resolved.headers };
                } catch (err) {
                    pushToast({
                        message:
                            err instanceof Error ? err.message : String(err),
                        variant: 'danger',
                    });
                    return;
                }
            }

            if (!streamUrl) {
                pushToast({
                    message: t('EMBEDDED_MPV.PLAYER.PLAYBACK_FAILED'),
                    variant: 'danger',
                });
                return;
            }

            if (ch.contentId) {
                void recordRecentlyViewed(ch.contentId, ch.playlistId).catch(
                    () => {}
                );
            }

            requestPlayback({
                streamUrl,
                title: ch.name,
                headers,
                drm: ch.drm,
                isLive: true,
                playlistId: ch.playlistId,
                sourceItemKey: ch.id,
                contentId: ch.contentId,
                xtreamId: ch.xtreamId,
                contentType: 'live',
                posterUrl: ch.logoUrl,
                epgChannelId: ch.epgChannelId,
            });
        },
        [pushToast, requestPlayback, t]
    );

    const handlePlayerBackToOverview = useCallback(() => {
        setFullscreen(false);
        void setAppWindowFullscreen(false);
        closePlayback();
        navigate(overviewRoute);
    }, [setFullscreen, closePlayback, navigate, overviewRoute]);

    const handleLiveDockedBack = useCallback(() => {
        closePlayback();
        if (canGoBack()) {
            goBack();
        }
    }, [closePlayback, canGoBack, goBack]);

    const handleOverlayBack = useCallback(() => {
        setFullscreen(false);
        void setAppWindowFullscreen(false);
        closePlayback();
        goBack();
    }, [setFullscreen, closePlayback, goBack]);

    const handlePlayCatchup = useCallback(
        (catchupUrl: string, program: EpgProgram, ch: LiveChannelItem) => {
            requestPlayback({
                streamUrl: catchupUrl,
                title: `${ch.name} · ${program.title}`,
                headers: ch.headers,
                drm: ch.drm,
                isLive: false,
                playlistId: ch.playlistId,
                contentId: ch.contentId,
                xtreamId: ch.xtreamId,
                contentType: 'catchup',
                posterUrl: ch.logoUrl,
                epgChannelId: ch.epgChannelId,
            });
        },
        [requestPlayback]
    );

    const openSearchMatch = useCallback(
        (match: GlobalSearchResult) => {
            const pl =
                playlists.find((p) => p._id === match.playlistId) ??
                playlists[0];
            if (!pl) return;
            const item = searchHitToContentRow(match);
            setSelectedActorId(null);
            if (match.contentType === 'series') {
                setSelectedSeries({ item, playlist: pl });
                navigate('series');
            } else {
                setSelectedVod({ item, playlist: pl });
                navigate('movies');
            }
        },
        [playlists, navigate]
    );

    const renderContent = () => {
        if (selectedActorId !== null && (route === 'movies' || route === 'series')) {
            return (
                <ActorPage
                    personId={selectedActorId}
                    onBack={() => setSelectedActorId(null)}
                    onSelectLocalMatch={openSearchMatch}
                />
            );
        }

        switch (route) {
            case 'dashboard':
                return <DashboardPage />;
            case 'sources':
                return <SourcesPage />;
            case 'live':
                return (
                    <LiveLayout
                        activeChannelId={activeLiveId}
                        selectedChannelParam={routeParam}
                        onChannelParamConsumed={() => navigate('live')}
                        onPlayChannel={(ch) => void handlePlayChannel(ch)}
                        playerSlot={
                            playerOpen && playbackTarget ? (
                                <PlayerStage
                                    docked={!isFullscreen}
                                    nextTarget={nextTarget}
                                    onSelectLiveChannel={(ch) =>
                                        void handlePlayChannel(ch)
                                    }
                                    onBack={handleLiveDockedBack}
                                    onBackToOverview={handlePlayerBackToOverview}
                                />
                            ) : undefined
                        }
                    />
                );
            case 'movies':
                return selectedVod ? (
                    <VodDetailPage
                        item={selectedVod.item}
                        playlist={selectedVod.playlist}
                        onBack={() => {
                            setSelectedVod(null);
                            if (routeParam) {
                                navigate('movies');
                            }
                        }}
                        onSelectActor={setSelectedActorId}
                    />
                ) : (
                    <CatalogGrid
                        catalogType="movie"
                        onSelectItem={(item, playlist) => {
                            setSelectedActorId(null);
                            setSelectedVod({ item, playlist });
                        }}
                    />
                );
            case 'series':
                return selectedSeries ? (
                    <SeriesDetailPage
                        item={selectedSeries.item}
                        playlist={selectedSeries.playlist}
                        onBack={() => {
                            setSelectedSeries(null);
                            if (routeParam) {
                                navigate('series');
                            }
                        }}
                        onSelectActor={setSelectedActorId}
                    />
                ) : (
                    <CatalogGrid
                        catalogType="series"
                        onSelectItem={(item, playlist) => {
                            setSelectedActorId(null);
                            setSelectedSeries({ item, playlist });
                        }}
                    />
                );
            case 'epg':
                return <EpgPage onPlayCatchup={handlePlayCatchup} />;
            case 'discover': {
                const seedTmdbId =
                    routeParam && Number(routeParam) > 0
                        ? Number(routeParam)
                        : undefined;
                return (
                    <DiscoverPage
                        seedTmdbId={seedTmdbId}
                        onSelectMatch={openSearchMatch}
                    />
                );
            }
            case 'multiview':
                return <MultiviewManager onExit={() => navigate('live')} />;
            case 'favorites':
                return <GlobalFavoritesPage />;
            case 'recent':
                return <RecentlyViewedPage />;
            case 'search':
                return <GlobalSearchPage />;
            case 'downloads':
                return <DownloadsPage />;
            case 'dvr':
                return <DvrPage />;
            case 'settings':
                return <SettingsPage />;
        }
    };

    const showOverlayPlayer =
        playerOpen &&
        Boolean(playbackTarget) &&
        route !== 'live' &&
        route !== 'multiview';

    return (
        <Suspense
            fallback={
                <div className="h-full flex items-center justify-center">
                    <StateView kind="loading" title={t('LOADING')} />
                </div>
            }
        >
            {renderContent()}
            {showOverlayPlayer ? (
                <PlayerStage
                    nextTarget={nextTarget}
                    onSelectLiveChannel={(ch) => void handlePlayChannel(ch)}
                    onBack={handleOverlayBack}
                    onBackToOverview={handlePlayerBackToOverview}
                />
            ) : null}
        </Suspense>
    );
}
