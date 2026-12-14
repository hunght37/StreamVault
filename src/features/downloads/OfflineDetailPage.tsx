import { ArrowLeft, Film, FolderOpen, Play } from 'lucide-react';
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { downloadRevealFile } from '../../ipc/tauriBridge';
import { usePlayerStore, useToastStore } from '../../state';
import type { DownloadItem, DownloadMetadataSnapshot } from '../../types';
import { formatBytes } from './DownloadLibraryGrid';

export interface OfflineDetailPageProps {
    item: DownloadItem;
    cachedPosterUrl?: string;
    onBack: () => void;
}

function parseSnapshot(raw?: string): DownloadMetadataSnapshot | null {
    if (!raw) {
        return null;
    }
    try {
        return JSON.parse(raw) as DownloadMetadataSnapshot;
    } catch {
        return null;
    }
}

/**
 * Purely offline detail view backed by `metadataSnapshot` JSON stored in SQLite.
 * Makes zero network requests.
 */
export function OfflineDetailPage({
    item,
    cachedPosterUrl,
    onBack,
}: OfflineDetailPageProps) {
    const { t } = useTranslation();
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const pushToast = useToastStore((s) => s.pushToast);

    const snapshot = useMemo(
        () => parseSnapshot(item.metadataSnapshot),
        [item.metadataSnapshot]
    );

    const displayTitle = snapshot?.title ?? item.title;
    const posterSrc = cachedPosterUrl ?? snapshot?.posterUrl ?? item.posterUrl;

    const handlePlay = () => {
        if (!item.filePath) {
            pushToast({
                message: t('DOWNLOADS.STATUS.FILE_MISSING'),
                variant: 'warning',
            });
            return;
        }
        requestPlayback({
            streamUrl: item.filePath,
            title: displayTitle,
            isLive: false,
            playlistId: item.playlistId,
            xtreamId: item.xtreamId,
            contentType: 'download',
            posterUrl: posterSrc,
        });
    };

    const handleReveal = async () => {
        if (!item.filePath) {
            return;
        }
        try {
            await downloadRevealFile(item.filePath);
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'warning',
            });
        }
    };

    return (
        <section className="h-full flex flex-col gap-5 p-5 overflow-y-auto">
            <div>
                <Button
                    size="sm"
                    variant="ghost"
                    leftIcon={<ArrowLeft className="w-4 h-4" />}
                    onClick={onBack}
                >
                    {t('BACK')}
                </Button>
            </div>

            <div className="flex flex-col md:flex-row gap-6 rounded-[var(--app-radius-3xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-5">
                <div className="w-44 shrink-0 aspect-[2/3] rounded-[var(--app-radius-xl)] overflow-hidden bg-[var(--app-content-bg)] flex items-center justify-center">
                    {posterSrc ? (
                        <img
                            src={posterSrc}
                            alt=""
                            className="w-full h-full object-cover"
                        />
                    ) : (
                        <Film className="w-10 h-10 text-[var(--app-muted-color)]" />
                    )}
                </div>

                <div className="flex-1 min-w-0 flex flex-col gap-3">
                    <div className="flex flex-wrap items-center gap-2">
                        <span className="px-2 py-0.5 rounded-[var(--app-radius-full)] text-[length:var(--app-text-2xs)] font-semibold bg-[var(--app-selection-surface)] text-[var(--app-selection-text-color)]">
                            {t('DOWNLOADS.OFFLINE_BADGE')}
                        </span>
                        {snapshot?.year ? (
                            <span className="sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                                {snapshot.year}
                            </span>
                        ) : null}
                        {snapshot?.durationMinutes ? (
                            <span className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                                {snapshot.durationMinutes} min
                            </span>
                        ) : null}
                        {typeof snapshot?.rating === 'number' ? (
                            <span className="sv-mono text-[length:var(--app-text-xs)] text-[var(--app-rating-color)]">
                                ★ {snapshot.rating.toFixed(1)}
                            </span>
                        ) : null}
                    </div>

                    <h1 className="m-0 text-[length:var(--app-text-2xl)] font-bold text-[var(--app-heading-color)]">
                        {displayTitle}
                    </h1>

                    {snapshot?.originalTitle && snapshot.originalTitle !== displayTitle ? (
                        <div className="text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                            {snapshot.originalTitle}
                        </div>
                    ) : null}

                    {snapshot?.episode ? (
                        <div className="text-[length:var(--app-text-sm)] font-medium text-[var(--app-selection-text-color)]">
                            S{String(snapshot.episode.seasonNumber).padStart(2, '0')}E
                            {String(snapshot.episode.episodeNumber).padStart(2, '0')}
                            {snapshot.episode.title ? ` — ${snapshot.episode.title}` : ''}
                        </div>
                    ) : null}

                    {snapshot?.genres && snapshot.genres.length > 0 ? (
                        <div className="flex flex-wrap gap-1.5">
                            {snapshot.genres.map((genre) => (
                                <span
                                    key={genre}
                                    className="px-2 py-0.5 rounded-[var(--app-radius-sm)] text-[length:var(--app-text-xs)] bg-[var(--app-neutral-tag-surface)] text-[var(--app-body-color)]"
                                >
                                    {genre}
                                </span>
                            ))}
                        </div>
                    ) : null}

                    {snapshot?.plot || snapshot?.episode?.plot ? (
                        <p className="m-0 text-[length:var(--app-text-sm)] text-[var(--app-body-color)] leading-relaxed">
                            {snapshot.episode?.plot ?? snapshot.plot}
                        </p>
                    ) : null}

                    {snapshot?.cast && snapshot.cast.length > 0 ? (
                        <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                            <strong className="text-[var(--app-heading-color)]">Cast:</strong>{' '}
                            {snapshot.cast.map((c) => c.name).join(', ')}
                        </div>
                    ) : null}

                    <div className="mt-2 pt-3 border-t border-[var(--app-separator)] flex flex-wrap items-center justify-between gap-3">
                        <div className="sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] truncate max-w-full">
                            {item.filePath ?? t('DOWNLOADS.STATUS.FILE_MISSING')} ·{' '}
                            {formatBytes(item.bytesDownloaded)}
                        </div>
                        <div className="flex items-center gap-2">
                            <Button
                                variant="primary"
                                leftIcon={<Play className="w-4 h-4" />}
                                onClick={handlePlay}
                            >
                                {t('DOWNLOADS.PLAY_LOCAL')}
                            </Button>
                            {item.filePath ? (
                                <Button
                                    variant="secondary"
                                    leftIcon={<FolderOpen className="w-4 h-4" />}
                                    onClick={() => void handleReveal()}
                                >
                                    {t('DOWNLOADS.REVEAL')}
                                </Button>
                            ) : null}
                        </div>
                    </div>
                </div>
            </div>
        </section>
    );
}
