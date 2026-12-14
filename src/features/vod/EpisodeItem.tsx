import { Download, Play } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import type { PlaybackPositionRow } from '../../types';
import type { NormalizedSeriesEpisode } from './types';
import { formatRuntimeSeconds } from './vodHelpers';

export interface EpisodeItemProps {
    episode: NormalizedSeriesEpisode;
    position?: PlaybackPositionRow | null;
    busy?: boolean;
    onPlay: (episode: NormalizedSeriesEpisode, resumeSeconds: number) => void;
    onDownload: (episode: NormalizedSeriesEpisode) => void;
}

export function EpisodeItem({
    episode,
    position,
    busy = false,
    onPlay,
    onDownload,
}: EpisodeItemProps) {
    const { t } = useTranslation();

    const posSeconds = position?.positionSeconds ?? 0;
    const durSeconds = position?.durationSeconds ?? 0;
    const progressPct =
        posSeconds > 0 && durSeconds > 0
            ? Math.min(100, Math.round((posSeconds / durSeconds) * 100))
            : posSeconds > 30
              ? 15
              : 0;

    const seasonLabel = episode.seasonUnknown
        ? `E${String(episode.episodeNumber).padStart(2, '0')}`
        : `S${String(episode.seasonNumber).padStart(2, '0')}E${String(episode.episodeNumber).padStart(2, '0')}`;

    return (
        <div
            data-testid={`episode-item-${episode.id}`}
            className="flex flex-col sm:flex-row sm:items-center gap-3 p-3 rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] hover:bg-[var(--app-card-hover-bg)] transition-colors"
        >
            <div className="relative w-32 aspect-video rounded-[var(--app-radius-md)] overflow-hidden bg-[var(--app-content-bg)] shrink-0">
                {episode.stillUrl ? (
                    <img
                        src={episode.stillUrl}
                        alt=""
                        loading="lazy"
                        className="w-full h-full object-cover"
                    />
                ) : null}
                {progressPct > 0 ? (
                    <div
                        className="absolute inset-x-0 bottom-0 h-1 bg-black/60"
                        aria-hidden="true"
                    >
                        <div
                            className="h-full bg-[var(--app-progress-color)]"
                            style={{ width: `${progressPct}%` }}
                        />
                    </div>
                ) : null}
            </div>

            <div className="flex-1 min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                    <span className="sv-mono text-[length:var(--app-text-xs)] font-semibold text-[var(--app-selection-text-color)]">
                        {seasonLabel}
                    </span>
                    <h4 className="m-0 text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)] truncate">
                        {episode.title}
                    </h4>
                    {episode.duration ? (
                        <span className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                            {episode.duration}
                        </span>
                    ) : null}
                    {posSeconds > 30 ? (
                        <span
                            data-testid={`resume-badge-${episode.id}`}
                            className="px-2 py-0.5 rounded-[var(--app-radius-full)] bg-[var(--app-selection-surface)] text-[var(--app-selection-text-color)] text-[length:var(--app-text-2xs)] font-semibold"
                        >
                            {progressPct >= 90
                                ? t('WORKSPACE.DASHBOARD.PERCENT_WATCHED', {
                                      value: progressPct,
                                  })
                                : formatRuntimeSeconds(posSeconds)}
                        </span>
                    ) : null}
                </div>
                {episode.plot ? (
                    <p className="mt-1 mb-0 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] line-clamp-2">
                        {episode.plot}
                    </p>
                ) : null}
            </div>

            <div className="flex items-center gap-2 shrink-0">
                <Button
                    variant="primary"
                    size="sm"
                    disabled={busy}
                    leftIcon={<Play className="w-3.5 h-3.5 fill-current" />}
                    onClick={() => onPlay(episode, posSeconds)}
                >
                    {t('EMBEDDED_MPV.PLAYER.PLAY')}
                </Button>
                <Button
                    variant="secondary"
                    size="sm"
                    disabled={busy}
                    aria-label={`${t('DOWNLOADS.DOWNLOAD')} ${episode.title}`}
                    leftIcon={<Download className="w-3.5 h-3.5" />}
                    onClick={() => onDownload(episode)}
                >
                    {t('DOWNLOADS.DOWNLOAD')}
                </Button>
            </div>
        </div>
    );
}
