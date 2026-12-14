import { ExternalLink, X } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import {
    closeExternalPlayer,
    launchExternalPlayer,
    onMpvSnapshot,
    savePlaybackPosition,
} from '../../ipc/tauriBridge';
import { usePlayerStore, useSettingsStore, useToastStore } from '../../state';
import type { ContentRow, PlaybackTarget } from '../../types';
import { toggleFullscreenAppWindow } from '../shell/windowControls';
import { FullscreenChannelDrawer } from './FullscreenChannelDrawer';
import { NativeHwndDock } from './NativeHwndDock';
import { ShakaClearKeyPlayer } from './ShakaClearKeyPlayer';
import { UpNextOverlay } from './UpNextOverlay';
import { WglCanvasStage } from './WglCanvasStage';
import { mergeTargetHeaders } from './playerHelpers';
import { resolvePlaybackEngine } from './resolvePlaybackEngine';
import { useVodAutoFailover } from './useVodAutoFailover';

export interface PlayerStageProps {
    multiviewActive?: boolean;
    nextTarget?: PlaybackTarget | null;
    onSelectLiveChannel?: (item: ContentRow) => void;
}

export function PlayerStage({
    multiviewActive = false,
    nextTarget = null,
    onSelectLiveChannel,
}: PlayerStageProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const playbackTarget = usePlayerStore((s) => s.playbackTarget);
    const playerOpen = usePlayerStore((s) => s.playerOpen);
    const snapshot = usePlayerStore((s) => s.snapshot);
    const externalSession = usePlayerStore((s) => s.externalSession);
    const closePlayback = usePlayerStore((s) => s.closePlayback);
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const updateSnapshot = usePlayerStore((s) => s.updateSnapshot);
    const setExternalSession = usePlayerStore((s) => s.setExternalSession);
    const pushToast = useToastStore((s) => s.pushToast);

    const [isFullscreen, setIsFullscreen] = useState(false);
    const [drawerOpen, setDrawerOpen] = useState(false);
    const [upNextDismissed, setUpNextDismissed] = useState(false);

    const lastSavedPosRef = useRef<number>(0);

    useEffect(() => {
        setUpNextDismissed(false);
        lastSavedPosRef.current = 0;
    }, [playbackTarget?.streamUrl]);

    useEffect(() => {
        if (!playerOpen) return;
        let unlisten: (() => void) | null = null;
        void onMpvSnapshot((snap) => {
            updateSnapshot(snap);
        }).then((fn) => {
            unlisten = fn;
        });
        return () => {
            unlisten?.();
        };
    }, [playerOpen, updateSnapshot]);

    const persistPosition = useCallback(
        (posSeconds: number, durSeconds?: number) => {
            if (
                !playbackTarget ||
                !playbackTarget.playlistId ||
                !playbackTarget.xtreamId
            ) {
                return;
            }
            if (
                playbackTarget.contentType !== 'vod' &&
                playbackTarget.contentType !== 'episode'
            ) {
                return;
            }
            if (posSeconds <= 0) return;
            void savePlaybackPosition(playbackTarget.playlistId, {
                contentXtreamId: playbackTarget.xtreamId,
                contentType: playbackTarget.contentType,
                seriesXtreamId: playbackTarget.seriesId,
                seasonNumber: playbackTarget.seasonNumber,
                episodeNumber: playbackTarget.episodeNumber,
                positionSeconds: Math.floor(posSeconds),
                durationSeconds: durSeconds ? Math.floor(durSeconds) : undefined,
            }).catch(() => {});
        },
        [playbackTarget]
    );

    useEffect(() => {
        if (!snapshot || !playbackTarget) return;
        const pos = snapshot.positionSeconds;
        if (Math.abs(pos - lastSavedPosRef.current) >= 10) {
            lastSavedPosRef.current = pos;
            persistPosition(pos, snapshot.durationSeconds);
        }
    }, [snapshot, playbackTarget, persistPosition]);

    const engine = playbackTarget
        ? resolvePlaybackEngine(playbackTarget, settings, multiviewActive)
        : null;

    const triggerVodFailover = useVodAutoFailover({
        enabled: settings.vodAutoFailover,
        playbackTarget,
        snapshot,
        requestPlayback,
        pushToast,
    });

    const externalPlayerKind = settings.player === 'vlc' ? 'vlc' : 'mpv';
    const externalExecutablePath =
        externalPlayerKind === 'vlc'
            ? settings.vlcPlayerPath
            : settings.mpvPlayerPath;
    const externalExtraArguments =
        externalPlayerKind === 'vlc'
            ? settings.vlcPlayerArguments
            : settings.mpvPlayerArguments;
    const externalReuseInstance =
        externalPlayerKind === 'vlc'
            ? settings.vlcReuseInstance
            : settings.mpvReuseInstance;

    useEffect(() => {
        if (!playerOpen || !playbackTarget || engine !== 'external') {
            return;
        }
        let cancelled = false;
        void launchExternalPlayer({
            player: externalPlayerKind,
            executablePath: externalExecutablePath,
            streamUrl: playbackTarget.streamUrl,
            title: playbackTarget.title,
            headers: mergeTargetHeaders(playbackTarget),
            extraArguments: externalExtraArguments,
            reuseInstance: externalReuseInstance,
            startSeconds: playbackTarget.startTimeSeconds,
        })
            .then((info) => {
                if (!cancelled) setExternalSession(info);
            })
            .catch((err) => {
                if (!cancelled) {
                    pushToast({
                        message: err instanceof Error ? err.message : String(err),
                        variant: 'danger',
                    });
                }
            });
        return () => {
            cancelled = true;
        };
    }, [
        playerOpen,
        playbackTarget,
        engine,
        externalPlayerKind,
        externalExecutablePath,
        externalExtraArguments,
        externalReuseInstance,
        setExternalSession,
        pushToast,
    ]);

    const handleClose = useCallback(() => {
        if (snapshot?.positionSeconds) {
            persistPosition(snapshot.positionSeconds, snapshot.durationSeconds);
        }
        if (engine === 'external' && externalSession) {
            void closeExternalPlayer(externalSession.sessionId).catch(() => {});
            setExternalSession(null);
        }
        setDrawerOpen(false);
        closePlayback();
    }, [
        snapshot,
        persistPosition,
        engine,
        externalSession,
        setExternalSession,
        closePlayback,
    ]);

    const handleToggleFullscreen = useCallback(() => {
        void toggleFullscreenAppWindow().then((next) => {
            setIsFullscreen(next);
        });
    }, []);

    if (!playerOpen || !playbackTarget || !engine) {
        return null;
    }

    if (engine === 'external') {
        if (!settings.showExternalPlaybackBar) {
            return null;
        }
        return (
            <div
                data-testid="external-playback-bar"
                className="sv-no-drag fixed bottom-0 inset-x-0 px-4 py-2.5 border-t border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] text-[var(--app-heading-color)] flex items-center justify-between gap-3"
                style={{ zIndex: 'var(--app-z-floating)' }}
            >
                <div className="flex items-center gap-2 min-w-0">
                    <ExternalLink className="w-4 h-4 text-[var(--app-selection-color)] shrink-0" />
                    <span className="text-[length:var(--app-text-sm)] font-semibold truncate">
                        {playbackTarget.title}
                    </span>
                    {externalSession ? (
                        <span className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                            ({externalSession.player})
                        </span>
                    ) : null}
                </div>
                <Button
                    variant="ghost"
                    size="icon"
                    aria-label={t('CLOSE')}
                    onClick={handleClose}
                >
                    <X className="w-4 h-4" />
                </Button>
            </div>
        );
    }

    const showUpNext =
        Boolean(nextTarget) &&
        settings.seriesAutoplay &&
        settings.playerUpNextCard &&
        !upNextDismissed &&
        Boolean(
            snapshot &&
                ((snapshot.durationSeconds &&
                    snapshot.durationSeconds > 30 &&
                    snapshot.durationSeconds - snapshot.positionSeconds <= 15) ||
                    snapshot.status === 'ended')
        );

    return (
        <div
            data-testid="player-stage"
            data-engine={engine}
            className="sv-video-stage fixed inset-0 flex flex-col bg-black"
            style={{ zIndex: 'var(--app-z-floating)' }}
        >
            {engine === 'shaka-web' ? (
                <ShakaClearKeyPlayer
                    target={playbackTarget}
                    onTimeUpdate={(pos, dur) => {
                        if (Math.abs(pos - lastSavedPosRef.current) >= 10) {
                            lastSavedPosRef.current = pos;
                            persistPosition(pos, dur);
                        }
                    }}
                    onEnded={() => {
                        if (nextTarget && settings.seriesAutoplay) {
                            requestPlayback(nextTarget);
                        }
                    }}
                    onPlaybackError={() => {
                        void triggerVodFailover();
                    }}
                    onClose={handleClose}
                />
            ) : engine === 'wgl-offscreen' ? (
                <WglCanvasStage
                    target={playbackTarget}
                    snapshot={snapshot}
                    isFullscreen={isFullscreen}
                    showVolumeSlider={!multiviewActive}
                    onToggleFullscreen={handleToggleFullscreen}
                    onOpenChannelDrawer={
                        playbackTarget.isLive && settings.fullscreenChannelPanel
                            ? () => setDrawerOpen(true)
                            : undefined
                    }
                    onPlaybackError={() => {
                        void triggerVodFailover();
                    }}
                    onClose={handleClose}
                />
            ) : (
                <NativeHwndDock
                    target={playbackTarget}
                    snapshot={snapshot}
                    isFullscreen={isFullscreen}
                    onToggleFullscreen={handleToggleFullscreen}
                    onOpenChannelDrawer={
                        playbackTarget.isLive && settings.fullscreenChannelPanel
                            ? () => setDrawerOpen(true)
                            : undefined
                    }
                    onPlaybackError={() => {
                        void triggerVodFailover();
                    }}
                    onClose={handleClose}
                />
            )}

            {showUpNext && nextTarget ? (
                <div className="fixed bottom-20 right-6" style={{ zIndex: 'var(--app-z-popover)' }}>
                    <UpNextOverlay
                        nextTarget={nextTarget}
                        onPlayNow={(next) => requestPlayback(next)}
                        onDismiss={() => setUpNextDismissed(true)}
                    />
                </div>
            ) : null}

            <FullscreenChannelDrawer
                open={drawerOpen}
                playlistId={playbackTarget.playlistId}
                currentXtreamId={playbackTarget.xtreamId}
                onClose={() => setDrawerOpen(false)}
                onSelectChannel={(ch) => onSelectLiveChannel?.(ch)}
            />
        </div>
    );
}
