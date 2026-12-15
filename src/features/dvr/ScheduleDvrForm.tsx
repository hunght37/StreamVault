import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { dvrSchedule } from '../../ipc/tauriBridge';
import { useSourcesStore, useToastStore } from '../../state';
import type { DvrScheduleParams, DvrSource, DvrStreamFormat, RecordingItem, RecordingSourceType } from '../../types';
import {
    extractM3uChannelsFromPlaylist,
    isM3uPlaylist,
    loadPlaylistLiveChannels,
    type LiveChannelItem,
} from '../live/types';

let pendingPrefillChannel: LiveChannelItem | null = null;
const prefillListeners = new Set<(ch: LiveChannelItem) => void>();

export function requestDvrSchedulePrefill(channel: LiveChannelItem): void {
    pendingPrefillChannel = channel;
    for (const listener of prefillListeners) listener(channel);
}

export interface ScheduleDvrFormProps {
    onRefresh: () => void;
    onScheduledCreated?: (item: RecordingItem) => void;
    prefillChannel?: LiveChannelItem | null;
}

const INPUT_CLS =
    'h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]';
const LABEL_CLS = 'flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]';

function defaultWindowInputs(): { start: string; stop: string } {
    const now = Date.now();
    const toLocal = (d: Date) => {
        const pad = (n: number) => String(n).padStart(2, '0');
        return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
    };
    return { start: toLocal(new Date(now + 10 * 60_000)), stop: toLocal(new Date(now + 70 * 60_000)) };
}

export function ScheduleDvrForm({ onRefresh, onScheduledCreated, prefillChannel }: ScheduleDvrFormProps) {
    const { t } = useTranslation();
    const tRef = useRef(t);
    tRef.current = t;
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const pushToast = useToastStore((s) => s.pushToast);

    const defaults = defaultWindowInputs();
    const [sourceType, setSourceType] = useState<RecordingSourceType>('m3u');
    const [playlistId, setPlaylistId] = useState<string>(activePlaylistId ?? playlists[0]?._id ?? '');
    const [channelName, setChannelName] = useState('');
    const [programTitle, setProgramTitle] = useState('');
    const [streamUrl, setStreamUrl] = useState('');
    const [xtreamId, setXtreamId] = useState('');
    const [stalkerCmd, setStalkerCmd] = useState('');
    const [streamFormat, setStreamFormat] = useState<DvrStreamFormat>('auto');
    const [scheduledStart, setScheduledStart] = useState(defaults.start);
    const [scheduledStop, setScheduledStop] = useState(defaults.stop);
    const [submitting, setSubmitting] = useState(false);
    const [quickChannels, setQuickChannels] = useState<LiveChannelItem[]>([]);
    const [selectedQuickId, setSelectedQuickId] = useState('');
    const [matchedChannel, setMatchedChannel] = useState<LiveChannelItem | null>(null);

    const applyChannelPrefill = useCallback((ch: LiveChannelItem) => {
        setMatchedChannel(ch);
        setSelectedQuickId(ch.id);
        setChannelName(ch.name);
        setSourceType(ch.sourceType);
        setPlaylistId(ch.playlistId);
        if (ch.sourceType === 'xtream') {
            setXtreamId(ch.xtreamId ? String(ch.xtreamId) : '');
            setStreamUrl(ch.streamUrl);
            setStalkerCmd('');
        } else if (ch.sourceType === 'stalker') {
            setStalkerCmd(ch.streamUrl || String(ch.xtreamId ?? ch.id));
            setStreamUrl('');
            setXtreamId('');
        } else {
            setStreamUrl(ch.streamUrl);
            setXtreamId('');
            setStalkerCmd('');
        }
    }, []);

    useEffect(() => {
        if (prefillChannel) applyChannelPrefill(prefillChannel);
    }, [prefillChannel, applyChannelPrefill]);

    useEffect(() => {
        if (pendingPrefillChannel) {
            const next = pendingPrefillChannel;
            pendingPrefillChannel = null;
            applyChannelPrefill(next);
        }
        const listener = (ch: LiveChannelItem) => {
            pendingPrefillChannel = null;
            applyChannelPrefill(ch);
        };
        prefillListeners.add(listener);
        return () => {
            prefillListeners.delete(listener);
        };
    }, [applyChannelPrefill]);

    useEffect(() => {
        if (!playlistId && playlists.length > 0) {
            setPlaylistId(activePlaylistId ?? playlists[0]?._id ?? '');
        }
    }, [playlistId, playlists, activePlaylistId]);

    const selectedPlaylist = useMemo(() => playlists.find((p) => p._id === playlistId) ?? null, [playlists, playlistId]);
    const selectedItems = selectedPlaylist?.items;
    const selectedCount = selectedPlaylist?.count;

    useEffect(() => {
        if (!selectedPlaylist) {
            setQuickChannels([]);
            return;
        }
        if (isM3uPlaylist(selectedPlaylist) && Array.isArray(selectedPlaylist.items)) {
            setQuickChannels(extractM3uChannelsFromPlaylist(selectedPlaylist));
            return;
        }
        let cancelled = false;
        void loadPlaylistLiveChannels(selectedPlaylist, tRef.current('EPG.LIVE_STREAM'))
            .then((res) => {
                if (!cancelled) setQuickChannels(res.channels.slice(0, 250));
            })
            .catch(() => {
                if (!cancelled) setQuickChannels([]);
            });
        return () => {
            cancelled = true;
        };
    }, [selectedPlaylist?._id, selectedItems, selectedCount, selectedPlaylist]);

    const handleSubmit = async (e: React.FormEvent) => {
        e.preventDefault();
        const trimmedName = channelName.trim();
        if (!trimmedName) return;
        const startDate = new Date(scheduledStart);
        const stopDate = new Date(scheduledStop);
        if (Number.isNaN(startDate.getTime()) || Number.isNaN(stopDate.getTime()) || stopDate.getTime() <= startDate.getTime()) {
            pushToast({ message: t('RECORDINGS.ERRORS.DVR_SCHEDULE_INVALID_RANGE'), variant: 'warning' });
            return;
        }
        let source: DvrSource;
        if (sourceType === 'xtream') {
            const parsedId = Number.parseInt(xtreamId, 10);
            if (!Number.isFinite(parsedId) || parsedId <= 0) {
                pushToast({ message: 'Enter a valid Xtream stream ID.', variant: 'warning' });
                return;
            }
            source = { sourceType: 'xtream', playlistId: playlistId || 'default', xtreamId: parsedId, streamFormat };
        } else if (sourceType === 'stalker') {
            if (!stalkerCmd.trim()) return;
            source = { sourceType: 'stalker', playlistId: playlistId || 'default', cmd: stalkerCmd.trim() };
        } else {
            if (!streamUrl.trim()) return;
            source = { sourceType: 'm3u', playlistId: playlistId || 'default', streamUrl: streamUrl.trim() };
        }
        const useMeta = matchedChannel && matchedChannel.name === trimmedName;
        const params: DvrScheduleParams = {
            source,
            scheduledStart: startDate.toISOString(),
            scheduledStop: stopDate.toISOString(),
            channelName: trimmedName,
            playlistId: playlistId || undefined,
            sourceType,
            programTitle: programTitle.trim() || undefined,
            channelLogoUrl: useMeta ? matchedChannel.logoUrl : undefined,
            epgChannelId: useMeta ? matchedChannel.epgChannelId : undefined,
            sourceItemKey: useMeta ? matchedChannel.id : undefined,
            requestHeaders: useMeta ? matchedChannel.headers : undefined,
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
            setSelectedQuickId('');
            setMatchedChannel(null);
            pushToast({ message: 'DVR recording scheduled.', variant: 'success' });
        } catch (err) {
            pushToast({ message: err instanceof Error ? err.message : String(err), variant: 'danger' });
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

            {quickChannels.length > 0 ? (
                <label className={LABEL_CLS}>
                    <span>{t('RECORDINGS.QUICK_SELECT_CHANNEL')}</span>
                    <select
                        value={selectedQuickId}
                        onChange={(e) => {
                            const ch = quickChannels.find((c) => c.id === e.target.value);
                            if (ch) applyChannelPrefill(ch);
                        }}
                        className={INPUT_CLS}
                    >
                        <option value="">{t('RECORDINGS.QUICK_SELECT_PLACEHOLDER')}</option>
                        {quickChannels.slice(0, 250).map((ch) => (
                            <option key={ch.id} value={ch.id}>{ch.channelNumber}. {ch.name}</option>
                        ))}
                    </select>
                </label>
            ) : null}

            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                <label className={LABEL_CLS}>
                    <span>Channel name</span>
                    <input type="text" required value={channelName} onChange={(e) => setChannelName(e.target.value)} placeholder="News HD" className={INPUT_CLS} />
                </label>
                <label className={LABEL_CLS}>
                    <span>Source type</span>
                    <select value={sourceType} onChange={(e) => setSourceType(e.target.value as RecordingSourceType)} className={INPUT_CLS}>
                        <option value="m3u">M3U / Direct URL</option>
                        <option value="xtream">Xtream</option>
                        <option value="stalker">Stalker</option>
                    </select>
                </label>
                <label className={LABEL_CLS}>
                    <span>Stream format</span>
                    <select value={streamFormat} onChange={(e) => setStreamFormat(e.target.value as DvrStreamFormat)} className={INPUT_CLS}>
                        <option value="auto">Auto</option>
                        <option value="m3u8">HLS (.m3u8)</option>
                        <option value="ts">MPEG-TS (.ts)</option>
                    </select>
                </label>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                {sourceType === 'm3u' ? (
                    <label className={`${LABEL_CLS} md:col-span-2`}>
                        <span>Stream URL</span>
                        <input type="url" required value={streamUrl} onChange={(e) => setStreamUrl(e.target.value)} placeholder="http://127.0.0.1:8080/live/stream.m3u8" className={INPUT_CLS} />
                    </label>
                ) : sourceType === 'xtream' ? (
                    <label className={`${LABEL_CLS} md:col-span-2`}>
                        <span>Xtream stream ID</span>
                        <input type="number" min={1} required value={xtreamId} onChange={(e) => setXtreamId(e.target.value)} placeholder="1001" className={INPUT_CLS} />
                    </label>
                ) : (
                    <label className={`${LABEL_CLS} md:col-span-2`}>
                        <span>Stalker command</span>
                        <input type="text" required value={stalkerCmd} onChange={(e) => setStalkerCmd(e.target.value)} placeholder="ffmpeg http://127.0.0.1/ch/1" className={INPUT_CLS} />
                    </label>
                )}
                <label className={LABEL_CLS}>
                    <span>Source playlist</span>
                    <select value={playlistId} onChange={(e) => setPlaylistId(e.target.value)} className={INPUT_CLS}>
                        <option value="">Default</option>
                        {playlists.map((p) => <option key={p._id} value={p._id}>{p.title}</option>)}
                    </select>
                </label>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-3 items-end">
                <label className={LABEL_CLS}>
                    <span>Start time</span>
                    <input type="datetime-local" required value={scheduledStart} onChange={(e) => setScheduledStart(e.target.value)} className={INPUT_CLS} />
                </label>
                <label className={LABEL_CLS}>
                    <span>Stop time</span>
                    <input type="datetime-local" required value={scheduledStop} onChange={(e) => setScheduledStop(e.target.value)} className={INPUT_CLS} />
                </label>
                <label className={LABEL_CLS}>
                    <span>Programme title (optional)</span>
                    <input type="text" value={programTitle} onChange={(e) => setProgramTitle(e.target.value)} placeholder="Evening Bulletin" className={INPUT_CLS} />
                </label>
            </div>

            <div className="flex justify-end pt-1">
                <Button type="submit" variant="primary" loading={submitting}>{t('RECORDINGS.SCHEDULE')}</Button>
            </div>
        </form>
    );
}
