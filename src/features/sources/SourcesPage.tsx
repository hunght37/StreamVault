import { Plus, Tv } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell, StateView } from '../../components/ui';
import {
    cancelDbOperation,
    deletePlaylist,
    exportM3u,
    getPlaylist,
    onDbOperationProgress,
    refreshPlaylist,
    updatePlaylist,
} from '../../ipc/tauriBridge';
import {
    useNavigationStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { Playlist } from '../../types';
import { BackupRestorePanel } from '../backup';
import { AddSourceDialog } from './AddSourceDialog';
import { CategoryManagementDialog } from './CategoryManagementDialog';
import { SourceCard } from './SourceCard';
import { SourceInfoModal } from './SourceInfoModal';

type SortKey = 'name-asc' | 'name-desc' | 'newest' | 'oldest' | 'channels';

function downloadM3uText(filename: string, content: string): void {
    if (typeof document === 'undefined' || typeof URL.createObjectURL !== 'function') {
        return;
    }
    const blob = new Blob([content], { type: 'audio/x-mpegurl' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
}

export function SourcesPage() {
    const { t } = useTranslation();
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const loading = useSourcesStore((s) => s.loading);
    const operationProgress = useSourcesStore((s) => s.operationProgress);
    const loadPlaylists = useSourcesStore((s) => s.loadPlaylists);
    const setActivePlaylist = useSourcesStore((s) => s.setActivePlaylist);
    const upsertPlaylistLocal = useSourcesStore((s) => s.upsertPlaylistLocal);
    const removePlaylistLocal = useSourcesStore((s) => s.removePlaylistLocal);
    const setOperationProgress = useSourcesStore((s) => s.setOperationProgress);
    const clearOperationProgress = useSourcesStore((s) => s.clearOperationProgress);
    const navigate = useNavigationStore((s) => s.navigate);
    const pushToast = useToastStore((s) => s.pushToast);

    const [filterTerm, setFilterTerm] = useState('');
    const [sortKey, setSortKey] = useState<SortKey>('name-asc');
    const [addOpen, setAddOpen] = useState(false);
    const [editingId, setEditingId] = useState<string | null>(null);
    const [editingTitle, setEditingTitle] = useState('');
    const [categoryTarget, setCategoryTarget] = useState<Playlist | null>(null);
    const [infoTarget, setInfoTarget] = useState<Playlist | null>(null);
    const [deleteTarget, setDeleteTarget] = useState<Playlist | null>(null);
    const [refreshingIds, setRefreshingIds] = useState<Record<string, string>>({});

    useEffect(() => {
        if (playlists.length === 0) {
            void loadPlaylists();
        }
    }, [playlists.length, loadPlaylists]);

    useEffect(() => {
        let unlisten: (() => void) | undefined;
        void onDbOperationProgress((evt) => {
            if (
                evt.phase === 'completed' ||
                evt.phase === 'canceled' ||
                evt.phase === 'failed'
            ) {
                clearOperationProgress(evt.operationId);
            } else {
                setOperationProgress(evt);
            }
        }).then((fn) => {
            unlisten = fn;
        });
        return () => {
            unlisten?.();
        };
    }, [setOperationProgress, clearOperationProgress]);

    const filteredPlaylists = useMemo(() => {
        const needle = filterTerm.trim().toLowerCase();
        const items = needle
            ? playlists.filter((p) => p.title.toLowerCase().includes(needle))
            : [...playlists];
        items.sort((a, b) => {
            switch (sortKey) {
                case 'name-desc':
                    return b.title.localeCompare(a.title);
                case 'newest':
                    return (b.importDate || '').localeCompare(a.importDate || '');
                case 'oldest':
                    return (a.importDate || '').localeCompare(b.importDate || '');
                case 'channels':
                    return b.count - a.count;
                case 'name-asc':
                default:
                    return a.title.localeCompare(b.title);
            }
        });
        return items;
    }, [playlists, filterTerm, sortKey]);

    const handleRefresh = async (pl: Playlist) => {
        const opId = `refresh:${pl._id}`;
        setRefreshingIds((prev) => ({ ...prev, [pl._id]: opId }));
        try {
            const updated = await refreshPlaylist(pl._id, opId);
            upsertPlaylistLocal(updated);
            pushToast({
                message: t('HOME.PLAYLISTS.PLAYLIST_UPDATE_SUCCESS'),
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message:
                    err instanceof Error
                        ? err.message
                        : t('HOME.PLAYLISTS.PLAYLIST_UPDATE_FAILED'),
                variant: 'danger',
            });
        } finally {
            clearOperationProgress(opId);
            setRefreshingIds((prev) => {
                const next = { ...prev };
                delete next[pl._id];
                return next;
            });
        }
    };

    const handleRenameSave = async (pl: Playlist) => {
        const trimmed = editingTitle.trim();
        if (!trimmed) {
            setEditingId(null);
            return;
        }
        try {
            const isM3u =
                pl.type === 'm3u-file' ||
                pl.type === 'm3u-text' ||
                pl.type === 'm3u-url';
            const base =
                isM3u && !Array.isArray(pl.items)
                    ? ((await getPlaylist(pl._id)) ?? pl)
                    : pl;
            const updated = await updatePlaylist({ ...base, title: trimmed });
            upsertPlaylistLocal(updated);
            setEditingId(null);
            pushToast({
                message: t('HOME.PLAYLISTS.PLAYLIST_UPDATE_SUCCESS'),
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message:
                    err instanceof Error
                        ? err.message
                        : t('HOME.PLAYLISTS.PLAYLIST_UPDATE_ERROR'),
                variant: 'danger',
            });
        }
    };

    const handleExportM3u = async (pl: Playlist) => {
        try {
            const m3u = await exportM3u(pl._id);
            const safeName = pl.title.replace(/[^\w.-]+/g, '_') || 'playlist';
            downloadM3uText(`${safeName}.m3u`, m3u);
            pushToast({
                message: t('HOME.PLAYLISTS.INFO_DIALOG.PLAYLIST_EXPORT_SUCCESS'),
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message:
                    err instanceof Error
                        ? err.message
                        : t('HOME.PLAYLISTS.INFO_DIALOG.PLAYLIST_EXPORT_ERROR'),
                variant: 'danger',
            });
        }
    };

    const handleConfirmDelete = async () => {
        if (!deleteTarget) {
            return;
        }
        const target = deleteTarget;
        setDeleteTarget(null);
        try {
            await deletePlaylist(target._id);
            removePlaylistLocal(target._id);
            pushToast({
                message: t('HOME.PLAYLISTS.REMOVE_DIALOG.SUCCESS'),
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    return (
        <div className="h-full overflow-y-auto px-6 py-5 flex flex-col gap-5">
            <header className="flex flex-wrap items-center justify-between gap-3">
                <h1 className="m-0 text-[length:var(--app-text-2xl)] font-bold text-[var(--app-heading-color)]">
                    {t('HOME.PLAYLISTS.MY_PLAYLISTS')}
                </h1>
                <Button
                    variant="primary"
                    size="sm"
                    leftIcon={<Plus className="w-4 h-4" />}
                    onClick={() => setAddOpen(true)}
                >
                    {t('HOME.PLAYLISTS.SOURCE_M3U_ADD')}
                </Button>
            </header>

            <div className="flex flex-wrap items-center gap-3">
                <input
                    type="search"
                    value={filterTerm}
                    onChange={(e) => setFilterTerm(e.target.value)}
                    placeholder={t('HOME.FILTER_BY_NAME')}
                    aria-label={t('HOME.FILTER_BY_NAME')}
                    className="flex-1 min-w-[200px] h-9 px-3 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                />
                <select
                    value={sortKey}
                    onChange={(e) => setSortKey(e.target.value as SortKey)}
                    aria-label={t('HOME.SORT_OPTIONS.NAME_ASC')}
                    className="h-9 px-3 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                >
                    <option value="name-asc">{t('HOME.SORT_OPTIONS.NAME_ASC')}</option>
                    <option value="name-desc">{t('HOME.SORT_OPTIONS.NAME_DESC')}</option>
                    <option value="newest">{t('HOME.SORT_OPTIONS.NEWEST')}</option>
                    <option value="oldest">{t('HOME.SORT_OPTIONS.OLDEST')}</option>
                    <option value="channels">{t('HOME.SORT_OPTIONS.CHANNELS')}</option>
                </select>
            </div>

            {loading && playlists.length === 0 ? (
                <StateView kind="loading" title={t('LOADING')} />
            ) : filteredPlaylists.length === 0 ? (
                <StateView
                    kind="empty"
                    icon={<Tv className="w-5 h-5" />}
                    title={t('HOME.PLAYLISTS.SOURCES_WELCOME_TITLE')}
                    description={t('HOME.PLAYLISTS.SOURCES_WELCOME_BODY')}
                    primaryAction={{
                        label: t('HOME.PLAYLISTS.SOURCE_M3U_ADD'),
                        onClick: () => setAddOpen(true),
                    }}
                />
            ) : (
                <div className="flex flex-col gap-2.5">
                    {filteredPlaylists.map((pl) => {
                        const opId = refreshingIds[pl._id];
                        return (
                            <SourceCard
                                key={pl._id}
                                playlist={pl}
                                isActive={pl._id === activePlaylistId}
                                isEditing={editingId === pl._id}
                                editingTitle={editingTitle}
                                opId={opId}
                                progress={opId ? operationProgress[opId] : undefined}
                                onSelect={() => {
                                    setActivePlaylist(pl._id);
                                    navigate('live');
                                }}
                                onStartEdit={() => {
                                    setEditingId(pl._id);
                                    setEditingTitle(pl.title);
                                }}
                                onChangeEditingTitle={setEditingTitle}
                                onSaveEdit={() => void handleRenameSave(pl)}
                                onCancelEdit={() => setEditingId(null)}
                                onRefresh={() => void handleRefresh(pl)}
                                onCancelRefresh={(id) =>
                                    void cancelDbOperation(id).catch(() => false)
                                }
                                onManageCategories={() => setCategoryTarget(pl)}
                                onShowInfo={() => setInfoTarget(pl)}
                                onExportM3u={() => void handleExportM3u(pl)}
                                onDelete={() => setDeleteTarget(pl)}
                            />
                        );
                    })}
                </div>
            )}

            <BackupRestorePanel />
            <AddSourceDialog open={addOpen} onClose={() => setAddOpen(false)} />
            <CategoryManagementDialog
                open={Boolean(categoryTarget)}
                playlist={categoryTarget}
                onClose={() => setCategoryTarget(null)}
            />
            <SourceInfoModal
                open={Boolean(infoTarget)}
                playlist={infoTarget}
                onClose={() => setInfoTarget(null)}
            />

            <DialogShell
                open={Boolean(deleteTarget)}
                onClose={() => setDeleteTarget(null)}
                title={t('HOME.PLAYLISTS.REMOVE')}
                subtitle={deleteTarget?.title}
                size="sm"
                footer={
                    <>
                        <Button
                            variant="ghost"
                            size="sm"
                            onClick={() => setDeleteTarget(null)}
                        >
                            {t('CANCEL')}
                        </Button>
                        <Button
                            variant="danger"
                            size="sm"
                            onClick={() => void handleConfirmDelete()}
                        >
                            {t('REMOVE')}
                        </Button>
                    </>
                }
            >
                <p className="m-0">{t('HOME.PLAYLISTS.REMOVE_DIALOG.MESSAGE')}</p>
            </DialogShell>
        </div>
    );
}
