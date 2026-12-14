import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { dvrSchedule } from '../../ipc/tauriBridge';
import { useSourcesStore, useToastStore } from '../../state';
import type {
    DvrScheduleParams,
    DvrSource,
    DvrStreamFormat,
    RecordingItem,
    RecordingSourceType,
} from '../../types';

export interface ScheduleDvrFormProps {
    onRefresh: () => void;
    onScheduledCreated?: (item: RecordingItem) => void;
}

function defaultWindowInputs(): { start: string; stop: string } {
    const now = Date.now();
    const startDate = new Date(now + 10 * 60_000);
    const stopDate = new Date(now + 70 * 60_000);
    const toLocalInput = (d: Date) => {
        const pad = (n: number) => String(n).padStart(2, '0');
        return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(
            d.getHours()
        )}:${pad(d.getMinutes())}`;
    };
    return { start: toLocalInput(startDate), stop: toLocalInput(stopDate) };
}

export function ScheduleDvrForm({
    onRefresh,
    onScheduledCreated,
}: ScheduleDvrFormProps) {
    const { t } = useTranslation();
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const pushToast = useToastStore((s) => s.pushToast);

    const defaults = defaultWindowInputs();
    const [sourceType, setSourceType] = useState<RecordingSourceType>('m3u');
    const [playlistId, setPlaylistId] = useState<string>(
        activePlaylistId ?? playlists[0]?._id ?? ''
    );
    const [channelName, setChannelName] = useState('');
    const [programTitle, setProgramTitle] = useState('');
    const [streamUrl, setStreamUrl] = useState('');
    const [xtreamId, setXtreamId] = useState('');
    const [stalkerCmd, setStalkerCmd] = useState('');
    const [streamFormat, setStreamFormat] = useState<DvrStreamFormat>('auto');
    const [scheduledStart, setScheduledStart] = useState(defaults.start);
    const [scheduledStop, setScheduledStop] = useState(defaults.stop);
    const [submitting, setSubmitting] = useState(false);

    const handleSubmit = async (e: React.FormEvent) => {
        e.preventDefault();
        const trimmedName = channelName.trim();
        if (!trimmedName) {
            return;
        }
        const startDate = new Date(scheduledStart);
        const stopDate = new Date(scheduledStop);
        if (
            Number.isNaN(startDate.getTime()) ||
            Number.isNaN(stopDate.getTime()) ||
            stopDate.getTime() <= startDate.getTime()
        ) {
            pushToast({
                message: t('RECORDINGS.ERRORS.DVR_SCHEDULE_INVALID_RANGE'),
                variant: 'warning',
            });
            return;
        }

        let source: DvrSource;
        if (sourceType === 'xtream') {
            const parsedId = Number.parseInt(xtreamId, 10);
            if (!Number.isFinite(parsedId) || parsedId <= 0) {
                pushToast({
                    message: 'Enter a valid Xtream stream ID.',
                    variant: 'warning',
                });
                return;
            }
            source = {
                sourceType: 'xtream',
                playlistId: playlistId || 'default',
                xtreamId: parsedId,
                streamFormat,
            };
        } else if (sourceType === 'stalker') {
            if (!stalkerCmd.trim()) {
                return;
            }
            source = {
                sourceType: 'stalker',
                playlistId: playlistId || 'default',
                cmd: stalkerCmd.trim(),
            };
        } else {
            if (!streamUrl.trim()) {
                return;
            }
            source = {
                sourceType: 'm3u',
                playlistId: playlistId || 'default',
                streamUrl: streamUrl.trim(),
            };
        }

        const params: DvrScheduleParams = {
            source,
            scheduledStart: startDate.toISOString(),
            scheduledStop: stopDate.toISOString(),
            channelName: trimmedName,
            playlistId: playlistId || undefined,
            sourceType,
            programTitle: programTitle.trim() || undefined,
        };

        setSubmitting(true);
        try {
            const created = await dvrSchedule(params);
            onScheduledCreated?.(created);
            onRefresh();
            setChannelName('');
            setProgramTitle('');
            setStreamUrl('');
            setXtreamId('');
            setStalkerCmd('');
            pushToast({ message: 'DVR recording scheduled.', variant: 'success' });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setSubmitting(false);
        }
    };

    return (
        <form
            onSubmit={(e) => void handleSubmit(e)}
            aria-label={t('RECORDINGS.SCHEDULE')}
            className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-4 flex flex-col gap-3"
        >
            <h2 className="m-0 text-[length:var(--app-text-lg)] font-semibold text-[var(--app-heading-color)]">
                {t('RECORDINGS.SCHEDULE')}
            </h2>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>Channel name</span>
                    <input
                        type="text"
                        required
                        value={channelName}
                        onChange={(e) => setChannelName(e.target.value)}
                        placeholder="News HD"
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    />
                </label>

                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>Source type</span>
                    <select
                        value={sourceType}
                        onChange={(e) =>
                            setSourceType(e.target.value as RecordingSourceType)
                        }
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    >
                        <option value="m3u">M3U / Direct URL</option>
                        <option value="xtream">Xtream</option>
                        <option value="stalker">Stalker</option>
                    </select>
                </label>

                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>Stream format</span>
                    <select
                        value={streamFormat}
                        onChange={(e) =>
                            setStreamFormat(e.target.value as DvrStreamFormat)
                        }
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    >
                        <option value="auto">Auto</option>
                        <option value="m3u8">HLS (.m3u8)</option>
                        <option value="ts">MPEG-TS (.ts)</option>
                    </select>
                </label>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                {sourceType === 'm3u' ? (
                    <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] md:col-span-2">
                        <span>Stream URL</span>
                        <input
                            type="url"
                            required
                            value={streamUrl}
                            onChange={(e) => setStreamUrl(e.target.value)}
                            placeholder="http://127.0.0.1:8080/live/stream.m3u8"
                            className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                        />
                    </label>
                ) : sourceType === 'xtream' ? (
                    <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] md:col-span-2">
                        <span>Xtream stream ID</span>
                        <input
                            type="number"
                            min={1}
                            required
                            value={xtreamId}
                            onChange={(e) => setXtreamId(e.target.value)}
                            placeholder="1001"
                            className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                        />
                    </label>
                ) : (
                    <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] md:col-span-2">
                        <span>Stalker command</span>
                        <input
                            type="text"
                            required
                            value={stalkerCmd}
                            onChange={(e) => setStalkerCmd(e.target.value)}
                            placeholder="ffmpeg http://127.0.0.1/ch/1"
                            className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                        />
                    </label>
                )}

                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>Source playlist</span>
                    <select
                        value={playlistId}
                        onChange={(e) => setPlaylistId(e.target.value)}
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    >
                        <option value="">Default</option>
                        {playlists.map((p) => (
                            <option key={p._id} value={p._id}>
                                {p.title}
                            </option>
                        ))}
                    </select>
                </label>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-3 items-end">
                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>Start time</span>
                    <input
                        type="datetime-local"
                        required
                        value={scheduledStart}
                        onChange={(e) => setScheduledStart(e.target.value)}
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    />
                </label>

                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>Stop time</span>
                    <input
                        type="datetime-local"
                        required
                        value={scheduledStop}
                        onChange={(e) => setScheduledStop(e.target.value)}
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    />
                </label>

                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>Programme title (optional)</span>
                    <input
                        type="text"
                        value={programTitle}
                        onChange={(e) => setProgramTitle(e.target.value)}
                        placeholder="Evening Bulletin"
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    />
                </label>
            </div>

            <div className="flex justify-end pt-1">
                <Button type="submit" variant="primary" loading={submitting}>
                    {t('RECORDINGS.SCHEDULE')}
                </Button>
            </div>
        </form>
    );
}
