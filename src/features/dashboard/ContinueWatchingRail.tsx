import { useTranslation } from 'react-i18next';
import { CoverGridCard } from '../../components/ui';
import type { ContinueWatchingItem, CoverSize } from '../../types';
import { useArtworkUrl } from './useArtworkUrl';

export interface ContinueWatchingRailProps {
    items: ContinueWatchingItem[];
    coverSize: CoverSize;
    showCoverTitles: boolean;
    onSelect: (item: ContinueWatchingItem) => void;
}

function ContinueWatchingCard({
    item,
    coverSize,
    showCoverTitles,
    onSelect,
}: {
    item: ContinueWatchingItem;
    coverSize: CoverSize;
    showCoverTitles: boolean;
    onSelect: (item: ContinueWatchingItem) => void;
}) {
    const { t } = useTranslation();
    const posterUrl = useArtworkUrl(item.posterUrl ?? item.backdropUrl);
    const duration = item.durationSeconds ?? 0;
    const progressPercent =
        duration > 0
            ? Math.min(100, Math.max(0, (item.positionSeconds / duration) * 100))
            : undefined;
    const remainingMinutes =
        duration > item.positionSeconds
            ? Math.max(1, Math.ceil((duration - item.positionSeconds) / 60))
            : null;
    const subtitle =
        remainingMinutes !== null
            ? t('WORKSPACE.DASHBOARD.REMAINING_MINUTES', { minutes: remainingMinutes })
            : item.playlistName;

    return (
        <CoverGridCard
            title={item.title ?? `#${item.contentXtreamId}`}
            subtitle={subtitle}
            posterUrl={posterUrl}
            coverSize={coverSize}
            showTitle={showCoverTitles}
            progressPercent={progressPercent}
            onClick={() => onSelect(item)}
            className="w-[var(--cover-rail-width)] shrink-0"
        />
    );
}

export function ContinueWatchingRail({
    items,
    coverSize,
    showCoverTitles,
    onSelect,
}: ContinueWatchingRailProps) {
    const { t } = useTranslation();
    if (items.length === 0) {
        return null;
    }

    return (
        <section data-rail="continueWatching" className="flex flex-col gap-3">
            <h3 className="m-0 text-[length:var(--app-text-lg)] font-semibold text-[var(--app-heading-color)]">
                {t('WORKSPACE.DASHBOARD.CONTINUE_WATCHING')}
            </h3>
            <div className="flex gap-[var(--cover-gap)] overflow-x-auto pb-2">
                {items.map((item) => (
                    <ContinueWatchingCard
                        key={`${item.playlistId}:${item.contentType}:${item.contentXtreamId}`}
                        item={item}
                        coverSize={coverSize}
                        showCoverTitles={showCoverTitles}
                        onSelect={onSelect}
                    />
                ))}
            </div>
        </section>
    );
}
