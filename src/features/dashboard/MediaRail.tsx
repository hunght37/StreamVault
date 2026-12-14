import type { ReactNode } from 'react';
import { CoverGridCard } from '../../components/ui';
import type { CoverSize } from '../../types';
import { useArtworkUrl } from './useArtworkUrl';

export interface MediaRailCardItem {
    id: string;
    title: string;
    subtitle?: string;
    posterUrl?: string;
    badge?: string;
    progressPercent?: number;
    onClick: () => void;
}

export interface MediaRailProps {
    railId: string;
    title: string;
    items: MediaRailCardItem[];
    coverSize: CoverSize;
    showCoverTitles: boolean;
    headerAction?: ReactNode;
}

function MediaRailCard({
    item,
    coverSize,
    showCoverTitles,
}: {
    item: MediaRailCardItem;
    coverSize: CoverSize;
    showCoverTitles: boolean;
}) {
    const posterUrl = useArtworkUrl(item.posterUrl);
    return (
        <CoverGridCard
            title={item.title}
            subtitle={item.subtitle}
            posterUrl={posterUrl}
            coverSize={coverSize}
            showTitle={showCoverTitles}
            progressPercent={item.progressPercent}
            topLeftBadge={
                item.badge ? (
                    <span className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] font-semibold bg-black/75 text-white">
                        {item.badge}
                    </span>
                ) : undefined
            }
            onClick={item.onClick}
            className="w-[var(--cover-rail-width)] shrink-0"
        />
    );
}

export function MediaRail({
    railId,
    title,
    items,
    coverSize,
    showCoverTitles,
    headerAction,
}: MediaRailProps) {
    if (items.length === 0) {
        return null;
    }

    return (
        <section data-rail={railId} className="flex flex-col gap-3">
            <div className="flex items-center justify-between gap-3">
                <h3 className="m-0 text-[length:var(--app-text-lg)] font-semibold text-[var(--app-heading-color)]">
                    {title}
                </h3>
                {headerAction}
            </div>
            <div className="flex gap-[var(--cover-gap)] overflow-x-auto pb-2">
                {items.map((item) => (
                    <MediaRailCard
                        key={item.id}
                        item={item}
                        coverSize={coverSize}
                        showCoverTitles={showCoverTitles}
                    />
                ))}
            </div>
        </section>
    );
}
