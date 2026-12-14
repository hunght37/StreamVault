import { Heart, Play, Search } from 'lucide-react';
import { Button } from '../../components/ui';
import type { GlobalSearchResult } from '../../types';

export interface SearchResultCardProps {
    item: GlobalSearchResult;
    isFavorite: boolean;
    onPlay: (item: GlobalSearchResult) => void;
    onToggleFavorite: (item: GlobalSearchResult) => void;
}

export function SearchResultCard({
    item,
    isFavorite,
    onPlay,
    onToggleFavorite,
}: SearchResultCardProps) {
    return (
        <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-3 flex items-center gap-3">
            <div className="w-12 h-14 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] overflow-hidden shrink-0 flex items-center justify-center">
                {item.posterUrl ? (
                    <img
                        src={item.posterUrl}
                        alt=""
                        loading="lazy"
                        className="w-full h-full object-cover"
                    />
                ) : (
                    <Search
                        className="w-4 h-4 text-[var(--app-muted-color)]"
                        aria-hidden="true"
                    />
                )}
            </div>
            <div className="flex-1 min-w-0">
                <div className="text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)] truncate">
                    {item.title}
                </div>
                <div className="mt-0.5 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] truncate">
                    {item.playlistName} · {item.sourceType} · {item.contentType}
                </div>
            </div>
            <div className="flex items-center gap-1 shrink-0">
                {typeof item.contentId === 'number' ? (
                    <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Toggle favorite for ${item.title}`}
                        onClick={() => onToggleFavorite(item)}
                    >
                        <Heart
                            className={[
                                'w-4 h-4',
                                isFavorite
                                    ? 'fill-[var(--app-selection-color)] text-[var(--app-selection-color)]'
                                    : '',
                            ].join(' ')}
                        />
                    </Button>
                ) : null}
                <Button
                    size="icon"
                    variant="secondary"
                    aria-label={`Play ${item.title}`}
                    onClick={() => onPlay(item)}
                >
                    <Play className="w-4 h-4" />
                </Button>
            </div>
        </div>
    );
}
