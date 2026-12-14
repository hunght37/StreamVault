import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
    dvrStartManual,
    dvrStop,
    getCategories,
    getContentPage,
    getNowPlayingBatch,
    listFavorites,
    toggleFavorite,
} from '../../ipc/tauriBridge';
import { useDvrStore, useToastStore } from '../../state';
import type { EpgNowPlayingEntry, Playlist } from '../../types';
import {
    contentRowToLiveItem,
    extractM3uChannelsFromPlaylist,
    type LiveChannelItem,
} from './types';

export function useLiveChannels(
    activePlaylist: Playlist | null,
    epgEnabled: boolean,
    channelsOverride?: LiveChannelItem[]
) {
    const { t } = useTranslation();
    const recordings = useDvrStore((s) => s.recordings);
    const upsertRecordingLocal = useDvrStore((s) => s.upsertRecordingLocal);
    const pushToast = useToastStore((s) => s.pushToast);

    const [loadedChannels, setLoadedChannels] = useState<LiveChannelItem[]>([]);
    const [loadingChannels, setLoadingChannels] = useState(false);
    const [favoriteIds, setFavoriteIds] = useState<Set<string>>(new Set());
    const [nowPlayingMap, setNowPlayingMap] = useState<
        Record<string, EpgNowPlayingEntry>
    >({});

    const allChannels = channelsOverride ?? loadedChannels;

    useEffect(() => {
        if (channelsOverride) {
            return;
        }
        if (!activePlaylist) {
            setLoadedChannels([]);
            return;
        }
        if (
            activePlaylist.type === 'm3u-file' ||
            activePlaylist.type === 'm3u-text' ||
            activePlaylist.type === 'm3u-url' ||
            Array.isArray(activePlaylist.items)
        ) {
            setLoadedChannels(extractM3uChannelsFromPlaylist(activePlaylist));
            return;
        }

        let cancelled = false;
        setLoadingChannels(true);
        void Promise.all([
            getCategories({
                playlistId: activePlaylist._id,
                contentType: 'live',
                includeHidden: false,
            }),
            getContentPage({
                playlistId: activePlaylist._id,
                contentType: 'live',
                offset: 0,
                limit: 5000,
            }),
        ])
            .then(([cats, page]) => {
                if (cancelled) {
                    return;
                }
                const catMap = new Map(cats.map((c) => [c.id, c.name]));
                setLoadedChannels(
                    page.items.map((row, idx) =>
                        contentRowToLiveItem(
                            row,
                            activePlaylist,
                            catMap.get(row.categoryId) ?? 'Live',
                            idx
                        )
                    )
                );
            })
            .catch(() => {
                if (!cancelled) {
                    setLoadedChannels([]);
                }
            })
            .finally(() => {
                if (!cancelled) {
                    setLoadingChannels(false);
                }
            });

        return () => {
            cancelled = true;
        };
    }, [channelsOverride, activePlaylist]);

    useEffect(() => {
        if (!activePlaylist) {
            return;
        }
        let cancelled = false;
        void listFavorites({ playlistId: activePlaylist._id, contentType: 'live' })
            .then((rows) => {
                if (!cancelled) {
                    setFavoriteIds(
                        new Set(
                            rows.map((r) => `xtream:${r.playlistId}:${r.id ?? r.xtreamId}`)
                        )
                    );
                }
            })
            .catch(() => undefined);
        return () => {
            cancelled = true;
        };
    }, [activePlaylist]);

    useEffect(() => {
        if (!epgEnabled || allChannels.length === 0) {
            return;
        }
        let cancelled = false;
        const keys = Array.from(
            new Set(
                allChannels
                    .slice(0, 200)
                    .map((c) => c.epgChannelId || c.name)
                    .filter(Boolean)
            )
        );
        if (keys.length === 0) {
            return;
        }
        void getNowPlayingBatch(keys)
            .then((entries) => {
                if (cancelled) {
                    return;
                }
                const map: Record<string, EpgNowPlayingEntry> = {};
                for (const entry of entries) {
                    map[entry.channelId] = entry;
                }
                setNowPlayingMap(map);
            })
            .catch(() => undefined);
        return () => {
            cancelled = true;
        };
    }, [allChannels, epgEnabled]);

    const recordingKeys = useMemo(() => {
        const set = new Set<string>();
        for (const rec of recordings) {
            if (rec.status === 'recording') {
                set.add(rec.channelName);
                if (rec.sourceItemKey) {
                    set.add(rec.sourceItemKey);
                }
            }
        }
        return set;
    }, [recordings]);

    const handleToggleFavorite = async (ch: LiveChannelItem) => {
        if (typeof ch.contentId === 'number') {
            try {
                const isFav = await toggleFavorite(ch.contentId, ch.playlistId);
                setFavoriteIds((prev) => {
                    const next = new Set(prev);
                    if (isFav) {
                        next.add(ch.id);
                    } else {
                        next.delete(ch.id);
                    }
                    return next;
                });
                return;
            } catch {
                // Fall back to local toggle below.
            }
        }
        setFavoriteIds((prev) => {
            const next = new Set(prev);
            if (next.has(ch.id)) {
                next.delete(ch.id);
            } else {
                next.add(ch.id);
            }
            return next;
        });
    };

    const handleToggleRecord = async (ch: LiveChannelItem) => {
        const activeRec = recordings.find(
            (r) =>
                r.status === 'recording' &&
                (r.sourceItemKey === ch.id || r.channelName === ch.name)
        );
        if (activeRec) {
            try {
                await dvrStop(activeRec.id);
                pushToast({ message: t('RECORDINGS.STOP'), variant: 'info' });
            } catch (err) {
                pushToast({
                    message: err instanceof Error ? err.message : String(err),
                    variant: 'danger',
                });
            }
            return;
        }
        try {
            const rec = await dvrStartManual({
                streamUrl: ch.streamUrl,
                headers: ch.headers,
                drm: ch.drm,
                channelName: ch.name,
                channelLogoUrl: ch.logoUrl,
                playlistId: ch.playlistId,
                playlistName: ch.playlistName,
                sourceType: ch.sourceType,
                epgChannelId: ch.epgChannelId,
                sourceItemKey: ch.id,
            });
            upsertRecordingLocal(rec);
            pushToast({ message: t('RECORDINGS.STATUS.RECORDING'), variant: 'success' });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    return {
        allChannels,
        loadingChannels,
        favoriteIds,
        nowPlayingMap,
        recordingKeys,
        handleToggleFavorite,
        handleToggleRecord,
    };
}
