import { Heart } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { SegmentedControl, StateView } from '../../components/ui';
import {
    listFavorites,
    reorderFavorites,
    toggleFavorite,
} from '../../ipc/tauriBridge';
import {
    useParentalStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { CollectionScopeSetting, FavoriteRow } from '../../types';
import {
    FavoriteFoldersPanel,
    type FavoriteFolder,
} from './FavoriteFoldersPanel';
import { FavoriteItemCard } from './FavoriteItemCard';
import {
    resolveCollectionPlayback,
    resolveCollectionPlaybackSync,
} from './resolveCollectionPlayback';

type TypeFilter = 'all' | 'live' | 'movie' | 'series';

const FOLDERS_STORAGE_KEY = 'streamvault.favorite-folders.v1';
const ASSIGNMENTS_STORAGE_KEY = 'streamvault.favorite-folder-assignments.v1';

function loadFolders(): FavoriteFolder[] {
    try {
        const raw = localStorage.getItem(FOLDERS_STORAGE_KEY);
        return raw ? (JSON.parse(raw) as FavoriteFolder[]) : [];
    } catch {
        return [];
    }
}

function loadAssignments(): Record<string, string> {
    try {
        const raw = localStorage.getItem(ASSIGNMENTS_STORAGE_KEY);
        return raw ? (JSON.parse(raw) as Record<string, string>) : {};
    } catch {
        return {};
    }
}

export function GlobalFavoritesPage() {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const patchSettings = useSettingsStore((s) => s.patchSettings);
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const parentalActive = useParentalStore((s) => Boolean(s.status?.active));
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const pushToast = useToastStore((s) => s.pushToast);

    const [items, setItems] = useState<FavoriteRow[]>([]);
    const [loading, setLoading] = useState(true);
    const [error, setError] = useState<string | null>(null);
    const [typeFilter, setTypeFilter] = useState<TypeFilter>('all');
    const [selectedFolderId, setSelectedFolderId] = useState<string>('all');
    const [folders, setFolders] = useState<FavoriteFolder[]>(loadFolders);
    const [assignments, setAssignments] =
        useState<Record<string, string>>(loadAssignments);
    const [draggedId, setDraggedId] = useState<number | null>(null);

    const scopePlaylistId =
        settings.collectionScope === 'switch' ? (activePlaylistId ?? undefined) : undefined;

    const load = useCallback(async () => {
        setLoading(true);
        setError(null);
        try {
            const rows = await listFavorites({
                playlistId: scopePlaylistId,
                contentType: typeFilter === 'all' ? undefined : typeFilter,
                limit: 300,
            });
            setItems([...rows].sort((a, b) => a.position - b.position));
        } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
        } finally {
            setLoading(false);
        }
    }, [scopePlaylistId, typeFilter, parentalActive]);

    useEffect(() => {
        void load();
    }, [load]);

    const persistFolders = (next: FavoriteFolder[]) => {
        setFolders(next);
        try {
            localStorage.setItem(FOLDERS_STORAGE_KEY, JSON.stringify(next));
        } catch {
            // Ignore storage errors
        }
    };

    const persistAssignments = (next: Record<string, string>) => {
        setAssignments(next);
        try {
            localStorage.setItem(ASSIGNMENTS_STORAGE_KEY, JSON.stringify(next));
        } catch {
            // Ignore storage errors
        }
    };

    const handleCreateFolder = (name: string) => {
        persistFolders([...folders, { id: `folder-${Date.now()}`, name }]);
    };

    const handleDeleteFolder = (folderId: string) => {
        persistFolders(folders.filter((f) => f.id !== folderId));
        const nextAssignments = { ...assignments };
        for (const [key, val] of Object.entries(nextAssignments)) {
            if (val === folderId) {
                delete nextAssignments[key];
            }
        }
        persistAssignments(nextAssignments);
        if (selectedFolderId === folderId) {
            setSelectedFolderId('all');
        }
    };

    const handleAssignFolder = (favoriteId: number, folderId: string) => {
        const next = { ...assignments };
        if (!folderId || folderId === 'all') {
            delete next[String(favoriteId)];
        } else {
            next[String(favoriteId)] = folderId;
        }
        persistAssignments(next);
    };

    const folderCounts = useMemo(() => {
        const counts: Record<string, number> = {};
        for (const item of items) {
            const fid = assignments[String(item.favoriteId)];
            if (fid) {
                counts[fid] = (counts[fid] ?? 0) + 1;
            }
        }
        return counts;
    }, [items, assignments]);

    const visibleItems = useMemo(() => {
        if (selectedFolderId === 'all') {
            return items;
        }
        return items.filter(
            (item) => assignments[String(item.favoriteId)] === selectedFolderId
        );
    }, [items, selectedFolderId, assignments]);

    const commitReorder = async (nextItems: FavoriteRow[]) => {
        const reindexed = nextItems.map((row, idx) => ({ ...row, position: idx }));
        setItems(reindexed);
        try {
            await reorderFavorites(
                reindexed.map((row, idx) => ({
                    favoriteId: row.favoriteId,
                    contentId: row.id,
                    playlistId: row.playlistId,
                    position: idx,
                }))
            );
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
            void load();
        }
    };

    const handleMove = (favoriteId: number, delta: -1 | 1) => {
        const index = items.findIndex((i) => i.favoriteId === favoriteId);
        const target = index + delta;
        if (index < 0 || target < 0 || target >= items.length) {
            return;
        }
        const next = [...items];
        const [moved] = next.splice(index, 1);
        next.splice(target, 0, moved);
        void commitReorder(next);
    };

    const handleDropOn = (targetFavoriteId: number) => {
        if (draggedId === null || draggedId === targetFavoriteId) {
            setDraggedId(null);
            return;
        }
        const fromIdx = items.findIndex((i) => i.favoriteId === draggedId);
        const toIdx = items.findIndex((i) => i.favoriteId === targetFavoriteId);
        setDraggedId(null);
        if (fromIdx < 0 || toIdx < 0) {
            return;
        }
        const next = [...items];
        const [moved] = next.splice(fromIdx, 1);
        next.splice(toIdx, 0, moved);
        void commitReorder(next);
    };

    const handleRemoveFavorite = async (row: FavoriteRow) => {
        if (typeof row.id !== 'number') {
            return;
        }
        try {
            await toggleFavorite(row.id, row.playlistId);
            setItems((prev) => prev.filter((item) => item.favoriteId !== row.favoriteId));
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const handlePlay = async (row: FavoriteRow) => {
        const isLive = row.type === 'live';
        const contentType = isLive
            ? 'live'
            : row.type === 'series'
              ? 'episode'
              : 'vod';
        const source = {
            playlistId: row.playlistId,
            title: row.title,
            contentType,
            xtreamId: row.xtreamId,
            contentId: row.id,
        } as const;
        const dispatchPlayback = (resolved: {
            streamUrl: string;
            headers?: Record<string, string>;
            drm?: import('../../types').ChannelDrm;
        }) => {
            requestPlayback({
                streamUrl: resolved.streamUrl,
                title: row.title,
                headers: resolved.headers,
                drm: resolved.drm,
                isLive,
                playlistId: row.playlistId,
                contentId: row.id,
                xtreamId: row.xtreamId,
                contentType,
                posterUrl: row.posterUrl,
            });
        };

        const syncResolved = resolveCollectionPlaybackSync(
            source,
            playlists,
            settings.streamFormat
        );
        if (syncResolved?.streamUrl) {
            dispatchPlayback(syncResolved);
            return;
        }
        try {
            const resolved = await resolveCollectionPlayback(
                source,
                playlists,
                settings.streamFormat
            );
            if (!resolved?.streamUrl) {
                pushToast({
                    message: t('EMBEDDED_MPV.PLAYER.PLAYBACK_FAILED'),
                    variant: 'danger',
                });
                return;
            }
            dispatchPlayback(resolved);
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const typeOptions = [
        { value: 'all' as const, label: t('PORTALS.ALL_CATEGORIES') },
        { value: 'live' as const, label: t('PORTALS.LIVE_TV') },
        { value: 'movie' as const, label: t('PORTALS.MOVIES') },
        { value: 'series' as const, label: t('PORTALS.SERIES') },
    ];

    return (
        <section className="h-full flex flex-col gap-4 p-5 overflow-y-auto">
            <header className="flex flex-wrap items-center justify-between gap-3">
                <div>
                    <h1 className="m-0 text-[length:var(--app-text-2xl)] font-semibold text-[var(--app-heading-color)]">
                        {t('PORTALS.FAVORITES')}
                    </h1>
                    <p className="mt-1 mb-0 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                        {items.length} saved across{' '}
                        {settings.collectionScope === 'switch'
                            ? 'active source'
                            : 'all sources'}
                    </p>
                </div>
                <SegmentedControl
                    value={typeFilter}
                    onChange={setTypeFilter}
                    options={typeOptions}
                    ariaLabel="Filter favorites by media type"
                />
            </header>

            <div className="flex flex-col lg:flex-row gap-5 items-start flex-1 min-h-0">
                <FavoriteFoldersPanel
                    folders={folders}
                    selectedFolderId={selectedFolderId}
                    onSelectFolder={setSelectedFolderId}
                    onCreateFolder={handleCreateFolder}
                    onDeleteFolder={handleDeleteFolder}
                    folderCounts={folderCounts}
                    totalCount={items.length}
                    scope={settings.collectionScope}
                    onScopeChange={(scope: CollectionScopeSetting) =>
                        patchSettings({ collectionScope: scope })
                    }
                />

                <div className="flex-1 min-w-0 w-full">
                    {loading ? (
                        <StateView kind="loading" title={t('LOADING')} />
                    ) : error ? (
                        <StateView
                            kind="error"
                            title="Failed to load favorites"
                            description={error}
                            primaryAction={{ label: t('RETRY'), onClick: () => void load() }}
                        />
                    ) : visibleItems.length === 0 ? (
                        <StateView
                            kind="empty"
                            icon={<Heart className="w-5 h-5" />}
                            title={t('PORTALS.NO_FAVORITES')}
                            description="Mark channels, movies, or series as favorites to keep them here."
                        />
                    ) : (
                        <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-3 gap-3">
                            {visibleItems.map((row, idx) => (
                                <FavoriteItemCard
                                    key={row.favoriteId}
                                    row={row}
                                    index={idx}
                                    total={visibleItems.length}
                                    coverSize={settings.coverSize}
                                    showCoverTitles={settings.showCoverTitles}
                                    folders={folders}
                                    assignedFolder={
                                        assignments[String(row.favoriteId)] ?? 'all'
                                    }
                                    onDragStart={setDraggedId}
                                    onDropOn={handleDropOn}
                                    onMove={handleMove}
                                    onPlay={(target) => void handlePlay(target)}
                                    onAssignFolder={handleAssignFolder}
                                    onRemove={(target) => void handleRemoveFavorite(target)}
                                />
                            ))}
                        </div>
                    )}
                </div>
            </div>
        </section>
    );
}
