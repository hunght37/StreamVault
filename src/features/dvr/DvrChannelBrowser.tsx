import { CalendarClock, Plus, Radio, Square, Tv } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { useDvrStore, useSourcesStore, useToastStore } from '../../state';
import type { Playlist } from '../../types';
import { foldSearchText } from '../../utils';
import { findActiveRecording, toggleChannelRecording } from '../live/liveRecordingHelper';
import {
    extractM3uChannelsFromPlaylist,
    isM3uPlaylist,
    loadPlaylistLiveChannels,
    type LiveChannelItem,
} from '../live/types';
import { AddSourceDialog } from '../sources/AddSourceDialog';

export interface DvrChannelBrowserProps {
    onScheduleChannel: (channel: LiveChannelItem) => void;
    onChannelsLoaded?: (channels: LiveChannelItem[], playlist: Playlist | null) => void;
}

const MAX_VISIBLE_ROWS = 200;
const CONTROL_CLS =
    'h-8 px-2.5 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-xs)] text-[var(--app-heading-color)]';

export function DvrChannelBrowser({ onScheduleChannel, onChannelsLoaded }: DvrChannelBrowserProps) {
    const { t } = useTranslation();
    const tRef = useRef(t);
    tRef.current = t;
    const onChannelsLoadedRef = useRef(onChannelsLoaded);
    onChannelsLoadedRef.current = onChannelsLoaded;

    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const recordings = useDvrStore((s) => s.recordings);
    const upsertRecordingLocal = useDvrStore((s) => s.upsertRecordingLocal);
    const pushToast = useToastStore((s) => s.pushToast);

    const [selectedPlaylistId, setSelectedPlaylistId] = useState('');
    const [hydratedPlaylist, setHydratedPlaylist] = useState<Playlist | null>(null);
    const [channels, setChannels] = useState<LiveChannelItem[]>([]);
    const [loading, setLoading] = useState(false);
    const [search, setSearch] = useState('');
    const [selectedGroup, setSelectedGroup] = useState('');
    const [addM3uOpen, setAddM3uOpen] = useState(false);

    const defaultPlaylist = useMemo(
        () => playlists.find((p) => p._id === activePlaylistId) ?? playlists.find(isM3uPlaylist) ?? playlists[0] ?? null,
        [playlists, activePlaylistId]
    );
    const selectedPlaylist = useMemo(
        () => playlists.find((p) => p._id === selectedPlaylistId) ?? defaultPlaylist,
        [playlists, selectedPlaylistId, defaultPlaylist]
    );

    const selectedId = selectedPlaylist?._id ?? '';
    const selectedItems = selectedPlaylist?.items;
    const selectedCount = selectedPlaylist?.count;

    useEffect(() => {
        if (!selectedPlaylist) {
            setHydratedPlaylist(null);
            setChannels([]);
            setSelectedGroup('');
            onChannelsLoadedRef.current?.([], null);
            return;
        }
        if (isM3uPlaylist(selectedPlaylist) && Array.isArray(selectedPlaylist.items)) {
            const extracted = extractM3uChannelsFromPlaylist(selectedPlaylist);
            setHydratedPlaylist(selectedPlaylist);
            setChannels(extracted);
            setSelectedGroup('');
            onChannelsLoadedRef.current?.(extracted, selectedPlaylist);
            return;
        }
        let cancelled = false;
        setLoading(true);
        void loadPlaylistLiveChannels(selectedPlaylist, tRef.current('EPG.LIVE_STREAM'))
            .then((res) => {
                if (cancelled) return;
                setHydratedPlaylist(res.playlist);
                setChannels(res.channels);
                setSelectedGroup('');
                onChannelsLoadedRef.current?.(res.channels, res.playlist);
            })
            .catch(() => {
                if (!cancelled) {
                    setHydratedPlaylist(selectedPlaylist);
                    setChannels([]);
                    onChannelsLoadedRef.current?.([], selectedPlaylist);
                }
            })
            .finally(() => {
                if (!cancelled) setLoading(false);
            });
        return () => {
            cancelled = true;
        };
    }, [selectedId, selectedItems, selectedCount, selectedPlaylist]);

    const groups = useMemo(() => Array.from(new Set(channels.map((ch) => ch.groupTitle).filter(Boolean))), [channels]);

    const filteredChannels = useMemo(() => {
        const needle = foldSearchText(search.trim());
        return channels.filter((ch) => {
            if (selectedGroup && ch.groupTitle !== selectedGroup) return false;
            return !needle || foldSearchText(ch.name).includes(needle);
        });
    }, [channels, selectedGroup, search]);

    const visibleChannels = useMemo(() => filteredChannels.slice(0, MAX_VISIBLE_ROWS), [filteredChannels]);
    const recordPlaylist = hydratedPlaylist ?? selectedPlaylist;

    return (
        <section
            data-testid="dvr-channel-browser"
            aria-label={t('RECORDINGS.CHANNEL_BROWSER_TITLE')}
            className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-4 flex flex-col gap-3"
        >
            <div className="flex flex-wrap items-center justify-between gap-2.5">
                <h2 className="m-0 text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)]">
                    {t('RECORDINGS.CHANNEL_BROWSER_TITLE')}
                </h2>
                <div className="flex flex-wrap items-center gap-2">
                    {playlists.length > 0 ? (
                        <select
                            aria-label={t('HOME.PLAYLISTS.SELECT_PLAYLIST')}
                            value={selectedId}
                            onChange={(e) => setSelectedPlaylistId(e.target.value)}
                            className={CONTROL_CLS}
                        >
                            {playlists.map((p) => (
                                <option key={p._id} value={p._id}>{p.title}</option>
                            ))}
                        </select>
                    ) : null}
                    <Button size="sm" variant="secondary" leftIcon={<Plus className="w-3.5 h-3.5" />} onClick={() => setAddM3uOpen(true)}>
                        {t('RECORDINGS.ADD_M3U')}
                    </Button>
                </div>
            </div>

            {playlists.length === 0 ? (
                <div className="py-2 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                    {t('RECORDINGS.CHANNEL_BROWSER_EMPTY')}
                </div>
            ) : (
                <>
                    <div className="flex flex-wrap items-center gap-2">
                        <input
                            type="search"
                            value={search}
                            onChange={(e) => setSearch(e.target.value)}
                            placeholder={t('EPG.GUIDE.FILTER_CHANNELS')}
                            aria-label={t('EPG.GUIDE.FILTER_CHANNELS')}
                            className={`flex-1 min-w-[180px] ${CONTROL_CLS}`}
                        />
                        {groups.length > 1 ? (
                            <select
                                aria-label={t('CHANNELS.GROUPS')}
                                value={selectedGroup}
                                onChange={(e) => setSelectedGroup(e.target.value)}
                                className={CONTROL_CLS}
                            >
                                <option value="">{t('CHANNELS.ALL_CHANNELS')}</option>
                                {groups.map((g) => <option key={g} value={g}>{g}</option>)}
                            </select>
                        ) : null}
                    </div>

                    {loading ? (
                        <div className="py-4 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">{t('LOADING')}</div>
                    ) : visibleChannels.length === 0 ? (
                        <div className="py-3 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">{t('CHANNELS.NO_CHANNELS_FOUND')}</div>
                    ) : (
                        <div className="max-h-72 overflow-y-auto flex flex-col divide-y divide-[var(--app-line-subtle)]">
                            {visibleChannels.map((ch) => {
                                const isRecording = Boolean(
                                    findActiveRecording(recordings, { sourceItemKey: ch.id, channelName: ch.name, streamUrl: ch.streamUrl })
                                );
                                return (
                                    <div key={ch.id} className="flex items-center justify-between gap-2.5 py-2 px-1">
                                        <div className="flex items-center gap-2.5 min-w-0 flex-1">
                                            <div className="w-8 h-8 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-subtle)] flex items-center justify-center overflow-hidden shrink-0">
                                                {ch.logoUrl ? <img src={ch.logoUrl} alt="" className="w-full h-full object-contain" /> : <Tv className="w-4 h-4 text-[var(--app-muted-color)]" />}
                                            </div>
                                            <span className="sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] w-8 shrink-0">{ch.channelNumber}</span>
                                            <div className="min-w-0 flex-1">
                                                <div className="text-[length:var(--app-text-sm)] font-medium text-[var(--app-heading-color)] truncate">{ch.name}</div>
                                                <div className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)] truncate">{ch.groupTitle}</div>
                                            </div>
                                        </div>
                                        <div className="flex items-center gap-1.5 shrink-0">
                                            <Button
                                                size="sm"
                                                variant={isRecording ? 'danger' : 'secondary'}
                                                leftIcon={isRecording ? <Square className="w-3.5 h-3.5" /> : <Radio className="w-3.5 h-3.5" />}
                                                aria-label={isRecording ? t('RECORDINGS.STOP_CHANNEL_ARIA', { name: ch.name }) : t('RECORDINGS.RECORD_CHANNEL_ARIA', { name: ch.name })}
                                                onClick={() => void toggleChannelRecording({ channel: ch, playlist: recordPlaylist, recordings, upsertRecordingLocal, pushToast, t })}
                                            >
                                                {isRecording ? t('RECORDINGS.STOP_SHORT') : t('EMBEDDED_MPV.PLAYER.RECORD')}
                                            </Button>
                                            <Button
                                                size="sm"
                                                variant="ghost"
                                                leftIcon={<CalendarClock className="w-3.5 h-3.5" />}
                                                aria-label={t('RECORDINGS.SCHEDULE_CHANNEL_ARIA', { name: ch.name })}
                                                onClick={() => onScheduleChannel(ch)}
                                            >
                                                {t('RECORDINGS.SCHEDULE_SHORT')}
                                            </Button>
                                        </div>
                                    </div>
                                );
                            })}
                        </div>
                    )}

                    {filteredChannels.length > MAX_VISIBLE_ROWS ? (
                        <div className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                            {t('RECORDINGS.SHOWING_LIMITED', { shown: MAX_VISIBLE_ROWS, total: filteredChannels.length })}
                        </div>
                    ) : null}
                </>
            )}

            <AddSourceDialog open={addM3uOpen} initialTab="m3u" onClose={() => setAddM3uOpen(false)} onAdded={(pl) => setSelectedPlaylistId(pl._id)} />
        </section>
    );
}
