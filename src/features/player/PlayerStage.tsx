import { ExternalLink, X } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import {
    closeExternalPlayer,
    launchExternalPlayer,
    onMpvSnapshot,
} from '../../ipc/tauriBridge';
import {
    useDvrStore,
    useNavigationStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { PlaybackTarget } from '../../types';
import {
    findActiveRecording,
    togglePlaybackTargetRecording,
} from '../live/liveRecordingHelper';
import type { LiveChannelItem } from '../live/types';
import { setAppWindowFullscreen } from '../shell/windowControls';
import { FullscreenChannelDrawer } from './FullscreenChannelDrawer';
import { NativeHwndDock } from './NativeHwndDock';
import { ShakaClearKeyPlayer } from './ShakaClearKeyPlayer';
import { UpNextOverlay } from './UpNextOverlay';
import { WglCanvasStage } from './WglCanvasStage';
import {
    buildExternalLaunchRequest,
    liveChannelToPlaybackTarget,
    persistTargetPlaybackPosition,
    shouldShowUpNextCard,
} from './playerHelpers';
import { resolvePlaybackEngine } from './resolvePlaybackEngine';
import { useVodAutoFailover } from './useVodAutoFailover';

export interface PlayerStageProps {
    multiviewActive?: boolean;
    docked?: boolean;
    nextTarget?: PlaybackTarget | null;
    onSelectLiveChannel?: (channel: LiveChannelItem) => void;
    onBack?: () => void;
    onBackToOverview?: () => void;
}

export function PlayerStage({
    multiviewActive = false,
    docked = false,
    nextTarget = null,
    onSelectLiveChannel,
    onBack,
    onBackToOverview,
}: PlayerStageProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const playbackTarget = usePlayerStore((s) => s.playbackTarget);
    const playerOpen = usePlayerStore((s) => s.playerOpen);
    const isFullscreen = usePlayerStore((s) => s.isFullscreen);
    const snapshot = usePlayerStore((s) => s.snapshot);
    const externalSession = usePlayerStore((s) => s.externalSession);
    const closePlayback = usePlayerStore((s) => s.closePlayback);
    const setFullscreen = usePlayerStore((s) => s.setFullscreen);
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const updateSnapshot = usePlayerStore((s) => s.updateSnapshot);
    const setExternalSession = usePlayerStore((s) => s.setExternalSession);
    const recordings = useDvrStore((s) => s.recordings);
    const upsertRecordingLocal = useDvrStore((s) => s.upsertRecordingLocal);
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const pushToast = useToastStore((s) => s.pushToast);

    const [drawerOpen, setDrawerOpen] = useState(false);
    const [upNextDismissed, setUpNextDismissed] = useState(false);

    const lastSavedPosRef = useRef<number>(0);

    useEffect(() => {
        setUpNextDismissed(false);
        lastSavedPosRef.current = 0;
    }, [playbackTarget?.streamUrl]);

    useEffect(() => {
        if (!playerOpen) return;
        let disposed = false;
        let unlisten: (() => void) | null = null;
        void onMpvSnapshot((snap) => {
            if (!disposed) updateSnapshot(snap);
        }).then((fn) => {
            if (disposed) fn();
            else unlisten = fn;
        });
        return () => {
            disposed = true;
            unlisten?.();
        };
    }, [playerOpen, updateSnapshot]);

    const persistPosition = useCallback(
        (posSeconds: number, durSeconds?: number) => {
            persistTargetPlaybackPosition(playbackTarget, posSeconds, durSeconds);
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

    useEffect(() => {
        if (!playerOpen || !playbackTarget || engine !== 'external') {
            return;
        }
        let cancelled = false;
        void launchExternalPlayer(
            buildExternalLaunchRequest(playbackTarget, settings)
        )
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
        settings.player,
        settings.mpvPlayerPath,
        settings.vlcPlayerPath,
        settings.mpvPlayerArguments,
        settings.vlcPlayerArguments,
        settings.mpvReuseInstance,
        settings.vlcReuseInstance,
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
        if (isFullscreen) {
            setFullscreen(false);
            void setAppWindowFullscreen(false);
        }
        setDrawerOpen(false);
        closePlayback();
    }, [
        snapshot,
        persistPosition,
        engine,
        externalSession,
        setExternalSession,
        isFullscreen,
        setFullscreen,
        closePlayback,
    ]);

    const handleToggleFullscreen = useCallback(() => {
        const next = !isFullscreen;
        setFullscreen(next);
        void setAppWindowFullscreen(next);
    }, [isFullscreen, setFullscreen]);

    const handleBack = useCallback(() => {
        if (isFullscreen) {
            setFullscreen(false);
            void setAppWindowFullscreen(false);
            return;
        }
        if (!docked || !onBack) {
            handleClose();
        }
        onBack?.();
    }, [isFullscreen, setFullscreen, docked, handleClose, onBack]);

    const handleBackToOverview = useCallback(() => {
        handleClose();
        if (onBackToOverview) {
            onBackToOverview();
            return;
        }
        useNavigationStore
            .getState()
            .navigate(settings.showDashboard ? 'dashboard' : 'sources');
    }, [handleClose, onBackToOverview, settings.showDashboard]);

    const activePlaylist = playbackTarget
        ? (playlists.find(
              (p) => p._id === (playbackTarget.playlistId ?? activePlaylistId)
          ) ?? null)
        : null;

    const activeSourceKey =
        playbackTarget?.sourceItemKey ??
        (playbackTarget?.playlistId && typeof playbackTarget.contentId === 'number'
            ? `xtream:${playbackTarget.playlistId}:${playbackTarget.contentId}`
            : undefined);

    const isRecording = playbackTarget
        ? Boolean(
              findActiveRecording(recordings, {
                  sourceItemKey: activeSourceKey,
                  channelName: playbackTarget.title,
                  streamUrl: playbackTarget.streamUrl,
              })
          )
        : false;

    const canRecordTarget = Boolean(
        playbackTarget &&
            playbackTarget.contentType !== 'download' &&
            playbackTarget.contentType !== 'recording'
    );

    const handleToggleRecord = useCallback(() => {
        if (!playbackTarget) return;
        void togglePlaybackTargetRecording({
            target: playbackTarget,
            playlist: activePlaylist,
            recordings,
            upsertRecordingLocal,
            pushToast,
            t,
        });
    }, [
        playbackTarget,
        activePlaylist,
        recordings,
        upsertRecordingLocal,
        pushToast,
        t,
    ]);

    const handleDrawerSelectChannel = useCallback(
        (ch: LiveChannelItem) => {
            if (onSelectLiveChannel) {
                onSelectLiveChannel(ch);
                return;
            }
            if (ch.streamUrl) {
                requestPlayback(liveChannelToPlaybackTarget(ch));
            }
        },
        [onSelectLiveChannel, requestPlayback]
    );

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

    const showUpNext = shouldShowUpNextCard(
        nextTarget,
        settings,
        upNextDismissed,
        snapshot
    );

    const isInlineDocked = docked && !isFullscreen;
    const recordHandler = canRecordTarget ? handleToggleRecord : undefined;
    const stagePositionClass = isInlineDocked
        ? 'sv-video-stage relative w-full h-full flex flex-col bg-black rounded-[var(--app-radius-2xl)] overflow-hidden'
        : isFullscreen
          ? 'sv-video-stage fixed inset-0 flex flex-col bg-black'
          : 'sv-video-stage fixed top-9 inset-x-0 bottom-0 flex flex-col bg-black';

    return (
        <div
            data-testid="player-stage"
            data-engine={engine}
            data-docked={isInlineDocked ? 'true' : 'false'}
            data-fullscreen={isFullscreen ? 'true' : 'false'}
            className={stagePositionClass}
            style={
                isInlineDocked ? undefined : { zIndex: 'var(--app-z-floating)' }
            }
        >
            {engine === 'shaka-web' ? (
                <ShakaClearKeyPlayer
                    target={playbackTarget}
                    isFullscreen={isFullscreen}
                    isRecording={isRecording}
                    onToggleFullscreen={handleToggleFullscreen}
                    onToggleRecord={recordHandler}
                    onBack={handleBack}
                    onBackToOverview={handleBackToOverview}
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
                    isRecording={isRecording}
                    showVolumeSlider={!multiviewActive}
                    onToggleFullscreen={handleToggleFullscreen}
                    onToggleRecord={recordHandler}
                    onBack={handleBack}
                    onBackToOverview={handleBackToOverview}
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
                    isRecording={isRecording}
                    onToggleFullscreen={handleToggleFullscreen}
                    onToggleRecord={recordHandler}
                    onBack={handleBack}
                    onBackToOverview={handleBackToOverview}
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
                currentStreamUrl={playbackTarget.streamUrl}
                onClose={() => setDrawerOpen(false)}
                onSelectChannel={handleDrawerSelectChannel}
            />
        </div>
    );
}
