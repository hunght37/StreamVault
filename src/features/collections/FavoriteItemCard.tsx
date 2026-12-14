import { ArrowDown, ArrowUp, Play, Trash2 } from 'lucide-react';
import { Button, CoverGridCard } from '../../components/ui';
import type { CoverSize, FavoriteRow } from '../../types';
import type { FavoriteFolder } from './FavoriteFoldersPanel';

export interface FavoriteItemCardProps {
    row: FavoriteRow;
    index: number;
    total: number;
    coverSize: CoverSize;
    showCoverTitles: boolean;
    folders: FavoriteFolder[];
    assignedFolder: string;
    onDragStart: (favoriteId: number) => void;
    onDropOn: (favoriteId: number) => void;
    onMove: (favoriteId: number, delta: -1 | 1) => void;
    onPlay: (row: FavoriteRow) => void;
    onAssignFolder: (favoriteId: number, folderId: string) => void;
    onRemove: (row: FavoriteRow) => void;
}

export function FavoriteItemCard({
    row,
    index,
    total,
    coverSize,
    showCoverTitles,
    folders,
    assignedFolder,
    onDragStart,
    onDropOn,
    onMove,
    onPlay,
    onAssignFolder,
    onRemove,
}: FavoriteItemCardProps) {
    return (
        <div
            draggable
            onDragStart={() => onDragStart(row.favoriteId)}
            onDragOver={(e) => e.preventDefault()}
            onDrop={() => onDropOn(row.favoriteId)}
            className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-2.5 flex flex-col gap-2"
        >
            <CoverGridCard
                title={row.title}
                subtitle={`${row.playlistName} · ${row.type}`}
                posterUrl={row.posterUrl}
                coverSize={coverSize}
                showTitle={showCoverTitles}
                onClick={() => onPlay(row)}
                topRightBadge={
                    <span className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] font-semibold uppercase bg-black/70 text-white">
                        {row.type}
                    </span>
                }
            />

            <div className="flex items-center justify-between gap-1.5 px-1">
                <div className="flex items-center gap-1">
                    <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Move ${row.title} up`}
                        disabled={index === 0}
                        onClick={() => onMove(row.favoriteId, -1)}
                    >
                        <ArrowUp className="w-3.5 h-3.5" />
                    </Button>
                    <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Move ${row.title} down`}
                        disabled={index === total - 1}
                        onClick={() => onMove(row.favoriteId, 1)}
                    >
                        <ArrowDown className="w-3.5 h-3.5" />
                    </Button>
                    <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Play ${row.title}`}
                        onClick={() => onPlay(row)}
                    >
                        <Play className="w-3.5 h-3.5" />
                    </Button>
                </div>

                <div className="flex items-center gap-1">
                    {folders.length > 0 ? (
                        <select
                            aria-label={`Assign folder for ${row.title}`}
                            value={assignedFolder}
                            onChange={(e) => onAssignFolder(row.favoriteId, e.target.value)}
                            className="h-7 max-w-[110px] px-1.5 rounded-[var(--app-radius-sm)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-2xs)] text-[var(--app-heading-color)]"
                        >
                            <option value="all">No folder</option>
                            {folders.map((f) => (
                                <option key={f.id} value={f.id}>
                                    {f.name}
                                </option>
                            ))}
                        </select>
                    ) : null}

                    <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Remove ${row.title} from favorites`}
                        onClick={() => onRemove(row)}
                    >
                        <Trash2 className="w-3.5 h-3.5 text-[var(--app-danger-text)]" />
                    </Button>
                </div>
            </div>
        </div>
    );
}
