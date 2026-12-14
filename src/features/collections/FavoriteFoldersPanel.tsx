import { Folder, FolderPlus, Layers, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { Button } from '../../components/ui';
import type { CollectionScopeSetting } from '../../types';

export interface FavoriteFolder {
    id: string;
    name: string;
}

export interface FavoriteFoldersPanelProps {
    folders: FavoriteFolder[];
    selectedFolderId: string;
    onSelectFolder: (folderId: string) => void;
    onCreateFolder: (name: string) => void;
    onDeleteFolder: (folderId: string) => void;
    folderCounts: Record<string, number>;
    totalCount: number;
    scope: CollectionScopeSetting;
    onScopeChange: (scope: CollectionScopeSetting) => void;
}

export function FavoriteFoldersPanel({
    folders,
    selectedFolderId,
    onSelectFolder,
    onCreateFolder,
    onDeleteFolder,
    folderCounts,
    totalCount,
    scope,
    onScopeChange,
}: FavoriteFoldersPanelProps) {
    const [newFolderName, setNewFolderName] = useState('');

    const handleAdd = (e: React.FormEvent) => {
        e.preventDefault();
        const trimmed = newFolderName.trim();
        if (!trimmed) {
            return;
        }
        onCreateFolder(trimmed);
        setNewFolderName('');
    };

    return (
        <aside
            aria-label="Favorite folders"
            className="w-full lg:w-64 shrink-0 rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-3.5 flex flex-col gap-4"
        >
            <div>
                <div className="text-[length:var(--app-text-2xs)] font-semibold uppercase tracking-wider text-[var(--app-eyebrow-color)] mb-2">
                    Source scope
                </div>
                <div className="grid grid-cols-2 gap-1.5">
                    <button
                        type="button"
                        onClick={() => onScopeChange('all')}
                        className={[
                            'h-8 px-2.5 rounded-[var(--app-radius-md)] text-[length:var(--app-text-xs)] font-medium transition-colors cursor-pointer',
                            scope === 'all'
                                ? 'sv-selected-surface'
                                : 'bg-[var(--app-content-bg)] text-[var(--app-body-color)] hover:text-[var(--app-heading-color)]',
                        ].join(' ')}
                    >
                        All sources
                    </button>
                    <button
                        type="button"
                        onClick={() => onScopeChange('switch')}
                        className={[
                            'h-8 px-2.5 rounded-[var(--app-radius-md)] text-[length:var(--app-text-xs)] font-medium transition-colors cursor-pointer',
                            scope === 'switch'
                                ? 'sv-selected-surface'
                                : 'bg-[var(--app-content-bg)] text-[var(--app-body-color)] hover:text-[var(--app-heading-color)]',
                        ].join(' ')}
                    >
                        Active source
                    </button>
                </div>
            </div>

            <div className="flex flex-col gap-1">
                <div className="text-[length:var(--app-text-2xs)] font-semibold uppercase tracking-wider text-[var(--app-eyebrow-color)] mb-1">
                    Folders
                </div>
                <button
                    type="button"
                    onClick={() => onSelectFolder('all')}
                    className={[
                        'w-full h-9 px-2.5 rounded-[var(--app-radius-md)] flex items-center justify-between text-[length:var(--app-text-sm)] font-medium transition-colors cursor-pointer',
                        selectedFolderId === 'all'
                            ? 'sv-selected-surface'
                            : 'text-[var(--app-heading-color)] hover:bg-[var(--app-card-hover-bg)]',
                    ].join(' ')}
                >
                    <span className="inline-flex items-center gap-2 truncate">
                        <Layers className="w-4 h-4 shrink-0" aria-hidden="true" />
                        <span className="truncate">All favorites</span>
                    </span>
                    <span className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                        {totalCount}
                    </span>
                </button>

                {folders.map((folder) => {
                    const active = selectedFolderId === folder.id;
                    return (
                        <div key={folder.id} className="flex items-center gap-1">
                            <button
                                type="button"
                                onClick={() => onSelectFolder(folder.id)}
                                className={[
                                    'flex-1 min-w-0 h-9 px-2.5 rounded-[var(--app-radius-md)] flex items-center justify-between text-[length:var(--app-text-sm)] font-medium transition-colors cursor-pointer',
                                    active
                                        ? 'sv-selected-surface'
                                        : 'text-[var(--app-heading-color)] hover:bg-[var(--app-card-hover-bg)]',
                                ].join(' ')}
                            >
                                <span className="inline-flex items-center gap-2 min-w-0">
                                    <Folder className="w-4 h-4 shrink-0" aria-hidden="true" />
                                    <span className="truncate">{folder.name}</span>
                                </span>
                                <span className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                                    {folderCounts[folder.id] ?? 0}
                                </span>
                            </button>
                            <button
                                type="button"
                                aria-label={`Delete folder ${folder.name}`}
                                onClick={() => onDeleteFolder(folder.id)}
                                className="w-8 h-8 rounded-[var(--app-radius-md)] inline-flex items-center justify-center text-[var(--app-muted-color)] hover:text-[var(--app-danger-text)] hover:bg-[var(--app-danger-surface)] cursor-pointer"
                            >
                                <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                            </button>
                        </div>
                    );
                })}
            </div>

            <form onSubmit={handleAdd} className="flex items-center gap-1.5 pt-2 border-t border-[var(--app-separator)]">
                <input
                    type="text"
                    value={newFolderName}
                    onChange={(e) => setNewFolderName(e.target.value)}
                    placeholder="New folder…"
                    aria-label="New favorite folder name"
                    className="flex-1 min-w-0 h-8 px-2.5 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-xs)] text-[var(--app-heading-color)] placeholder:text-[var(--app-muted-color)]"
                />
                <Button
                    type="submit"
                    size="icon"
                    variant="secondary"
                    aria-label="Create folder"
                    disabled={!newFolderName.trim()}
                >
                    <FolderPlus className="w-3.5 h-3.5" />
                </Button>
            </form>
        </aside>
    );
}
