import { PlayCircle } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CoverGridCard, StateView } from '../../components/ui';
import { listContinueWatching } from '../../ipc/tauriBridge';
import { usePlayerStore, useSettingsStore, useSourcesStore } from '../../state';
import type { ContinueWatchingItem } from '../../types';

export function WatchedTab() {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);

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
    }, [scopePlaylistId]);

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
                        onClick={() =>
                            requestPlayback({
                                streamUrl: '',
                                title: item.title ?? `Item #${item.contentXtreamId}`,
                                isLive: false,
                                startTimeSeconds: item.positionSeconds,
                                playlistId: item.playlistId,
                                contentId: item.contentId,
                                xtreamId: item.contentXtreamId,
                                contentType:
                                    item.contentType === 'episode' ? 'episode' : 'vod',
                                posterUrl: item.posterUrl,
                                seriesId: item.seriesXtreamId,
                                seasonNumber: item.seasonNumber,
                                episodeNumber: item.episodeNumber,
                            })
                        }
                    />
                );
            })}
        </div>
    );
}
