import { PlayCircle } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CoverGridCard, StateView } from '../../components/ui';
import { listContinueWatching } from '../../ipc/tauriBridge';
import {
    useParentalStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { ContinueWatchingItem } from '../../types';
import {
    resolveCollectionPlayback,
    resolveCollectionPlaybackSync,
} from './resolveCollectionPlayback';

export function WatchedTab() {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const parentalActive = useParentalStore((s) => Boolean(s.status?.active));
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const pushToast = useToastStore((s) => s.pushToast);

    const [items, setItems] = useState<ContinueWatchingItem[]>([]);
    const [loading, setLoading] = useState(true);
    const [error, setError] = useState<string | null>(null);

    const scopePlaylistId =
        settings.collectionScope === 'switch' ? (activePlaylistId ?? undefined) : undefined;

    const load = useCallback(async () => {
        setLoading(true);
        setError(null);
        try {
            const rows = await listContinueWatching({
                playlistId: scopePlaylistId,
                limit: 80,
            });
            setItems(rows);
        } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
        } finally {
            setLoading(false);
        }
    }, [scopePlaylistId, parentalActive]);

    const handlePlay = async (item: ContinueWatchingItem) => {
        const title = item.title ?? `Item #${item.contentXtreamId}`;
        const contentType = item.contentType === 'episode' ? 'episode' : 'vod';
        const source = {
            playlistId: item.playlistId,
            title,
            contentType,
            xtreamId: item.contentXtreamId,
            contentId: item.contentId,
        } as const;
        const dispatchPlayback = (resolved: {
            streamUrl: string;
            headers?: Record<string, string>;
            drm?: import('../../types').ChannelDrm;
        }) => {
            requestPlayback({
                streamUrl: resolved.streamUrl,
                title,
                headers: resolved.headers,
                drm: resolved.drm,
                isLive: false,
                startTimeSeconds: item.positionSeconds,
                playlistId: item.playlistId,
                contentId: item.contentId,
                xtreamId: item.contentXtreamId,
                contentType,
                posterUrl: item.posterUrl,
                seriesId: item.seriesXtreamId,
                seasonNumber: item.seasonNumber,
                episodeNumber: item.episodeNumber,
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

    useEffect(() => {
        void load();
    }, [load]);

    if (loading) {
        return <StateView kind="loading" title={t('LOADING')} />;
    }

    if (error) {
        return (
            <StateView
                kind="error"
                title="Failed to load watch progress"
                description={error}
                primaryAction={{ label: t('RETRY'), onClick: () => void load() }}
            />
        );
    }

    if (items.length === 0) {
        return (
            <StateView
                kind="empty"
                icon={<PlayCircle className="w-5 h-5" />}
                title="No watched progress yet"
                description="Movies and episodes you start watching will appear here with resume progress."
            />
        );
    }

    return (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 xl:grid-cols-5 gap-4">
            {items.map((item) => {
                const duration = item.durationSeconds ?? 0;
                const percent =
                    duration > 0
                        ? Math.min(100, Math.round((item.positionSeconds / duration) * 100))
                        : 0;
                const remainingMinutes =
                    duration > item.positionSeconds
                        ? Math.max(1, Math.round((duration - item.positionSeconds) / 60))
                        : null;
                const subtitle =
                    remainingMinutes !== null
                        ? `${item.playlistName} · ${t('WORKSPACE.DASHBOARD.REMAINING_MINUTES', {
                              minutes: remainingMinutes,
                          })}`
                        : `${item.playlistName} · ${t('WORKSPACE.DASHBOARD.PERCENT_WATCHED', {
                              value: percent,
                          })}`;

                return (
                    <CoverGridCard
                        key={`${item.playlistId}-${item.id}`}
                        title={item.title ?? `Item #${item.contentXtreamId}`}
                        subtitle={subtitle}
                        posterUrl={item.posterUrl}
                        coverSize={settings.coverSize}
                        showTitle={settings.showCoverTitles}
                        progressPercent={percent}
                        onClick={() => void handlePlay(item)}
                    />
                );
            })}
        </div>
    );
}
