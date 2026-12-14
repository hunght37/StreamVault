import { Film } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { CoverSize } from '../../types';

export interface CoverGridCardProps {
    title: string;
    subtitle?: string;
    posterUrl?: string;
    coverSize?: CoverSize;
    showTitle?: boolean;
    progressPercent?: number;
    topLeftBadge?: ReactNode;
    topRightBadge?: ReactNode;
    selected?: boolean;
    onClick?: () => void;
    onContextMenu?: (event: React.MouseEvent<HTMLButtonElement>) => void;
    className?: string;
}

const CARD_WIDTH_HINT: Record<CoverSize, string> = {
    small: 'min-w-[128px]',
    medium: 'min-w-[156px]',
    large: 'min-w-[192px]',
};

export function CoverGridCard({
    title,
    subtitle,
    posterUrl,
    coverSize = 'medium',
    showTitle = true,
    progressPercent,
    topLeftBadge,
    topRightBadge,
    selected = false,
    onClick,
    onContextMenu,
    className = '',
}: CoverGridCardProps) {
    const [imgFailed, setImgFailed] = useState(false);
    const hasPoster = Boolean(posterUrl && posterUrl.trim() && !imgFailed);
    const clampedProgress =
        typeof progressPercent === 'number' && Number.isFinite(progressPercent)
            ? Math.max(0, Math.min(100, progressPercent))
            : null;

    return (
        <button
            type="button"
            data-cover-size={coverSize}
            aria-label={title}
            aria-pressed={selected || undefined}
            onClick={onClick}
            onContextMenu={onContextMenu}
            className={[
                'sv-card-focus-ring group relative flex flex-col text-left rounded-[var(--app-radius-xl)] p-1.5 transition-colors cursor-pointer bg-transparent hover:bg-[var(--app-card-hover-bg)]',
                CARD_WIDTH_HINT[coverSize],
                selected ? 'sv-selected-surface' : '',
                className,
            ].join(' ')}
        >
            <div className="relative w-full aspect-[2/3] overflow-hidden rounded-[var(--app-radius-lg)] bg-[var(--app-widget-bg)]">
                {hasPoster ? (
                    <img
                        src={posterUrl}
                        alt=""
                        loading="lazy"
                        onError={() => setImgFailed(true)}
                        className="w-full h-full object-cover"
                    />
                ) : (
                    <div className="w-full h-full flex items-center justify-center text-[var(--app-muted-color)]">
                        <Film className="w-8 h-8 opacity-60" aria-hidden="true" />
                    </div>
                )}

                {topLeftBadge ? (
                    <div className="absolute top-2 left-2">{topLeftBadge}</div>
                ) : null}
                {topRightBadge ? (
                    <div className="absolute top-2 right-2">{topRightBadge}</div>
                ) : null}

                {!showTitle ? (
                    <div className="cover-title-overlay opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100 transition-opacity absolute inset-x-0 bottom-0 p-2.5 bg-gradient-to-t from-black/90 via-black/60 to-transparent">
                        <div className="text-[length:var(--app-text-sm)] font-semibold text-white line-clamp-2">
                            {title}
                        </div>
                        {subtitle ? (
                            <div className="mt-0.5 text-[length:var(--app-text-2xs)] text-white/75 truncate">
                                {subtitle}
                            </div>
                        ) : null}
                    </div>
                ) : null}

                {clampedProgress !== null && clampedProgress > 0 ? (
                    <div
                        className="absolute inset-x-0 bottom-0 h-1 bg-black/50"
                        aria-hidden="true"
                    >
                        <div
                            className="h-full bg-[var(--app-progress-color)]"
                            style={{ width: `${clampedProgress}%` }}
                        />
                    </div>
                ) : null}
            </div>

            {showTitle ? (
                <div className="mt-2 px-0.5 min-w-0">
                    <div className="text-[length:var(--app-text-sm)] font-semibold text-[var(--app-heading-color)] truncate">
                        {title}
                    </div>
                    {subtitle ? (
                        <div className="mt-0.5 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] truncate">
                            {subtitle}
                        </div>
                    ) : null}
                </div>
            ) : null}
        </button>
    );
}
