import { FolderOpen, Play, Radio, Square, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import {
    downloadRevealFile,
    dvrDeleteRecording,
    dvrStop,
} from '../../ipc/tauriBridge';
import { usePlayerStore, useToastStore } from '../../state';
import type { RecordingItem, RecordingStatus } from '../../types';
import { formatBytes } from '../downloads/DownloadLibraryGrid';

export interface RecordingsListProps {
    recordings: RecordingItem[];
    onRefresh: () => void;
}

const STATUS_KEY: Record<RecordingStatus, string> = {
    scheduled: 'RECORDINGS.STATUS.SCHEDULED',
    recording: 'RECORDINGS.STATUS.RECORDING',
    completed: 'RECORDINGS.STATUS.COMPLETED',
    interrupted: 'RECORDINGS.STATUS.INTERRUPTED',
    failed: 'RECORDINGS.STATUS.FAILED',
};

export function RecordingsList({ recordings, onRefresh }: RecordingsListProps) {
    const { t } = useTranslation();
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const pushToast = useToastStore((s) => s.pushToast);

    if (recordings.length === 0) {
        return (
            <StateView
                kind="empty"
                icon={<Radio className="w-5 h-5" />}
                title={t('RECORDINGS.EMPTY')}
                description={t('RECORDINGS.EMPTY_HINT')}
            />
        );
    }

    const handleStop = async (id: number) => {
        try {
            await dvrStop(id);
            onRefresh();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const handleDelete = async (id: number) => {
        try {
            await dvrDeleteRecording(id, false);
            onRefresh();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const handlePlay = (rec: RecordingItem) => {
        if (!rec.filePath) {
            pushToast({
                message: 'Recording file path is unavailable.',
                variant: 'warning',
            });
            return;
        }
        requestPlayback({
            streamUrl: rec.filePath,
            title: rec.programTitle
                ? `${rec.channelName} — ${rec.programTitle}`
                : rec.channelName,
            isLive: false,
            playlistId: rec.playlistId,
            contentType: 'recording',
            posterUrl: rec.channelLogoUrl,
        });
    };

    const handleReveal = async (filePath?: string) => {
        if (!filePath) {
            return;
        }
        try {
            await downloadRevealFile(filePath);
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'warning',
            });
        }
    };

    return (
        <div className="flex flex-col gap-2.5">
            {recordings.map((rec) => {
                const isLiveRec = rec.status === 'recording';
                const canPlay =
                    (rec.status === 'completed' || rec.status === 'interrupted') &&
                    Boolean(rec.filePath);

                return (
                    <div
                        key={rec.id}
                        className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-4 flex flex-wrap items-center justify-between gap-3"
                    >
                        <div className="min-w-0 flex-1">
                            <div className="flex items-center gap-2">
                                <h3 className="m-0 text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)] truncate">
                                    {rec.channelName}
                                </h3>
                                <span
                                    className={[
                                        'px-2 py-0.5 rounded-[var(--app-radius-full)] text-[length:var(--app-text-2xs)] font-semibold',
                                        isLiveRec
                                            ? 'bg-[var(--app-danger-surface)] text-[var(--app-status-live)]'
                                            : 'bg-[var(--app-neutral-tag-surface)] text-[var(--app-muted-color)]',
                                    ].join(' ')}
                                >
                                    {t(STATUS_KEY[rec.status])}
                                </span>
                            </div>

                            {rec.programTitle ? (
                                <div className="mt-0.5 text-[length:var(--app-text-sm)] text-[var(--app-body-color)] truncate">
                                    {rec.programTitle}
                                </div>
                            ) : null}

                            <div className="mt-1 sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                                {formatBytes(rec.fileSizeBytes)}
                                {rec.startedAt ? ` · ${rec.startedAt}` : ''}
                            </div>

                            {rec.errorMessage ? (
                                <div className="mt-1 text-[length:var(--app-text-xs)] text-[var(--app-danger-text)]">
                                    {rec.errorMessage}
                                </div>
                            ) : null}
                        </div>

                        <div className="flex flex-wrap items-center gap-1.5 shrink-0">
                            {isLiveRec ? (
                                <Button
                                    size="sm"
                                    variant="danger"
                                    leftIcon={<Square className="w-3.5 h-3.5" />}
                                    onClick={() => void handleStop(rec.id)}
                                >
                                    {t('RECORDINGS.STOP')}
                                </Button>
                            ) : null}

                            {canPlay ? (
                                <Button
                                    size="sm"
                                    variant="primary"
                                    leftIcon={<Play className="w-3.5 h-3.5" />}
                                    onClick={() => handlePlay(rec)}
                                >
                                    Play
                                </Button>
                            ) : null}

                            {rec.filePath ? (
                                <Button
                                    size="icon"
                                    variant="ghost"
                                    aria-label={`Show ${rec.channelName} in Explorer`}
                                    onClick={() => void handleReveal(rec.filePath)}
                                >
                                    <FolderOpen className="w-4 h-4" />
                                </Button>
                            ) : null}

                            {!isLiveRec ? (
                                <Button
                                    size="sm"
                                    variant="ghost"
                                    leftIcon={
                                        <Trash2 className="w-3.5 h-3.5 text-[var(--app-danger-text)]" />
                                    }
                                    onClick={() => void handleDelete(rec.id)}
                                >
                                    {t('RECORDINGS.DELETE')}
                                </Button>
                            ) : null}
                        </div>
                    </div>
                );
            })}
        </div>
    );
}
