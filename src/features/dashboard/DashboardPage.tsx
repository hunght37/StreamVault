import { Plus, SlidersHorizontal, Tv } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import {
    useNavigationStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { DashboardRailsSettings } from '../../types';
import { ContinueWatchingRail } from './ContinueWatchingRail';
import { DashboardCustomizeDialog } from './DashboardCustomizeDialog';
import { HeroBanner } from './HeroBanner';
import { MediaRail } from './MediaRail';
import { useDashboardData } from './useDashboardData';

export function DashboardPage() {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const saveSettings = useSettingsStore((s) => s.saveSettings);
    const playlists = useSourcesStore((s) => s.playlists);
    const setActivePlaylist = useSourcesStore((s) => s.setActivePlaylist);
    const navigate = useNavigationStore((s) => s.navigate);
    const pushToast = useToastStore((s) => s.pushToast);

    const [customizeOpen, setCustomizeOpen] = useState(false);
    const rails = settings.dashboardRails;

    const {
        continueItems,
        liveFavoriteCards,
        recentLiveCards,
        favoriteVodCards,
        recentSourceCards,
        xtreamAddedCards,
        tmdbTrendingCards,
        tmdbRecCards,
        heroItem,
    } = useDashboardData(settings);

    const handleSaveRails = async (nextRails: DashboardRailsSettings) => {
        try {
            await saveSettings({ ...settings, dashboardRails: nextRails });
            pushToast({ message: t('SETTINGS.SETTINGS_SAVED'), variant: 'success' });
        } catch (err) {
            pushToast({
                message:
                    err instanceof Error
                        ? err.message
                        : t('SETTINGS.SETTINGS_SAVE_FAILED'),
                variant: 'danger',
            });
        }
    };

    const hasAnyVisibleContent =
        rails.hero ||
        (rails.continueWatching && continueItems.length > 0) ||
        (rails.liveFavorites && liveFavoriteCards.length > 0) ||
        (rails.recentlyWatchedLive && recentLiveCards.length > 0) ||
        (rails.favoriteMoviesAndSeries && favoriteVodCards.length > 0) ||
        (rails.recentSources && recentSourceCards.length > 0) ||
        (rails.xtreamRecentlyAdded && xtreamAddedCards.length > 0) ||
        (rails.tmdbTrending && tmdbTrendingCards.length > 0) ||
        (rails.tmdbRecommendations && tmdbRecCards.length > 0);

    return (
        <div className="h-full overflow-y-auto px-6 py-5 flex flex-col gap-6">
            <header className="flex items-center justify-between gap-4">
                <div>
                    <h1 className="m-0 text-[length:var(--app-text-2xl)] font-bold text-[var(--app-heading-color)]">
                        {t('WORKSPACE.SHELL.RAIL_DASHBOARD')}
                    </h1>
                    <p className="mt-0.5 mb-0 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        {t('SETTINGS.DASHBOARD_SUBTITLE')}
                    </p>
                </div>
                <div className="flex items-center gap-2">
                    <Button
                        variant="secondary"
                        size="sm"
                        leftIcon={<SlidersHorizontal className="w-3.5 h-3.5" />}
                        onClick={() => setCustomizeOpen(true)}
                    >
                        {t('SETTINGS.DASHBOARD')}
                    </Button>
                    <Button
                        variant="primary"
                        size="sm"
                        leftIcon={<Plus className="w-3.5 h-3.5" />}
                        onClick={() => navigate('sources')}
                    >
                        {t('HOME.PLAYLISTS.MY_PLAYLISTS')}
                    </Button>
                </div>
            </header>

            {rails.hero ? <HeroBanner item={heroItem} /> : null}

            {rails.continueWatching ? (
                <ContinueWatchingRail
                    items={continueItems}
                    coverSize={settings.coverSize}
                    showCoverTitles={settings.showCoverTitles}
                    onSelect={(item) => {
                        setActivePlaylist(item.playlistId);
                        navigate(
                            item.contentType === 'episode' ? 'series' : 'movies',
                            String(
                                item.contentType === 'episode'
                                    ? (item.seriesXtreamId ?? item.contentXtreamId)
                                    : item.contentXtreamId
                            )
                        );
                    }}
                />
            ) : null}

            {rails.liveFavorites ? (
                <MediaRail
                    railId="liveFavorites"
                    title={t('WORKSPACE.DASHBOARD.LIVE_FAVORITES')}
                    items={liveFavoriteCards}
                    coverSize={settings.coverSize}
                    showCoverTitles={settings.showCoverTitles}
                />
            ) : null}

            {rails.recentlyWatchedLive ? (
                <MediaRail
                    railId="recentlyWatchedLive"
                    title={t('WORKSPACE.DASHBOARD.RECENTLY_WATCHED_LIVE_TV')}
                    items={recentLiveCards}
                    coverSize={settings.coverSize}
                    showCoverTitles={settings.showCoverTitles}
                />
            ) : null}

            {rails.favoriteMoviesAndSeries ? (
                <MediaRail
                    railId="favoriteMoviesAndSeries"
                    title={t('WORKSPACE.DASHBOARD.FAVORITE_MOVIES_AND_SERIES')}
                    items={favoriteVodCards}
                    coverSize={settings.coverSize}
                    showCoverTitles={settings.showCoverTitles}
                />
            ) : null}

            {rails.recentSources ? (
                <MediaRail
                    railId="recentSources"
                    title={t('WORKSPACE.DASHBOARD.RECENT_SOURCES')}
                    items={recentSourceCards}
                    coverSize={settings.coverSize}
                    showCoverTitles={settings.showCoverTitles}
                />
            ) : null}

            {rails.xtreamRecentlyAdded ? (
                <MediaRail
                    railId="xtreamRecentlyAdded"
                    title={t('WORKSPACE.DASHBOARD.XTREAM_RECENTLY_ADDED')}
                    items={xtreamAddedCards}
                    coverSize={settings.coverSize}
                    showCoverTitles={settings.showCoverTitles}
                />
            ) : null}

            {rails.tmdbTrending ? (
                <MediaRail
                    railId="tmdbTrending"
                    title={t('WORKSPACE.DASHBOARD.TMDB_TRENDING')}
                    items={tmdbTrendingCards}
                    coverSize={settings.coverSize}
                    showCoverTitles={settings.showCoverTitles}
                />
            ) : null}

            {rails.tmdbRecommendations ? (
                <MediaRail
                    railId="tmdbRecommendations"
                    title={t('WORKSPACE.DASHBOARD.TMDB_RECOMMENDED')}
                    items={tmdbRecCards}
                    coverSize={settings.coverSize}
                    showCoverTitles={settings.showCoverTitles}
                />
            ) : null}

            {!hasAnyVisibleContent && playlists.length === 0 ? (
                <StateView
                    kind="empty"
                    icon={<Tv className="w-5 h-5" />}
                    title={t('HOME.PLAYLISTS.SOURCES_WELCOME_TITLE')}
                    description={t('HOME.PLAYLISTS.SOURCES_WELCOME_BODY')}
                    primaryAction={{
                        label: t('WORKSPACE.SHELL.RAIL_SOURCES'),
                        onClick: () => navigate('sources'),
                    }}
                />
            ) : null}

            <DashboardCustomizeDialog
                open={customizeOpen}
                rails={rails}
                onClose={() => setCustomizeOpen(false)}
                onSave={handleSaveRails}
            />
        </div>
    );
}
