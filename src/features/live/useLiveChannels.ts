import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
    dvrStartManual,
    dvrStop,
    getNowPlayingBatch,
    getPlaylist,
    listFavorites,
    toggleFavorite,
    updatePlaylist,
} from '../../ipc/tauriBridge';
import {
    useDvrStore,
    useParentalStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { EpgNowPlayingEntry, Playlist } from '../../types';
import {
    extractM3uChannelsFromPlaylist,
    isM3uPlaylist,
    loadPlaylistLiveChannels,
    type LiveChannelItem,
} from './types';

function extractM3uFavoriteKeys(
    playlist: Playlist,
    channels: LiveChannelItem[]
): Set<string> {
    const rawFavs = Array.isArray(playlist.favorites) ? playlist.favorites : [];
    const tokens = new Set<string>();
    for (const entry of rawFavs) {
        if (typeof entry === 'string' && entry.trim()) {
            tokens.add(entry.trim());
        } else if (entry && typeof entry === 'object') {
            const obj = entry as Record<string, unknown>;
            if (typeof obj.id === 'string' && obj.id.trim()) {
                tokens.add(obj.id.trim());
            }
            if (typeof obj.url === 'string' && obj.url.trim()) {
                tokens.add(obj.url.trim());
            }
        }
    }
    const matched = new Set<string>();
    for (const ch of channels) {
        if (
            tokens.has(ch.id) ||
            (ch.streamUrl && tokens.has(ch.streamUrl)) ||
            tokens.has(ch.name)
        ) {
            matched.add(ch.id);
        }
    }
    return matched;
}

export function useLiveChannels(
    activePlaylist: Playlist | null,
    epgEnabled: boolean,
    channelsOverride?: LiveChannelItem[]
) {
    const { t } = useTranslation();
    const tRef = useRef(t);
    tRef.current = t;
    const recordings = useDvrStore((s) => s.recordings);
    const upsertRecordingLocal = useDvrStore((s) => s.upsertRecordingLocal);
    const pushToast = useToastStore((s) => s.pushToast);
    const parentalActive = useParentalStore((s) => s.status?.active ?? false);

    const hydratedM3uRef = useRef<Playlist | null>(null);
    const [reloadToken, setReloadToken] = useState(0);
    const [loadedChannels, setLoadedChannels] = useState<LiveChannelItem[]>([]);
    const [loadingChannels, setLoadingChannels] = useState(false);
    const [favoriteIds, setFavoriteIds] = useState<Set<string>>(new Set());
    const [nowPlayingMap, setNowPlayingMap] = useState<
        Record<string, EpgNowPlayingEntry>
    >({});

    const refreshChannels = useCallback(() => {
        setReloadToken((n) => n + 1);
    }, []);

    const allChannels = channelsOverride ?? loadedChannels;

    useEffect(() => {
        if (channelsOverride) {
            return;
        }
        if (!activePlaylist) {
            hydratedM3uRef.current = null;
            setLoadedChannels([]);
            return;
        }
        if (isM3uPlaylist(activePlaylist) && Array.isArray(activePlaylist.items)) {
            hydratedM3uRef.current = activePlaylist;
            setLoadedChannels(extractM3uChannelsFromPlaylist(activePlaylist));
            return;
        }

        let cancelled = false;
        setLoadingChannels(true);
        void loadPlaylistLiveChannels(
            activePlaylist,
            tRef.current('EPG.LIVE_STREAM')
        )
            .then((result) => {
                if (cancelled) {
                    return;
                }
                if (isM3uPlaylist(result.playlist)) {
                    hydratedM3uRef.current = result.playlist;
                } else {
                    hydratedM3uRef.current = null;
                }
                setLoadedChannels(result.channels);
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
    }, [channelsOverride, activePlaylist, parentalActive, reloadToken]);

    useEffect(() => {
        if (!activePlaylist) {
            setFavoriteIds(new Set());
            return;
        }
        if (isM3uPlaylist(activePlaylist)) {
            const sourcePlaylist =
                hydratedM3uRef.current?._id === activePlaylist._id
                    ? hydratedM3uRef.current
                    : activePlaylist;
            setFavoriteIds(extractM3uFavoriteKeys(sourcePlaylist, allChannels));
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
    }, [activePlaylist, allChannels, parentalActive, reloadToken]);

    useEffect(() => {
        if (!epgEnabled || allChannels.length === 0) {
            setNowPlayingMap({});
            return;
        }
        let cancelled = false;
        const keys = Array.from(
            new Set(
                allChannels
                    .map((c) => c.epgChannelId || c.name)
                    .filter(Boolean)
            )
        );
        if (keys.length === 0) {
            return;
        }

        const BATCH_SIZE = 200;
        const loadBatches = async () => {
            const merged: Record<string, EpgNowPlayingEntry> = {};
            for (let i = 0; i < keys.length; i += BATCH_SIZE) {
                if (cancelled) {
                    return;
                }
                const chunk = keys.slice(i, i + BATCH_SIZE);
                try {
                    const entries = await getNowPlayingBatch(chunk);
                    if (cancelled) {
                        return;
                    }
                    for (const entry of entries) {
                        merged[entry.channelId] = entry;
                    }
                    setNowPlayingMap({ ...merged });
                } catch {
                    // Continue remaining batches if one slice fails.
                }
            }
        };

        void loadBatches();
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

        const nextIsFav = !favoriteIds.has(ch.id);
        setFavoriteIds((prev) => {
            const next = new Set(prev);
            if (nextIsFav) {
                next.add(ch.id);
            } else {
                next.delete(ch.id);
            }
            return next;
        });

        if (ch.sourceType === 'm3u') {
            try {
                const cached =
                    hydratedM3uRef.current?._id === ch.playlistId &&
                    Array.isArray(hydratedM3uRef.current.items)
                        ? hydratedM3uRef.current
                        : activePlaylist?._id === ch.playlistId &&
                            Array.isArray(activePlaylist.items)
                          ? activePlaylist
                          : await getPlaylist(ch.playlistId);
                if (cached && Array.isArray(cached.items)) {
                    const existing = Array.isArray(cached.favorites)
                        ? cached.favorites
                        : [];
                    const filtered = existing.filter((entry) => {
                        if (typeof entry === 'string') {
                            return (
                                entry !== ch.id &&
                                entry !== ch.streamUrl &&
                                entry !== ch.name
                            );
                        }
                        if (entry && typeof entry === 'object') {
                            const obj = entry as Record<string, unknown>;
                            return obj.id !== ch.id && obj.url !== ch.streamUrl;
                        }
                        return true;
                    });
                    const nextFavorites = nextIsFav
                        ? [...filtered, ch.id]
                        : filtered;
                    const updated = await updatePlaylist({
                        ...cached,
                        favorites: nextFavorites,
                    });
                    hydratedM3uRef.current = updated;
                    useSourcesStore.getState().upsertPlaylistLocal(updated);
                }
            } catch {
                // Keep optimistic local toggle if IPC unavailable.
            }
        }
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
        refreshChannels,
        handleToggleFavorite,
        handleToggleRecord,
    };
}
