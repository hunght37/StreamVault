import { Link2, RefreshCw } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, SegmentedControl, StateView } from '../../components/ui';
import {
    cancelDbOperation,
    getEpgPrograms,
    importXmltv,
    onDbOperationProgress,
} from '../../ipc/tauriBridge';
import {
    useParentalStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { EpgProgram, EpgViewMode } from '../../types';
import {
    buildChannelKey,
    extractM3uChannelsFromPlaylist,
    isM3uPlaylist,
    loadPlaylistLiveChannels,
    type LiveChannelItem,
} from '../live/types';
import { EpgListView } from './EpgListView';
import { EpgMappingDialog } from './EpgMappingDialog';
import { EpgTimeline } from './EpgTimeline';
import { clampEpgOffsetMinutes } from './epgUtils';
import { ProgramDetailDialog } from './ProgramDetailDialog';

export interface EpgPageProps {
    channels?: LiveChannelItem[];
    onPlayCatchup?: (
        catchupUrl: string,
        program: EpgProgram,
        channel: LiveChannelItem
    ) => void;
}

export function EpgPage({ channels: providedChannels, onPlayCatchup }: EpgPageProps) {
    const { t } = useTranslation();
    const tRef = useRef(t);
    tRef.current = t;
    const settings = useSettingsStore((s) => s.settings);
    const saveSettings = useSettingsStore((s) => s.saveSettings);
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const parentalActive = useParentalStore((s) => s.status?.active ?? false);
    const pushToast = useToastStore((s) => s.pushToast);

    const [viewMode, setViewMode] = useState<EpgViewMode>(settings.epgViewMode);
    const [offsetMinutes, setOffsetMinutes] = useState<number>(
        clampEpgOffsetMinutes(settings.epgOffsetMinutes)
    );
    const [xmltvUrl, setXmltvUrl] = useState<string>(settings.epgUrl[0] ?? '');
    const [importingOpId, setImportingOpId] = useState<string | null>(null);
    const [importProgressText, setImportProgressText] = useState<string>('');
    const [channelFilter, setChannelFilter] = useState('');
    const [onlyWithEpg, setOnlyWithEpg] = useState(false);
    const [selectedChannel, setSelectedChannel] = useState<LiveChannelItem | null>(null);
    const [loadedChannels, setLoadedChannels] = useState<LiveChannelItem[]>([]);
    const [programsByChannel, setProgramsByChannel] = useState<
        Record<string, EpgProgram[]>
    >({});
    const fetchedKeysRef = useRef<{ token: number; keys: Set<string> }>({
        token: 0,
        keys: new Set(),
    });
    const [dayOffset, setDayOffset] = useState(0);
    const [anchorSecs, setAnchorSecs] = useState<number | undefined>(undefined);
    const [epgReloadToken, setEpgReloadToken] = useState(0);
    const [mappingTarget, setMappingTarget] = useState<LiveChannelItem | null>(null);
    const [detailState, setDetailState] = useState<{
        channel: LiveChannelItem;
        program: EpgProgram;
    } | null>(null);

    const activePlaylist = useMemo(
        () => playlists.find((p) => p._id === activePlaylistId) ?? playlists[0] ?? null,
        [playlists, activePlaylistId]
    );

    useEffect(() => {
        if (providedChannels) {
            return;
        }
        if (!activePlaylist) {
            setLoadedChannels([]);
            return;
        }
        if (isM3uPlaylist(activePlaylist) && Array.isArray(activePlaylist.items)) {
            setLoadedChannels(extractM3uChannelsFromPlaylist(activePlaylist));
            return;
        }
        let cancelled = false;
        void loadPlaylistLiveChannels(
            activePlaylist,
            tRef.current('EPG.LIVE_STREAM')
        )
            .then((res) => {
                if (!cancelled) {
                    setLoadedChannels(res.channels);
                }
            })
            .catch(() => {
                if (!cancelled) {
                    setLoadedChannels([]);
                }
            });
        return () => {
            cancelled = true;
        };
    }, [providedChannels, activePlaylist, parentalActive]);

    const channels = providedChannels ?? loadedChannels;

    const matchingChannels = useMemo(() => {
        const needle = channelFilter.trim().toLowerCase();
        if (!needle) {
            return channels;
        }
        return channels.filter((ch) => ch.name.toLowerCase().includes(needle));
    }, [channels, channelFilter]);

    const filteredChannels = useMemo(() => {
        if (!onlyWithEpg) {
            return matchingChannels;
        }
        return matchingChannels.filter((ch) => {
            const key = ch.epgChannelId || ch.name;
            return (programsByChannel[key]?.length ?? 0) > 0;
        });
    }, [matchingChannels, onlyWithEpg, programsByChannel]);

    useEffect(() => {
        if (
            filteredChannels.length > 0 &&
            (!selectedChannel ||
                !filteredChannels.some((c) => c.id === selectedChannel.id))
        ) {
            setSelectedChannel(filteredChannels[0]);
        } else if (filteredChannels.length === 0 && selectedChannel) {
            setSelectedChannel(null);
        }
    }, [selectedChannel, filteredChannels]);

    useEffect(() => {
        if (fetchedKeysRef.current.token !== epgReloadToken) {
            fetchedKeysRef.current = { token: epgReloadToken, keys: new Set() };
        }
        let cancelled = false;
        const uniqueKeys = Array.from(
            new Set(
                matchingChannels
                    .map((ch) => ch.epgChannelId || ch.name)
                    .filter((key) => Boolean(key) && !fetchedKeysRef.current.keys.has(key))
            )
        );
        if (uniqueKeys.length === 0) {
            return;
        }

        const BATCH_SIZE = 40;
        const loadBatches = async () => {
            for (let i = 0; i < uniqueKeys.length; i += BATCH_SIZE) {
                if (cancelled) {
                    return;
                }
                const batch = uniqueKeys.slice(i, i + BATCH_SIZE);
                const entries = await Promise.all(
                    batch.map(async (key) => {
                        const progs = await getEpgPrograms({
                            channelId: key,
                            limit: 200,
                        }).catch(() => []);
                        return [key, progs] as const;
                    })
                );
                if (cancelled) {
                    return;
                }
                for (const [k] of entries) {
                    fetchedKeysRef.current.keys.add(k);
                }
                setProgramsByChannel((prev) => {
                    let changed = false;
                    const next = { ...prev };
                    for (const [k, v] of entries) {
                        const existing = prev[k];
                        const same =
                            existing !== undefined &&
                            existing.length === v.length &&
                            existing.every(
                                (item, idx) =>
                                    item.start === v[idx].start &&
                                    item.stop === v[idx].stop &&
                                    item.title === v[idx].title
                            );
                        if (!same) {
                            next[k] = v;
                            changed = true;
                        }
                    }
                    return changed ? next : prev;
                });
            }
        };

        void loadBatches();
        return () => {
            cancelled = true;
        };
    }, [matchingChannels, epgReloadToken]);

    useEffect(() => {
        if (!importingOpId) {
            return;
        }
        let unlisten: (() => void) | undefined;
        void onDbOperationProgress((evt) => {
            if (evt.operationId === importingOpId) {
                setImportProgressText(`${evt.phase} (${evt.processed})`);
            }
        }).then((fn) => {
            unlisten = fn;
        });
        return () => {
            unlisten?.();
        };
    }, [importingOpId]);

    const handleOffsetChange = async (nextRaw: number) => {
        const clamped = clampEpgOffsetMinutes(nextRaw);
        setOffsetMinutes(clamped);
        await saveSettings({ ...settings, epgOffsetMinutes: clamped }).catch(() => undefined);
    };

    const handleImportXmltv = async () => {
        const trimmed = xmltvUrl.trim();
        if (!trimmed) {
            return;
        }
        const opId = `xmltv:${Date.now()}`;
        setImportingOpId(opId);
        setImportProgressText(t('LOADING'));
        try {
            const res = await importXmltv(trimmed, opId);
            setEpgReloadToken((n) => n + 1);
            pushToast({
                message: `${res.totalChannels} / ${res.totalPrograms}`,
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setImportingOpId(null);
            setImportProgressText('');
        }
    };

    const selectedKey = selectedChannel
        ? selectedChannel.epgChannelId || selectedChannel.name
        : '';

    return (
        <div className="h-full flex flex-col gap-4 px-6 py-5 min-h-0">
            <header className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-3">
                    <h1 className="m-0 text-[length:var(--app-text-2xl)] font-bold text-[var(--app-heading-color)]">
                        {t('EPG.GUIDE.TITLE')}
                    </h1>
                    <SegmentedControl
                        ariaLabel={t('SETTINGS.EPG_VIEW_MODE')}
                        value={viewMode}
                        onChange={(v) => {
                            setViewMode(v);
                            void saveSettings({ ...settings, epgViewMode: v }).catch(
                                () => undefined
                            );
                        }}
                        options={[
                            { value: 'timeline', label: t('SETTINGS.EPG_VIEW_MODE_TIMELINE') },
                            { value: 'list', label: t('SETTINGS.EPG_VIEW_MODE_LIST') },
                        ]}
                    />
                </div>

                <div className="flex flex-wrap items-center gap-2">
                    <label className="flex items-center gap-1.5 text-[length:var(--app-text-xs)] text-[var(--app-body-color)]">
                        <span>{t('SETTINGS.EPG_OFFSET_TITLE')}</span>
                        <input
                            type="number"
                            min={-720}
                            max={720}
                            step={15}
                            value={offsetMinutes}
                            aria-label={t('SETTINGS.EPG_OFFSET_TITLE')}
                            onChange={(e) => void handleOffsetChange(Number(e.target.value))}
                            className="w-20 h-8 px-2 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] sv-mono text-[length:var(--app-text-xs)] text-[var(--app-heading-color)]"
                        />
                        <span className="text-[var(--app-muted-color)]">
                            {t('SETTINGS.EPG_OFFSET_UNIT')}
                        </span>
                    </label>

                    {selectedChannel ? (
                        <Button
                            variant="secondary"
                            size="sm"
                            leftIcon={<Link2 className="w-3.5 h-3.5" />}
                            onClick={() => setMappingTarget(selectedChannel)}
                        >
                            {t('CHANNELS.MAP_EPG')}
                        </Button>
                    ) : null}
                </div>
            </header>

            <div className="flex flex-wrap items-center gap-2">
                <input
                    type="search"
                    value={channelFilter}
                    onChange={(e) => setChannelFilter(e.target.value)}
                    placeholder={t('EPG.GUIDE.FILTER_CHANNELS')}
                    aria-label={t('EPG.GUIDE.FILTER_CHANNELS')}
                    className="w-56 h-9 px-3 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                />

                <label className="inline-flex items-center gap-1.5 text-[length:var(--app-text-xs)] text-[var(--app-body-color)] cursor-pointer">
                    <input
                        type="checkbox"
                        checked={onlyWithEpg}
                        onChange={(e) => setOnlyWithEpg(e.target.checked)}
                        className="w-4 h-4 accent-[var(--app-selection-color)]"
                    />
                    <span>{t('EPG.GUIDE.ONLY_WITH_EPG')}</span>
                </label>

                <div className="flex-1 min-w-[220px] flex items-center gap-2">
                    <input
                        type="url"
                        value={xmltvUrl}
                        onChange={(e) => setXmltvUrl(e.target.value)}
                        placeholder="https://example.invalid/guide.xml"
                        aria-label={t('SETTINGS.EPG_SOURCES')}
                        className="flex-1 h-9 px-3 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    />
                    {importingOpId ? (
                        <Button
                            variant="danger"
                            size="sm"
                            onClick={() => void cancelDbOperation(importingOpId)}
                        >
                            {t('EPG.CANCEL_IMPORT')}
                        </Button>
                    ) : (
                        <Button
                            variant="secondary"
                            size="sm"
                            leftIcon={<RefreshCw className="w-3.5 h-3.5" />}
                            onClick={() => void handleImportXmltv()}
                        >
                            {t('EPG.IMPORT_PROGRESS')}
                        </Button>
                    )}
                </div>
            </div>

            {importProgressText ? (
                <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    {importProgressText}
                </div>
            ) : null}

            <div className="flex-1 min-h-0">
                {!settings.epgEnabled ? (
                    <StateView
                        kind="empty"
                        title={t('SETTINGS.EPG_ENABLED')}
                        description={t('SETTINGS.EPG_SUBTITLE')}
                    />
                ) : viewMode === 'timeline' ? (
                    <EpgTimeline
                        channels={filteredChannels}
                        programsByChannel={programsByChannel}
                        offsetMinutes={offsetMinutes}
                        anchorEpochSecs={anchorSecs}
                        selectedChannelId={selectedChannel?.id}
                        onSelectChannel={setSelectedChannel}
                        onSelectProgram={(ch, prog) =>
                            setDetailState({ channel: ch, program: prog })
                        }
                        onJumpNow={() =>
                            setAnchorSecs(Math.floor(Date.now() / 1000) - 1800)
                        }
                    />
                ) : (
                    <EpgListView
                        channel={selectedChannel}
                        programs={programsByChannel[selectedKey] ?? []}
                        offsetMinutes={offsetMinutes}
                        dayOffset={dayOffset}
                        onChangeDayOffset={setDayOffset}
                        onSelectProgram={(ch, prog) =>
                            setDetailState({ channel: ch, program: prog })
                        }
                    />
                )}
            </div>

            <EpgMappingDialog
                open={Boolean(mappingTarget)}
                channelName={mappingTarget?.name ?? ''}
                channelKey={mappingTarget ? buildChannelKey(mappingTarget) : ''}
                playlistId={mappingTarget?.playlistId}
                onClose={() => setMappingTarget(null)}
                onSaved={(mappedId) => {
                    if (mappingTarget && mappedId) {
                        void getEpgPrograms({ channelId: mappedId, limit: 200 }).then(
                            (progs) => {
                                const key =
                                    mappingTarget.epgChannelId || mappingTarget.name;
                                setProgramsByChannel((prev) => ({
                                    ...prev,
                                    [key]: progs,
                                }));
                            }
                        );
                    } else {
                        setEpgReloadToken((n) => n + 1);
                    }
                }}
            />

            <ProgramDetailDialog
                open={Boolean(detailState)}
                channel={detailState?.channel ?? null}
                program={detailState?.program ?? null}
                offsetMinutes={offsetMinutes}
                onClose={() => setDetailState(null)}
                onPlayCatchup={onPlayCatchup}
            />
        </div>
    );
}
