import {
    Download,
    Pause,
    Play,
    RefreshCw,
    RotateCcw,
    Trash2,
    X,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import {
    downloadCancel,
    downloadPause,
    downloadRedownloadMissing,
    downloadRemove,
    downloadResume,
    downloadRetry,
} from '../../ipc/tauriBridge';
import { useToastStore } from '../../state';
import type { DownloadItem, DownloadStatus } from '../../types';
import { formatBytes } from './DownloadLibraryGrid';

export interface DownloadQueueListProps {
    items: DownloadItem[];
    mode: 'active' | 'attention';
    onRefresh: () => void;
}

const STATUS_LABEL_KEY: Record<DownloadStatus, string> = {
    queued: 'DOWNLOADS.STATUS.QUEUED',
    downloading: 'DOWNLOADS.STATUS.DOWNLOADING',
    paused: 'DOWNLOADS.STATUS.PAUSED',
    completed: 'DOWNLOADS.STATUS.COMPLETED',
    failed: 'DOWNLOADS.STATUS.FAILED',
    canceled: 'DOWNLOADS.STATUS.CANCELED',
};

export function DownloadQueueList({
    items,
    mode,
    onRefresh,
}: DownloadQueueListProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const runAction = async (fn: () => Promise<void>) => {
        try {
            await fn();
            onRefresh();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    if (items.length === 0) {
        return (
            <StateView
                kind="empty"
                icon={<Download className="w-5 h-5" />}
                title={
                    mode === 'active'
                        ? 'No active or queued downloads'
                        : 'Nothing needs attention'
                }
                description={
                    mode === 'active'
                        ? t('DOWNLOADS.EMPTY_HINT')
                        : 'Paused, failed, or canceled downloads will appear here.'
                }
            />
        );
    }

    return (
        <div className="flex flex-col gap-2.5">
            {items.map((item) => {
                const total = item.totalBytes ?? 0;
                const pct =
                    total > 0
                        ? Math.min(100, Math.round((item.bytesDownloaded / total) * 100))
                        : null;

                return (
                    <div
                        key={item.id}
                        className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-4 flex flex-col gap-2.5"
                    >
                        <div className="flex flex-wrap items-start justify-between gap-3">
                            <div className="min-w-0 flex-1">
                                <div className="flex items-center gap-2">
                                    <h3 className="m-0 text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)] truncate">
                                        {item.title}
                                    </h3>
                                    <span className="px-2 py-0.5 rounded-[var(--app-radius-full)] text-[length:var(--app-text-2xs)] font-semibold bg-[var(--app-neutral-tag-surface)] text-[var(--app-muted-color)]">
                                        {t(STATUS_LABEL_KEY[item.status])}
                                    </span>
                                </div>
                                <div className="mt-1 sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                                    {formatBytes(item.bytesDownloaded)}
                                    {total > 0 ? ` / ${formatBytes(total)}` : ''}
                                    {pct !== null ? ` (${pct}%)` : ''}
                                </div>
                                {item.errorMessage ? (
                                    <div className="mt-1 text-[length:var(--app-text-xs)] text-[var(--app-danger-text)]">
                                        {item.errorMessage}
                                    </div>
                                ) : null}
                            </div>

                            <div className="flex flex-wrap items-center gap-1.5 shrink-0">
                                {item.status === 'downloading' ? (
                                    <Button
                                        size="sm"
                                        variant="secondary"
                                        leftIcon={<Pause className="w-3.5 h-3.5" />}
                                        onClick={() => void runAction(() => downloadPause(item.id))}
                                    >
                                        {t('DOWNLOADS.PAUSE')}
                                    </Button>
                                ) : null}

                                {item.status === 'paused' ? (
                                    <Button
                                        size="sm"
                                        variant="primary"
                                        leftIcon={<Play className="w-3.5 h-3.5" />}
                                        onClick={() => void runAction(() => downloadResume(item.id))}
                                    >
                                        {t('DOWNLOADS.RESUME')}
                                    </Button>
                                ) : null}

                                {item.status === 'failed' || item.status === 'canceled' ? (
                                    <Button
                                        size="sm"
                                        variant="primary"
                                        leftIcon={<RotateCcw className="w-3.5 h-3.5" />}
                                        onClick={() => void runAction(() => downloadRetry(item.id))}
                                    >
                                        {t('DOWNLOADS.RETRY')}
                                    </Button>
                                ) : null}

                                {mode === 'attention' ? (
                                    <Button
                                        size="sm"
                                        variant="secondary"
                                        leftIcon={<RefreshCw className="w-3.5 h-3.5" />}
                                        onClick={() =>
                                            void runAction(() =>
                                                downloadRedownloadMissing(item.id)
                                            )
                                        }
                                    >
                                        Redownload Missing
                                    </Button>
                                ) : null}

                                {item.status === 'queued' || item.status === 'downloading' ? (
                                    <Button
                                        size="sm"
                                        variant="ghost"
                                        leftIcon={<X className="w-3.5 h-3.5" />}
                                        onClick={() => void runAction(() => downloadCancel(item.id))}
                                    >
                                        {t('DOWNLOADS.CANCEL')}
                                    </Button>
                                ) : null}

                                <Button
                                    size="sm"
                                    variant="ghost"
                                    leftIcon={
                                        <Trash2 className="w-3.5 h-3.5 text-[var(--app-danger-text)]" />
                                    }
                                    onClick={() =>
                                        void runAction(() => downloadRemove(item.id, false))
                                    }
                                >
                                    {t('DOWNLOADS.REMOVE')}
                                </Button>
                            </div>
                        </div>

                        {pct !== null ? (
                            <div
                                className="h-1.5 w-full rounded-[var(--app-radius-full)] bg-[var(--app-content-bg)] overflow-hidden"
                                aria-hidden="true"
                            >
                                <div
                                    className="h-full bg-[var(--app-progress-color)] transition-all"
                                    style={{ width: `${pct}%` }}
                                />
                            </div>
                        ) : null}
                    </div>
                );
            })}
        </div>
    );
}
