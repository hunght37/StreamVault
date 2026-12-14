import { AlertTriangle, Settings, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, SegmentedControl, StateView } from '../../components/ui';
import {
    downloadClearCompleted,
    onDownloadProgress,
} from '../../ipc/tauriBridge';
import {
    useDownloadsStore,
    useNavigationStore,
    useToastStore,
} from '../../state';
import type { DownloadItem } from '../../types';
import { DownloadLibraryGrid } from './DownloadLibraryGrid';
import { DownloadQueueList } from './DownloadQueueList';
import { OfflineDetailPage } from './OfflineDetailPage';

type DownloadTab = 'active' | 'attention' | 'library';

export function DownloadsPage() {
    const { t } = useTranslation();
    const navigate = useNavigationStore((s) => s.navigate);
    const pushToast = useToastStore((s) => s.pushToast);

    const items = useDownloadsStore((s) => s.items);
    const toolsStatus = useDownloadsStore((s) => s.toolsStatus);
    const loading = useDownloadsStore((s) => s.loading);
    const loadDownloads = useDownloadsStore((s) => s.loadDownloads);
    const refreshToolsStatus = useDownloadsStore((s) => s.refreshToolsStatus);
    const applyProgressEvent = useDownloadsStore((s) => s.applyProgressEvent);

    const [tab, setTab] = useState<DownloadTab>('active');
    const [selectedOffline, setSelectedOffline] = useState<{
        item: DownloadItem;
        poster?: string;
    } | null>(null);

    useEffect(() => {
        void loadDownloads();
        void refreshToolsStatus();
        let unlisten: (() => void) | undefined;
        void onDownloadProgress((evt) => {
            applyProgressEvent(evt);
        }).then((fn) => {
            unlisten = fn;
        });
        return () => {
            unlisten?.();
        };
    }, [loadDownloads, refreshToolsStatus, applyProgressEvent]);

    const activeItems = useMemo(
        () =>
            items.filter(
                (d) => d.status === 'queued' || d.status === 'downloading'
            ),
        [items]
    );
    const attentionItems = useMemo(
        () =>
            items.filter(
                (d) =>
                    d.status === 'paused' ||
                    d.status === 'failed' ||
                    d.status === 'canceled'
            ),
        [items]
    );
    const completedItems = useMemo(
        () => items.filter((d) => d.status === 'completed'),
        [items]
    );

    const missingTools: string[] = [];
    if (toolsStatus && !toolsStatus.nM3u8dlRe.available) {
        missingTools.push('N_m3u8DL-RE.exe');
    }
    if (toolsStatus && !toolsStatus.ffmpeg.available) {
        missingTools.push('ffmpeg.exe');
    }

    const handleClearCompleted = async () => {
        try {
            await downloadClearCompleted();
            await loadDownloads();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    if (selectedOffline) {
        return (
            <OfflineDetailPage
                item={selectedOffline.item}
                cachedPosterUrl={selectedOffline.poster}
                onBack={() => setSelectedOffline(null)}
            />
        );
    }

    const tabOptions = [
        {
            value: 'active' as const,
            label: `${t('DOWNLOADS.DOWNLOADING_NOW')} (${activeItems.length})`,
        },
        {
            value: 'attention' as const,
            label: `${t('DOWNLOADS.NEEDS_ATTENTION')} (${attentionItems.length})`,
        },
        {
            value: 'library' as const,
            label: `${t('DOWNLOADS.READY_TO_WATCH')} (${completedItems.length})`,
        },
    ];

    return (
        <section className="h-full flex flex-col gap-4 p-5 overflow-y-auto">
            <header className="flex flex-wrap items-center justify-between gap-3">
                <div>
                    <h1 className="m-0 text-[length:var(--app-text-2xl)] font-semibold text-[var(--app-heading-color)]">
                        {t('DOWNLOADS.TITLE')}
                    </h1>
                    <p className="mt-1 mb-0 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                        Offline movies, episodes, and catch-up archives
                    </p>
                </div>

                <div className="flex flex-wrap items-center gap-2.5">
                    <SegmentedControl
                        value={tab}
                        onChange={setTab}
                        options={tabOptions}
                        ariaLabel="Download sections"
                    />
                    {completedItems.length > 0 ? (
                        <Button
                            size="sm"
                            variant="secondary"
                            leftIcon={<Trash2 className="w-3.5 h-3.5" />}
                            onClick={() => void handleClearCompleted()}
                        >
                            {t('DOWNLOADS.CLEAR_COMPLETED')}
                        </Button>
                    ) : null}
                </div>
            </header>

            {missingTools.length > 0 ? (
                <div
                    role="status"
                    className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-expiry-warn-surface)] p-3.5 flex flex-wrap items-center justify-between gap-3"
                >
                    <div className="flex items-center gap-2.5 text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]">
                        <AlertTriangle
                            className="w-4 h-4 text-[var(--app-status-warning)] shrink-0"
                            aria-hidden="true"
                        />
                        <span>
                            {t('DOWNLOADS.ERROR_MISSING_TOOL', {
                                tool: missingTools.join(', '),
                            })}
                        </span>
                    </div>
                    <Button
                        size="sm"
                        variant="secondary"
                        leftIcon={<Settings className="w-3.5 h-3.5" />}
                        onClick={() => navigate('settings', 'playback')}
                    >
                        {t('SETTINGS.PLAYBACK')}
                    </Button>
                </div>
            ) : null}

            {loading && items.length === 0 ? (
                <StateView kind="loading" title={t('LOADING')} />
            ) : tab === 'active' ? (
                <DownloadQueueList
                    items={activeItems}
                    mode="active"
                    onRefresh={() => void loadDownloads()}
                />
            ) : tab === 'attention' ? (
                <DownloadQueueList
                    items={attentionItems}
                    mode="attention"
                    onRefresh={() => void loadDownloads()}
                />
            ) : (
                <DownloadLibraryGrid
                    items={completedItems}
                    onSelectItem={(item, poster) =>
                        setSelectedOffline({ item, poster })
                    }
                    onRefresh={() => void loadDownloads()}
                />
            )}
        </section>
    );
}
