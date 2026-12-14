import {
    AlertTriangle,
    FolderOpen,
    HardDrive,
    Play,
    RefreshCw,
    Trash2,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, CoverGridCard, StateView } from '../../components/ui';
import {
    artworkCacheUrl,
    downloadRedownloadMissing,
    downloadRemove,
    downloadRevealFile,
} from '../../ipc/tauriBridge';
import { usePlayerStore, useSettingsStore, useToastStore } from '../../state';
import type { DownloadItem } from '../../types';

export interface DownloadLibraryGridProps {
    items: DownloadItem[];
    onSelectItem: (item: DownloadItem, cachedPoster?: string) => void;
    onRefresh: () => void;
}

export function formatBytes(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes <= 0) {
        return '0 B';
    }
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    const idx = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
    const val = bytes / 1024 ** idx;
    return `${val.toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
}

export function DownloadLibraryGrid({
    items,
    onSelectItem,
    onRefresh,
}: DownloadLibraryGridProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const pushToast = useToastStore((s) => s.pushToast);

    const [artworkMap, setArtworkMap] = useState<Record<number, string>>({});

    useEffect(() => {
        let active = true;
        const targets = items.filter((i) => Boolean(i.posterUrl) && !artworkMap[i.id]);
        if (targets.length === 0) {
            return;
        }
        void Promise.allSettled(
            targets.map(async (item) => {
                if (!item.posterUrl) {
                    return null;
                }
                const cached = await artworkCacheUrl(item.posterUrl);
                return { id: item.id, url: cached };
            })
        ).then((results) => {
            if (!active) {
                return;
            }
            const updates: Record<number, string> = {};
            for (const res of results) {
                if (res.status === 'fulfilled' && res.value) {
                    updates[res.value.id] = res.value.url;
                }
            }
            if (Object.keys(updates).length > 0) {
                setArtworkMap((prev) => ({ ...prev, ...updates }));
            }
        });
        return () => {
            active = false;
        };
    }, [items, artworkMap]);

    if (items.length === 0) {
        return (
            <StateView
                kind="empty"
                icon={<HardDrive className="w-5 h-5" />}
                title={t('DOWNLOADS.EMPTY')}
                description={t('DOWNLOADS.EMPTY_HINT')}
            />
        );
    }

    const handlePlayLocal = (item: DownloadItem) => {
        if (!item.filePath) {
            pushToast({
                message: t('DOWNLOADS.STATUS.FILE_MISSING'),
                variant: 'warning',
            });
            return;
        }
        requestPlayback({
            streamUrl: item.filePath,
            title: item.title,
            isLive: false,
            playlistId: item.playlistId,
            xtreamId: item.xtreamId,
            contentType: 'download',
            posterUrl: artworkMap[item.id] ?? item.posterUrl,
        });
    };

    const handleReveal = async (item: DownloadItem) => {
        if (!item.filePath) {
            return;
        }
        try {
            await downloadRevealFile(item.filePath);
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'warning',
            });
        }
    };

    const handleRedownload = async (item: DownloadItem) => {
        try {
            await downloadRedownloadMissing(item.id);
            onRefresh();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const handleRemove = async (item: DownloadItem) => {
        try {
            await downloadRemove(item.id, false);
            onRefresh();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    return (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4">
            {items.map((item) => {
                const cachedPoster = artworkMap[item.id] ?? item.posterUrl;
                const fileMissing = !item.filePath;
                return (
                    <div
                        key={item.id}
                        className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-3 flex flex-col gap-2"
                    >
                        <CoverGridCard
                            title={item.title}
                            subtitle={`${item.contentType} · ${formatBytes(item.bytesDownloaded)}`}
                            posterUrl={cachedPoster}
                            coverSize={settings.coverSize}
                            showTitle={settings.showCoverTitles}
                            onClick={() => onSelectItem(item, cachedPoster)}
                            topLeftBadge={
                                <span className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] font-semibold bg-black/75 text-white">
                                    {t('DOWNLOADS.OFFLINE_BADGE')}
                                </span>
                            }
                            topRightBadge={
                                fileMissing ? (
                                    <span className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] font-semibold bg-[var(--app-danger-surface)] text-[var(--app-danger-text)] inline-flex items-center gap-1">
                                        <AlertTriangle className="w-3 h-3" />
                                        Missing
                                    </span>
                                ) : undefined
                            }
                        />

                        <div className="flex items-center justify-between gap-1.5 pt-1">
                            <Button
                                size="sm"
                                variant="primary"
                                leftIcon={<Play className="w-3.5 h-3.5" />}
                                onClick={() => handlePlayLocal(item)}
                            >
                                {t('DOWNLOADS.PLAY_LOCAL')}
                            </Button>

                            <div className="flex items-center gap-1">
                                {item.filePath ? (
                                    <Button
                                        size="icon"
                                        variant="ghost"
                                        aria-label={`${t('DOWNLOADS.REVEAL')} ${item.title}`}
                                        onClick={() => void handleReveal(item)}
                                    >
                                        <FolderOpen className="w-4 h-4" />
                                    </Button>
                                ) : (
                                    <Button
                                        size="icon"
                                        variant="ghost"
                                        aria-label={`Redownload missing ${item.title}`}
                                        onClick={() => void handleRedownload(item)}
                                    >
                                        <RefreshCw className="w-4 h-4" />
                                    </Button>
                                )}
                                <Button
                                    size="icon"
                                    variant="ghost"
                                    aria-label={`${t('DOWNLOADS.REMOVE')} ${item.title}`}
                                    onClick={() => void handleRemove(item)}
                                >
                                    <Trash2 className="w-4 h-4 text-[var(--app-danger-text)]" />
                                </Button>
                            </div>
                        </div>
                    </div>
                );
            })}
        </div>
    );
}
