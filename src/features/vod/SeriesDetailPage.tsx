import { ArrowLeft, Heart, Star } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import {
    downloadEnqueue,
    recordRecentlyViewed,
    toggleFavorite,
} from '../../ipc/tauriBridge';
import {
    useDownloadsStore,
    usePlayerStore,
    useSettingsStore,
    useToastStore,
} from '../../state';
import type { ContentRow, Playlist } from '../../types';
import { EpisodeItem } from './EpisodeItem';
import { TrailerBackdrop } from './TrailerBackdrop';
import type { NormalizedSeriesEpisode } from './types';
import { useSeriesLoader } from './useSeriesLoader';
import { buildDownloadMetadataSnapshot } from './vodHelpers';

export interface SeriesDetailPageProps {
    item: ContentRow;
    playlist: Playlist;
    rawStalkerItem?: Record<string, unknown>;
    onBack?: () => void;
    onSelectActor?: (personId: number) => void;
}

export function SeriesDetailPage({
    item,
    playlist,
    rawStalkerItem,
    onBack,
}: SeriesDetailPageProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const upsertDownload = useDownloadsStore((s) => s.upsertItemLocal);
    const pushToast = useToastStore((s) => s.pushToast);

    const [busyEpisodeId, setBusyEpisodeId] = useState<string | null>(null);

    const {
        seriesData,
        setSelectedSeasonKey,
        activeSeason,
        positions,
        backdropUrl,
        posterUrl,
        plot,
        isFavorite,
        setIsFavorite,
        loading,
        error,
        loadSeries,
        resolveEpisodeStream,
    } = useSeriesLoader(item, playlist, rawStalkerItem);

    const handlePlayEpisode = async (
        ep: NormalizedSeriesEpisode,
        resumeSeconds: number
    ) => {
        setBusyEpisodeId(ep.id);
        try {
            const resolved = await resolveEpisodeStream(ep);
            if (!resolved?.url) {
                pushToast({
                    message: t('EMBEDDED_MPV.PLAYER.PLAYBACK_FAILED'),
                    variant: 'danger',
                });
                return;
            }
            void recordRecentlyViewed(item.id, playlist._id).catch(() => {});
            const epXtreamId =
                ep.xtreamEpisodeId ??
                (Number(ep.id) > 0 ? Number(ep.id) : ep.episodeNumber);
            requestPlayback({
                streamUrl: resolved.url,
                title: `${item.title} · ${ep.title}`,
                headers: resolved.headers,
                isLive: false,
                startTimeSeconds: resumeSeconds,
                playlistId: playlist._id,
                contentId: item.id,
                xtreamId: epXtreamId,
                contentType: 'episode',
                posterUrl,
                seriesId: item.xtreamId,
                seasonNumber: ep.seasonNumber,
                episodeNumber: ep.episodeNumber,
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusyEpisodeId(null);
        }
    };

    const handleDownloadEpisode = async (ep: NormalizedSeriesEpisode) => {
        setBusyEpisodeId(ep.id);
        try {
            const resolved = await resolveEpisodeStream(ep);
            if (!resolved?.url) {
                pushToast({
                    message: t('EMBEDDED_MPV.PLAYER.PLAYBACK_FAILED'),
                    variant: 'danger',
                });
                return;
            }
            const epXtreamId =
                ep.xtreamEpisodeId ??
                (Number(ep.id) > 0 ? Number(ep.id) : ep.episodeNumber);
            const created = await downloadEnqueue({
                playlistId: playlist._id,
                xtreamId: epXtreamId,
                contentType: 'episode',
                seriesXtreamId: item.xtreamId,
                seasonNumber: ep.seasonNumber,
                episodeNumber: ep.episodeNumber,
                episodeIdentityScope: ep.seasonUnknown ? 'season-unknown' : 'standard',
                title: `${item.title} - S${String(ep.seasonNumber).padStart(2, '0')}E${String(ep.episodeNumber).padStart(2, '0')} - ${ep.title}`,
                url: resolved.url,
                posterUrl: item.posterUrl,
                requestHeaders: resolved.headers,
                metadataSnapshot: buildDownloadMetadataSnapshot({
                    language: settings.language,
                    mediaKind: 'series',
                    title: item.title,
                    plot: seriesData?.plot,
                    posterUrl: item.posterUrl,
                    backdropUrl: seriesData?.backdropUrl,
                    tmdbId: item.tmdbId ?? seriesData?.tmdbId,
                    episode: {
                        seasonUnknown: ep.seasonUnknown,
                        title: ep.title,
                        plot: ep.plot,
                        stillUrl: ep.stillUrl,
                        seasonNumber: ep.seasonNumber,
                        episodeNumber: ep.episodeNumber,
                    },
                }),
            });
            upsertDownload(created);
            pushToast({
                message: `${t('DOWNLOADS.DOWNLOAD')}: ${ep.title}`,
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusyEpisodeId(null);
        }
    };

    return (
        <div className="h-full overflow-y-auto bg-[var(--app-content-bg)] text-[var(--app-heading-color)]">
            <section className="relative px-6 pt-5 pb-7 border-b border-[var(--app-separator)]">
                <TrailerBackdrop
                    backdropUrl={backdropUrl}
                    posterUrl={posterUrl}
                    enabled={settings.detailTrailerBackdrop}
                    title={item.title}
                />
                <div className="relative z-10 max-w-5xl mx-auto">
                    {onBack ? (
                        <Button
                            variant="ghost"
                            size="sm"
                            leftIcon={<ArrowLeft className="w-4 h-4" />}
                            onClick={onBack}
                            className="mb-4"
                        >
                            {t('BACK')}
                        </Button>
                    ) : null}

                    <div className="flex flex-col md:flex-row gap-6 items-start">
                        <div className="w-40 shrink-0 aspect-[2/3] rounded-[var(--app-radius-xl)] overflow-hidden bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)]">
                            {posterUrl ? (
                                <img
                                    src={posterUrl}
                                    alt={item.title}
                                    className="w-full h-full object-cover"
                                />
                            ) : null}
                        </div>

                        <div className="flex-1 min-w-0">
                            <h1 className="m-0 text-[length:var(--app-text-display-sm)] font-bold text-[var(--app-heading-color)]">
                                {seriesData?.title ?? item.title}
                            </h1>
                            <div className="mt-2 flex flex-wrap items-center gap-3 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                                {item.releaseYear ? <span>{item.releaseYear}</span> : null}
                                {seriesData?.rating || item.rating ? (
                                    <span className="inline-flex items-center gap-1 text-[var(--app-rating-color)] font-semibold">
                                        <Star className="w-3.5 h-3.5 fill-current" />
                                        {seriesData?.rating ?? item.rating}
                                    </span>
                                ) : null}
                                {seriesData ? (
                                    <span>{seriesData.seasons.length} seasons</span>
                                ) : null}
                            </div>
                            {plot ? (
                                <p className="mt-3 text-[length:var(--app-text-sm)] text-[var(--app-body-color)] leading-relaxed max-w-3xl">
                                    {plot}
                                </p>
                            ) : null}
                            <div className="mt-4 flex items-center gap-2">
                                <Button
                                    variant={isFavorite ? 'primary' : 'secondary'}
                                    size="sm"
                                    aria-pressed={isFavorite}
                                    leftIcon={
                                        <Heart
                                            className={`w-4 h-4 ${isFavorite ? 'fill-current' : ''}`}
                                        />
                                    }
                                    onClick={() =>
                                        void toggleFavorite(item.id, playlist._id).then(
                                            setIsFavorite
                                        )
                                    }
                                >
                                    {isFavorite
                                        ? t('CHANNELS.REMOVE_FAVORITE')
                                        : t('CHANNELS.ADD_FAVORITE')}
                                </Button>
                            </div>
                        </div>
                    </div>
                </div>
            </section>

            <section className="max-w-5xl mx-auto px-6 py-5">
                {loading ? (
                    <StateView kind="loading" title={t('LOADING')} />
                ) : error ? (
                    <StateView
                        kind="error"
                        title={t('RETRY')}
                        description={error}
                        primaryAction={{
                            label: t('RETRY'),
                            onClick: () => void loadSeries(),
                        }}
                    />
                ) : !seriesData || seriesData.seasons.length === 0 ? (
                    <StateView kind="empty" title="No seasons available" />
                ) : (
                    <>
                        <div
                            role="tablist"
                            aria-label="Seasons"
                            className="flex flex-wrap items-center gap-2 mb-4 pb-2 border-b border-[var(--app-separator)]"
                        >
                            {seriesData.seasons.map((season) => {
                                const active =
                                    season.seasonKey === activeSeason?.seasonKey;
                                const label = season.isExtras
                                    ? 'Extras'
                                    : season.seasonUnknown
                                      ? season.name || 'Episodes'
                                      : season.name;
                                return (
                                    <button
                                        key={season.seasonKey}
                                        type="button"
                                        role="tab"
                                        aria-selected={active}
                                        data-season-number={season.seasonNumber}
                                        data-season-unknown={
                                            season.seasonUnknown || undefined
                                        }
                                        onClick={() =>
                                            setSelectedSeasonKey(season.seasonKey)
                                        }
                                        className={[
                                            'sv-no-drag px-3.5 py-1.5 rounded-[var(--app-radius-lg)] text-[length:var(--app-text-sm)] font-semibold cursor-pointer transition-colors',
                                            active
                                                ? 'bg-[var(--app-selection-surface)] text-[var(--app-selection-text-color)] border border-[var(--app-selection-border)]'
                                                : 'bg-[var(--app-widget-bg)] text-[var(--app-body-color)] hover:text-[var(--app-heading-color)]',
                                        ].join(' ')}
                                    >
                                        {label} ({season.episodes.length})
                                    </button>
                                );
                            })}
                        </div>

                        <div className="space-y-2.5">
                            {activeSeason?.episodes.map((ep) => (
                                <EpisodeItem
                                    key={ep.id}
                                    episode={ep}
                                    position={positions[ep.id]}
                                    busy={busyEpisodeId === ep.id}
                                    onPlay={handlePlayEpisode}
                                    onDownload={handleDownloadEpisode}
                                />
                            ))}
                        </div>
                    </>
                )}
            </section>
        </div>
    );
}
