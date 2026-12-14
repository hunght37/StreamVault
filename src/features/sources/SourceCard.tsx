import {
    Check,
    Download,
    FolderCog,
    Info,
    Pencil,
    RefreshCw,
    Trash2,
    X,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import type { DbOperationEvent, Playlist } from '../../types';

export interface SourceCardProps {
    playlist: Playlist;
    isActive: boolean;
    isEditing: boolean;
    editingTitle: string;
    opId?: string;
    progress?: DbOperationEvent;
    onSelect: () => void;
    onStartEdit: () => void;
    onChangeEditingTitle: (title: string) => void;
    onSaveEdit: () => void;
    onCancelEdit: () => void;
    onRefresh: () => void;
    onCancelRefresh: (opId: string) => void;
    onManageCategories: () => void;
    onShowInfo: () => void;
    onExportM3u: () => void;
    onDelete: () => void;
}

export function SourceCard({
    playlist,
    isActive,
    isEditing,
    editingTitle,
    opId,
    progress,
    onSelect,
    onStartEdit,
    onChangeEditingTitle,
    onSaveEdit,
    onCancelEdit,
    onRefresh,
    onCancelRefresh,
    onManageCategories,
    onShowInfo,
    onExportM3u,
    onDelete,
}: SourceCardProps) {
    const { t } = useTranslation();
    const pct =
        progress && progress.total && progress.total > 0
            ? Math.min(100, Math.round((progress.processed / progress.total) * 100))
            : null;

    return (
        <div
            data-active={isActive ? 'true' : 'false'}
            className={[
                'rounded-[var(--app-radius-2xl)] border p-4 flex flex-col gap-3',
                isActive
                    ? 'sv-selected-surface'
                    : 'border-[var(--app-line-subtle)] bg-[var(--app-widget-bg)]',
            ].join(' ')}
        >
            <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="min-w-0 flex-1">
                    {isEditing ? (
                        <div className="flex items-center gap-2">
                            <input
                                type="text"
                                value={editingTitle}
                                onChange={(e) => onChangeEditingTitle(e.target.value)}
                                aria-label={t('HOME.PLAYLISTS.INFO_DIALOG.TITLE')}
                                className="h-8 px-2.5 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                            />
                            <Button
                                variant="primary"
                                size="icon"
                                aria-label={t('HOME.PLAYLISTS.INFO_DIALOG.SAVE')}
                                onClick={onSaveEdit}
                            >
                                <Check className="w-4 h-4" />
                            </Button>
                            <Button
                                variant="ghost"
                                size="icon"
                                aria-label={t('CANCEL')}
                                onClick={onCancelEdit}
                            >
                                <X className="w-4 h-4" />
                            </Button>
                        </div>
                    ) : (
                        <button
                            type="button"
                            onClick={onSelect}
                            className="text-left bg-transparent border-0 p-0 cursor-pointer"
                        >
                            <div className="flex items-center gap-2">
                                <span className="text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)]">
                                    {playlist.title}
                                </span>
                                <span className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] font-semibold bg-[var(--app-neutral-tag-surface)] text-[var(--app-muted-color)]">
                                    {(playlist.type ?? 'm3u').toUpperCase()}
                                </span>
                            </div>
                            <div className="mt-0.5 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                                {t('HOME.PLAYLISTS.CHANNELS_COUNT', {
                                    count: playlist.count,
                                })}
                            </div>
                        </button>
                    )}
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                    <Button
                        variant="ghost"
                        size="sm"
                        disabled={Boolean(opId)}
                        leftIcon={<RefreshCw className="w-3.5 h-3.5" />}
                        onClick={onRefresh}
                    >
                        {t('HOME.PLAYLISTS.REFRESH')}
                    </Button>
                    <Button
                        variant="ghost"
                        size="icon"
                        aria-label={t('HOME.PLAYLISTS.INFO_DIALOG.TITLE')}
                        onClick={onStartEdit}
                    >
                        <Pencil className="w-4 h-4" />
                    </Button>
                    <Button
                        variant="ghost"
                        size="icon"
                        aria-label={t('CHANNELS.MANAGE_GROUPS')}
                        onClick={onManageCategories}
                    >
                        <FolderCog className="w-4 h-4" />
                    </Button>
                    <Button
                        variant="ghost"
                        size="icon"
                        aria-label={t('HOME.PLAYLISTS.SHOW_DETAILS')}
                        onClick={onShowInfo}
                    >
                        <Info className="w-4 h-4" />
                    </Button>
                    <Button
                        variant="ghost"
                        size="icon"
                        aria-label={t('HOME.PLAYLISTS.INFO_DIALOG.EXPORT_PLAYLIST')}
                        onClick={onExportM3u}
                    >
                        <Download className="w-4 h-4" />
                    </Button>
                    <Button
                        variant="danger"
                        size="icon"
                        aria-label={t('HOME.PLAYLISTS.REMOVE')}
                        onClick={onDelete}
                    >
                        <Trash2 className="w-4 h-4" />
                    </Button>
                </div>
            </div>

            {opId ? (
                <div className="flex items-center gap-3">
                    <div className="flex-1 h-1.5 rounded-[var(--app-radius-full)] bg-[var(--app-hover-overlay)] overflow-hidden">
                        <div
                            role="progressbar"
                            aria-valuenow={pct ?? 0}
                            aria-valuemin={0}
                            aria-valuemax={100}
                            className="h-full bg-[var(--app-progress-color)] transition-all"
                            style={{ width: `${pct ?? 25}%` }}
                        />
                    </div>
                    <span className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                        {progress?.phase ?? t('LOADING')}
                    </span>
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => onCancelRefresh(opId)}
                    >
                        {t('CANCEL')}
                    </Button>
                </div>
            ) : null}
        </div>
    );
}
