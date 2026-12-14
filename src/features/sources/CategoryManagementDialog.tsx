import { Eye, EyeOff, Lock, Unlock } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
    Button,
    DialogShell,
    SegmentedControl,
    StateView,
} from '../../components/ui';
import {
    getCategories,
    setCategoryLocks,
    setCategoryVisibility,
} from '../../ipc/tauriBridge';
import { useToastStore } from '../../state';
import type { CategoryRow, Playlist, XtreamContentType } from '../../types';

export interface CategoryManagementDialogProps {
    open: boolean;
    playlist: Playlist | null;
    onClose: () => void;
    onUpdated?: () => void;
}

export function CategoryManagementDialog({
    open,
    playlist,
    onClose,
    onUpdated,
}: CategoryManagementDialogProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const [contentType, setContentType] = useState<XtreamContentType>('live');
    const [categories, setCategories] = useState<CategoryRow[]>([]);
    const [loading, setLoading] = useState(false);
    const [busyId, setBusyId] = useState<number | null>(null);

    useEffect(() => {
        if (!open || !playlist) {
            return;
        }
        let cancelled = false;
        setLoading(true);
        void getCategories({
            playlistId: playlist._id,
            contentType,
            includeHidden: true,
        })
            .then((rows) => {
                if (!cancelled) {
                    setCategories(rows);
                }
            })
            .catch(() => {
                if (!cancelled) {
                    setCategories([]);
                }
            })
            .finally(() => {
                if (!cancelled) {
                    setLoading(false);
                }
            });
        return () => {
            cancelled = true;
        };
    }, [open, playlist, contentType]);

    const toggleHidden = async (cat: CategoryRow) => {
        const nextHidden = !cat.hidden;
        setBusyId(cat.id);
        try {
            await setCategoryVisibility([cat.id], nextHidden);
            setCategories((prev) =>
                prev.map((row) =>
                    row.id === cat.id ? { ...row, hidden: nextHidden } : row
                )
            );
            onUpdated?.();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusyId(null);
        }
    };

    const toggleLocked = async (cat: CategoryRow) => {
        if (!playlist) {
            return;
        }
        const nextLocked = !cat.locked;
        const nextRows = categories.map((row) =>
            row.id === cat.id ? { ...row, locked: nextLocked } : row
        );
        const lockedXtreamIds = nextRows
            .filter((r) => r.locked)
            .map((r) => r.xtreamId);

        setBusyId(cat.id);
        try {
            await setCategoryLocks({
                playlistId: playlist._id,
                contentType,
                lockedXtreamIds,
            });
            setCategories(nextRows);
            onUpdated?.();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusyId(null);
        }
    };

    return (
        <DialogShell
            open={open && Boolean(playlist)}
            onClose={onClose}
            title={t('CHANNELS.MANAGE_GROUPS')}
            subtitle={playlist?.title}
            size="md"
            footer={
                <Button variant="primary" size="sm" onClick={onClose}>
                    {t('CLOSE')}
                </Button>
            }
        >
            <div className="flex flex-col gap-3">
                <SegmentedControl
                    ariaLabel={t('CHANNELS.GROUPS')}
                    value={contentType}
                    onChange={setContentType}
                    options={[
                        { value: 'live', label: t('PORTALS.LIVE_TV') },
                        { value: 'movies', label: t('PORTALS.MOVIES') },
                        { value: 'series', label: t('PORTALS.SERIES') },
                    ]}
                />

                {loading ? (
                    <StateView kind="loading" title={t('LOADING')} />
                ) : categories.length === 0 ? (
                    <StateView kind="empty" title={t('CHANNELS.NO_CHANNELS_FOUND')} />
                ) : (
                    <div className="flex flex-col gap-1.5 max-h-[360px] overflow-y-auto">
                        {categories.map((cat) => (
                            <div
                                key={cat.id}
                                className="flex items-center justify-between gap-3 px-3 py-2 rounded-[var(--app-radius-lg)] bg-[var(--app-content-bg)] border border-[var(--app-line-subtle)]"
                            >
                                <span
                                    className={[
                                        'text-[length:var(--app-text-sm)] font-medium truncate',
                                        cat.hidden
                                            ? 'text-[var(--app-muted-color)] line-through'
                                            : 'text-[var(--app-heading-color)]',
                                    ].join(' ')}
                                >
                                    {cat.name}
                                </span>
                                <div className="flex items-center gap-1.5 shrink-0">
                                    <Button
                                        variant={cat.hidden ? 'secondary' : 'ghost'}
                                        size="sm"
                                        disabled={busyId === cat.id}
                                        leftIcon={
                                            cat.hidden ? (
                                                <EyeOff className="w-3.5 h-3.5" />
                                            ) : (
                                                <Eye className="w-3.5 h-3.5" />
                                            )
                                        }
                                        onClick={() => void toggleHidden(cat)}
                                        aria-label={
                                            cat.hidden
                                                ? t('CHANNELS.SHOW_GROUP', { name: cat.name })
                                                : t('CHANNELS.HIDE_GROUP', { name: cat.name })
                                        }
                                    >
                                        {cat.hidden
                                            ? t('CHANNELS.HIDDEN')
                                            : t('CHANNELS.VISIBLE')}
                                    </Button>
                                    <Button
                                        variant={cat.locked ? 'danger' : 'ghost'}
                                        size="sm"
                                        disabled={busyId === cat.id}
                                        leftIcon={
                                            cat.locked ? (
                                                <Lock className="w-3.5 h-3.5" />
                                            ) : (
                                                <Unlock className="w-3.5 h-3.5" />
                                            )
                                        }
                                        onClick={() => void toggleLocked(cat)}
                                        aria-label={
                                            cat.locked
                                                ? t('PARENTAL_LOCK.UNLOCK_CATEGORY')
                                                : t('PARENTAL_LOCK.LOCK_CATEGORY')
                                        }
                                    >
                                        {cat.locked
                                            ? t('PARENTAL_LOCK.UNLOCK_CATEGORY')
                                            : t('PARENTAL_LOCK.LOCK_CATEGORY')}
                                    </Button>
                                </div>
                            </div>
                        ))}
                    </div>
                )}
            </div>
        </DialogShell>
    );
}
