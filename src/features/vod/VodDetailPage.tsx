import { ArrowLeft, Download, Heart, Play, Star } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import {
    downloadEnqueue,
    getPlaylist,
    getVodAlternatives,
    recordRecentlyViewed,
    toggleFavorite,
} from '../../ipc/tauriBridge';
import {
    useDownloadsStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { ContentRow, Playlist, VodAlternativeSource } from '../../types';
import { resolveAlternativeVodUrl } from '../player/useVodAutoFailover';
import { MultiSourceMenu } from './MultiSourceMenu';
import { TrailerBackdrop } from './TrailerBackdrop';
import { VodCastGrid } from './VodCastGrid';
import { useVodDetails } from './useVodDetails';
import {
    buildDownloadMetadataSnapshot,
    formatRuntimeSeconds,
} from './vodHelpers';

export interface VodDetailPageProps {
    item: ContentRow;
    playlist: Playlist;
    onBack?: () => void;
    onSelectActor?: (personId: number) => void;
    onSwitchSource?: (alt: VodAlternativeSource) => void;
}

export function VodDetailPage({
    item,
    playlist,
    onBack,
    onSelectActor,
    onSwitchSource,
}: VodDetailPageProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const upsertDownload = useDownloadsStore((s) => s.upsertItemLocal);
    const pushToast = useToastStore((s) => s.pushToast);
    const playlists = useSourcesStore((s) => s.playlists);

    const [activeItem, setActiveItem] = useState(item);
    const [activePlaylist, setActivePlaylist] = useState(playlist);
    const [busyAction, setBusyAction] = useState(false);

    useEffect(() => {
        setActiveItem(item);
        setActivePlaylist(playlist);
    }, [item, playlist]);

    const {
        plot,
        trailerUrl,
        backdropUrl,
        posterUrl,
        castList,
        runtimeLabel,
        resumeSeconds,
        isFavorite,
        setIsFavorite,
        loading,
        resolveStreamUrl,
    } = useVodDetails(activeItem, activePlaylist);

    const tryAlternativePlayback = async (fromStart: boolean): Promise<boolean> => {
        if (!settings.vodAutoFailover) {
            return false;
        }
        try {
            const alternatives = await getVodAlternatives({
                title: activeItem.title,
                tmdbId: activeItem.tmdbId,
                excludePlaylistId: activePlaylist._id,
            });
            for (const alt of alternatives) {
                const altPl =
                    playlists.find((p) => p._id === alt.playlistId) ??
                    (await getPlaylist(alt.playlistId).catch(() => null));
                const resolvedAlt = await resolveAlternativeVodUrl(
                    altPl,
                    alt
                ).catch(() => null);
                if (!resolvedAlt?.url) {
                    continue;
                }
                void recordRecentlyViewed(alt.contentId, alt.playlistId).catch(
                    () => {}
                );
                pushToast({
                    message: `${alt.playlistTitle || alt.title}`,
                    variant: 'info',
                });
                requestPlayback({
                    streamUrl: resolvedAlt.url,
                    title: alt.title || activeItem.title,
                    headers: resolvedAlt.headers,
                    isLive: false,
                    startTimeSeconds: fromStart ? 0 : resumeSeconds,
                    playlistId: alt.playlistId,
                    contentId: alt.contentId,
                    xtreamId: alt.xtreamId,
                    contentType: 'vod',
                    posterUrl,
                });
                return true;
            }
        } catch {
            // Fall back to reporting the primary playback failure
        }
        return false;
    };

    const handlePlay = async (fromStart = false) => {
        setBusyAction(true);
        try {
            const resolved = await resolveStreamUrl();
            if (!resolved?.url) {
                if (await tryAlternativePlayback(fromStart)) {
                    return;
                }
                pushToast({
                    message: t('EMBEDDED_MPV.PLAYER.PLAYBACK_FAILED'),
                    variant: 'danger',
                });
                return;
            }
            void recordRecentlyViewed(activeItem.id, activePlaylist._id).catch(
                () => {}
            );
            requestPlayback({
                streamUrl: resolved.url,
                title: activeItem.title,
                headers: resolved.headers,
                isLive: false,
                startTimeSeconds: fromStart ? 0 : resumeSeconds,
                playlistId: activePlaylist._id,
                contentId: activeItem.id,
                xtreamId: activeItem.xtreamId,
                contentType: 'vod',
                posterUrl,
            });
        } catch (err) {
            if (await tryAlternativePlayback(fromStart)) {
                return;
            }
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusyAction(false);
        }
    };

    const handleDownload = async () => {
        setBusyAction(true);
        try {
            const resolved = await resolveStreamUrl();
            if (!resolved?.url) {
                pushToast({
                    message: t('EMBEDDED_MPV.PLAYER.PLAYBACK_FAILED'),
                    variant: 'danger',
                });
                return;
            }
            const itemRes = await downloadEnqueue({
                playlistId: activePlaylist._id,
                xtreamId: activeItem.xtreamId,
                contentType: 'vod',
                title: activeItem.title,
                url: resolved.url,
                posterUrl: activeItem.posterUrl,
                requestHeaders: resolved.headers,
                metadataSnapshot: buildDownloadMetadataSnapshot({
                    language: settings.language,
                    mediaKind: 'movie',
                    title: activeItem.title,
                    originalTitle: activeItem.originalTitle,
                    plot,
                    year: activeItem.releaseYear,
                    posterUrl: activeItem.posterUrl,
                    backdropUrl,
                    tmdbId: activeItem.tmdbId,
                }),
            });
            upsertDownload(itemRes);
            pushToast({
                message: `${t('DOWNLOADS.DOWNLOAD')}: ${activeItem.title}`,
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusyAction(false);
        }
    };

    const handleToggleFavorite = async () => {
        try {
            const next = await toggleFavorite(activeItem.id, activePlaylist._id);
            setIsFavorite(next);
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const handleSelectAlternative = (alt: VodAlternativeSource) => {
        if (onSwitchSource) {
            onSwitchSource(alt);
            return;
        }
        const nextPl = playlists.find((p) => p._id === alt.playlistId);
        if (nextPl) {
            setActivePlaylist(nextPl);
            setActiveItem({
                ...activeItem,
                id: alt.contentId,
                xtreamId: alt.xtreamId,
                title: alt.title,
                directSource: alt.streamUrl ?? activeItem.directSource,
            });
        }
    };

    return (
        <div className="h-full overflow-y-auto bg-[var(--app-content-bg)] text-[var(--app-heading-color)]">
            <section className="relative px-6 pt-5 pb-8 border-b border-[var(--app-separator)]">
                <TrailerBackdrop
                    trailerUrl={trailerUrl}
                    backdropUrl={backdropUrl}
                    posterUrl={posterUrl}
                    enabled={settings.detailTrailerBackdrop}
                    title={activeItem.title}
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
                        <div className="w-44 shrink-0 aspect-[2/3] rounded-[var(--app-radius-xl)] overflow-hidden bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)]">
                            {posterUrl ? (
                                <img
                                    src={posterUrl}
                                    alt={activeItem.title}
                                    className="w-full h-full object-cover"
                                />
                            ) : null}
                        </div>

                        <div className="flex-1 min-w-0">
                            <h1 className="m-0 text-[length:var(--app-text-display-sm)] font-bold text-[var(--app-heading-color)]">
                                {activeItem.title}
                            </h1>
                            <div className="mt-2 flex flex-wrap items-center gap-3 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                                {activeItem.releaseYear ? (
                                    <span>{activeItem.releaseYear}</span>
                                ) : null}
                                {runtimeLabel ? <span>{runtimeLabel}</span> : null}
                                {activeItem.rating ? (
                                    <span className="inline-flex items-center gap-1 text-[var(--app-rating-color)] font-semibold">
                                        <Star className="w-3.5 h-3.5 fill-current" />
                                        {activeItem.rating}
                                    </span>
                                ) : null}
                            </div>

                            {plot ? (
                                <p className="mt-4 text-[length:var(--app-text-md)] text-[var(--app-body-color)] leading-relaxed max-w-3xl">
                                    {plot}
                                </p>
                            ) : null}

                            <div className="mt-6 flex flex-wrap items-center gap-2.5">
                                <Button
                                    variant="cta"
                                    size="md"
                                    disabled={busyAction}
                                    leftIcon={<Play className="w-4 h-4 fill-current" />}
                                    onClick={() => void handlePlay(false)}
                                >
                                    {resumeSeconds > 30
                                        ? `${t('EMBEDDED_MPV.PLAYER.PLAY')} (${formatRuntimeSeconds(resumeSeconds)})`
                                        : t('EMBEDDED_MPV.PLAYER.PLAY')}
                                </Button>

                                <Button
                                    variant="secondary"
                                    size="md"
                                    disabled={busyAction}
                                    leftIcon={<Download className="w-4 h-4" />}
                                    onClick={() => void handleDownload()}
                                >
                                    {t('DOWNLOADS.DOWNLOAD')}
                                </Button>

                                <Button
                                    variant={isFavorite ? 'primary' : 'secondary'}
                                    size="md"
                                    aria-pressed={isFavorite}
                                    leftIcon={
                                        <Heart
                                            className={`w-4 h-4 ${isFavorite ? 'fill-current' : ''}`}
                                        />
                                    }
                                    onClick={() => void handleToggleFavorite()}
                                >
                                    {isFavorite
                                        ? t('CHANNELS.REMOVE_FAVORITE')
                                        : t('CHANNELS.ADD_FAVORITE')}
                                </Button>

                                <MultiSourceMenu
                                    title={activeItem.title}
                                    tmdbId={activeItem.tmdbId}
                                    year={activeItem.releaseYear}
                                    currentPlaylistId={activePlaylist._id}
                                    currentContentId={activeItem.id}
                                    currentPlaylistTitle={activePlaylist.title}
                                    currentPortalType={activePlaylist.type}
                                    onSelectAlternative={handleSelectAlternative}
                                />
                            </div>
                        </div>
                    </div>
                </div>
            </section>

            {loading ? (
                <StateView kind="loading" title={t('LOADING')} />
            ) : (
                <VodCastGrid cast={castList} onSelectActor={onSelectActor} />
            )}
        </div>
    );
}
