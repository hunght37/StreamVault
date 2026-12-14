import { History, Trash2 } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
    Button,
    CoverGridCard,
    SegmentedControl,
    StateView,
} from '../../components/ui';
import {
    clearRecentlyViewed,
    listRecentlyViewed,
} from '../../ipc/tauriBridge';
import {
    useParentalStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { RecentlyViewedRow } from '../../types';
import {
    resolveCollectionPlayback,
    resolveCollectionPlaybackSync,
} from './resolveCollectionPlayback';
import { WatchedTab } from './WatchedTab';

type RecentTab = 'recent' | 'watched';

export function RecentlyViewedPage() {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const parentalActive = useParentalStore((s) => Boolean(s.status?.active));
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const pushToast = useToastStore((s) => s.pushToast);

    const [tab, setTab] = useState<RecentTab>('recent');
    const [items, setItems] = useState<RecentlyViewedRow[]>([]);
    const [loading, setLoading] = useState(true);
    const [error, setError] = useState<string | null>(null);

    const scopePlaylistId =
        settings.collectionScope === 'switch' ? (activePlaylistId ?? undefined) : undefined;

    const loadRecent = useCallback(async () => {
        setLoading(true);
        setError(null);
        try {
            const rows = await listRecentlyViewed({
                playlistId: scopePlaylistId,
                limit: 120,
            });
            setItems(rows);
        } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
        } finally {
            setLoading(false);
        }
    }, [scopePlaylistId, parentalActive]);

    useEffect(() => {
        if (tab === 'recent') {
            void loadRecent();
        }
    }, [tab, loadRecent]);

    const handlePlay = async (item: RecentlyViewedRow) => {
        const isLive = item.type === 'live';
        const contentType = isLive
            ? 'live'
            : item.type === 'series'
              ? 'episode'
              : 'vod';
        const source = {
            playlistId: item.playlistId,
            title: item.title,
            contentType,
            xtreamId: item.xtreamId,
            contentId: item.id,
        } as const;
        const dispatchPlayback = (resolved: {
            streamUrl: string;
            headers?: Record<string, string>;
            drm?: import('../../types').ChannelDrm;
        }) => {
            requestPlayback({
                streamUrl: resolved.streamUrl,
                title: item.title,
                headers: resolved.headers,
                drm: resolved.drm,
                isLive,
                playlistId: item.playlistId,
                contentId: item.id,
                xtreamId: item.xtreamId,
                contentType,
                posterUrl: item.posterUrl,
            });
        };

        const syncResolved = resolveCollectionPlaybackSync(
            source,
            playlists,
            settings.streamFormat
        );
        if (syncResolved?.streamUrl) {
            dispatchPlayback(syncResolved);
            return;
        }
        try {
            const resolved = await resolveCollectionPlayback(
                source,
                playlists,
                settings.streamFormat
            );
            if (!resolved?.streamUrl) {
                pushToast({
                    message: t('EMBEDDED_MPV.PLAYER.PLAYBACK_FAILED'),
                    variant: 'danger',
                });
                return;
            }
            dispatchPlayback(resolved);
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const handleClear = async () => {
        try {
            await clearRecentlyViewed(scopePlaylistId);
            setItems([]);
            pushToast({ message: 'History cleared.', variant: 'success' });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const tabOptions = [
        { value: 'recent' as const, label: t('PORTALS.RECENTLY_VIEWED') },
        { value: 'watched' as const, label: t('WORKSPACE.DASHBOARD.CONTINUE_WATCHING') },
    ];

    return (
        <section className="h-full flex flex-col gap-4 p-5 overflow-y-auto">
            <header className="flex flex-wrap items-center justify-between gap-3">
                <div>
                    <h1 className="m-0 text-[length:var(--app-text-2xl)] font-semibold text-[var(--app-heading-color)]">
                        {t('PORTALS.RECENTLY_VIEWED')}
                    </h1>
                    <p className="mt-1 mb-0 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                        Channels, movies, and episodes opened recently
                    </p>
                </div>

                <div className="flex items-center gap-2.5">
                    <SegmentedControl
                        value={tab}
                        onChange={setTab}
                        options={tabOptions}
                        ariaLabel="History view"
                    />
                    {tab === 'recent' && items.length > 0 ? (
                        <Button
                            variant="secondary"
                            size="sm"
                            leftIcon={<Trash2 className="w-3.5 h-3.5" />}
                            onClick={() => void handleClear()}
                        >
                            {t('CLEAR')}
                        </Button>
                    ) : null}
                </div>
            </header>

            {tab === 'watched' ? (
                <WatchedTab />
            ) : loading ? (
                <StateView kind="loading" title={t('LOADING')} />
            ) : error ? (
                <StateView
                    kind="error"
                    title="Failed to load recently viewed"
                    description={error}
                    primaryAction={{ label: t('RETRY'), onClick: () => void loadRecent() }}
                />
            ) : items.length === 0 ? (
                <StateView
                    kind="empty"
                    icon={<History className="w-5 h-5" />}
                    title={t('PORTALS.NO_RECENT_ITEMS')}
                    description="Anything you watch will appear here for quick replay."
                />
            ) : (
                <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 xl:grid-cols-5 gap-4">
                    {items.map((item) => (
                        <CoverGridCard
                            key={`${item.playlistId}-${item.id}`}
                            title={item.title}
                            subtitle={`${item.playlistName} · ${item.type}`}
                            posterUrl={item.posterUrl}
                            coverSize={settings.coverSize}
                            showTitle={settings.showCoverTitles}
                            onClick={() => void handlePlay(item)}
                        />
                    ))}
                </div>
            )}
        </section>
    );
}
