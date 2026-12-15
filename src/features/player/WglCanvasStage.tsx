import { useEffect, useRef, useState } from 'react';
import { mpvCommand, mpvGetFrame } from '../../ipc/tauriBridge';
import type {
    MpvCommand,
    MpvPictureAdjustments,
    MpvSessionSnapshot,
    PlaybackTarget,
} from '../../types';
import { PictureControlsPanel } from './PictureControlsPanel';
import {
    PlayerTransportBar,
    type PlayerOverlayPanel,
} from './PlayerTransportBar';
import { StreamDiagnosticsPopover } from './StreamDiagnosticsPopover';
import { TracksPopover } from './TracksPopover';
import { useMpvSession } from './useMpvSession';
import { createWglCanvasBlitter } from './wglRenderer';

export interface WglCanvasStageProps {
    target: PlaybackTarget;
    snapshot?: MpvSessionSnapshot | null;
    multiviewSlot?: number;
    muted?: boolean;
    compact?: boolean;
    isFullscreen?: boolean;
    isRecording?: boolean;
    showVolumeSlider?: boolean;
    onToggleFullscreen?: () => void;
    onToggleRecord?: () => void;
    onOpenChannelDrawer?: () => void;
    onPlaybackError?: (message: string) => void;
    onSessionReady?: (sessionId: string) => void;
    onSessionDispose?: (sessionId: string) => void;
    onBack?: () => void;
    onBackToOverview?: () => void;
    onClose?: () => void;
}

const DEFAULT_PICTURE: MpvPictureAdjustments = {
    brightness: 0,
    contrast: 0,
    saturation: 0,
    gamma: 0,
    hue: 0,
};

export function WglCanvasStage({
    target,
    snapshot = null,
    multiviewSlot,
    muted: forcedMuted,
    compact = false,
    isFullscreen = false,
    isRecording = false,
    showVolumeSlider,
    onToggleFullscreen,
    onToggleRecord,
    onOpenChannelDrawer,
    onPlaybackError,
    onSessionReady,
    onSessionDispose,
    onBack,
    onBackToOverview,
    onClose,
}: WglCanvasStageProps) {
    const containerRef = useRef<HTMLDivElement>(null);
    const canvasRef = useRef<HTMLCanvasElement>(null);
    const lastSeqRef = useRef<number>(0);

    const [localPaused, setLocalPaused] = useState(false);
    const [localMuted, setLocalMuted] = useState(Boolean(forcedMuted));
    const [openPanel, setOpenPanel] = useState<PlayerOverlayPanel>(null);
    const [pictureValues, setPictureValues] =
        useState<MpvPictureAdjustments>(DEFAULT_PICTURE);

    useEffect(() => {
        if (forcedMuted !== undefined) setLocalMuted(forcedMuted);
    }, [forcedMuted]);

    const { sessionId, error, reload } = useMpvSession({
        mode: 'wgl-offscreen',
        viewportRef: containerRef,
        target,
        multiviewSlot,
        forcedMuted,
        onSessionReady: (sid) => {
            lastSeqRef.current = 0;
            onSessionReady?.(sid);
        },
        onSessionDispose,
    });

    useEffect(() => {
        if (error) {
            onPlaybackError?.(error);
        }
    }, [error, onPlaybackError]);

    useEffect(() => {
        if (!sessionId || forcedMuted === undefined) return;
        void mpvCommand(sessionId, {
            type: 'set-muted',
            muted: forcedMuted,
        }).catch(() => {});
    }, [sessionId, forcedMuted]);

    useEffect(() => {
        const canvas = canvasRef.current;
        if (!canvas || !sessionId) return;
        const blitter = createWglCanvasBlitter(canvas);
        let active = true;
        let inFlight = false;
        let rafId = 0;

        const pump = () => {
            if (!active) return;
            if (!inFlight) {
                inFlight = true;
                void mpvGetFrame(sessionId, lastSeqRef.current)
                    .then((packet) => {
                        if (active && packet && packet.seq > lastSeqRef.current) {
                            lastSeqRef.current = packet.seq;
                            blitter.draw(packet);
                        }
                    })
                    .catch(() => {})
                    .finally(() => {
                        inFlight = false;
                    });
            }
            rafId = window.requestAnimationFrame(pump);
        };

        rafId = window.requestAnimationFrame(pump);
        return () => {
            active = false;
            window.cancelAnimationFrame(rafId);
            blitter.dispose();
        };
    }, [sessionId]);

    const paused = snapshot ? snapshot.status === 'paused' : localPaused;
    const muted = forcedMuted ?? snapshot?.muted ?? localMuted;

    const sendCmd = (cmd: MpvCommand) => {
        if (cmd.type === 'set-paused') setLocalPaused(cmd.paused);
        if (cmd.type === 'set-muted') setLocalMuted(cmd.muted);
        if (!sessionId) return;
        void mpvCommand(sessionId, cmd).catch(() => {});
    };

    return (
        <div
            ref={containerRef}
            data-testid={
                multiviewSlot !== undefined
                    ? `wgl-slot-${multiviewSlot}`
                    : 'wgl-canvas-stage'
            }
            className="sv-video-stage group relative w-full h-full min-h-0 overflow-hidden bg-black flex items-center justify-center select-none"
        >
            <canvas
                ref={canvasRef}
                className="w-full h-full object-contain block"
            />

            {error || snapshot?.error ? (
                <div className="absolute px-3 py-2 rounded-[var(--app-radius-md)] bg-black/80 text-[var(--pc-danger)] text-[length:var(--app-text-xs)]">
                    {error ?? snapshot?.error}
                </div>
            ) : null}

            {!compact && openPanel ? (
                <div
                    className="absolute bottom-16 right-4"
                    style={{ zIndex: 'var(--app-z-popover)' }}
                >
                    {openPanel === 'picture' ? (
                        <PictureControlsPanel
                            open
                            sessionId={sessionId}
                            values={pictureValues}
                            onValuesChange={setPictureValues}
                            onClose={() => setOpenPanel(null)}
                        />
                    ) : openPanel === 'tracks' ? (
                        <TracksPopover
                            open
                            sessionId={sessionId}
                            snapshot={snapshot}
                            onClose={() => setOpenPanel(null)}
                        />
                    ) : (
                        <StreamDiagnosticsPopover
                            open
                            engine="wgl-offscreen"
                            target={target}
                            snapshot={snapshot}
                            onClose={() => setOpenPanel(null)}
                            onRetry={reload}
                        />
                    )}
                </div>
            ) : null}

            {!compact ? (
                <div
                    className="sv-no-drag absolute inset-x-0 bottom-0 p-3 opacity-0 group-hover:opacity-100 focus-within:opacity-100 transition-opacity"
                    style={{
                        background: 'var(--pc-scrim)',
                        color: 'var(--pc-text)',
                    }}
                >
                    <PlayerTransportBar
                        title={target.title}
                        isLive={target.isLive}
                        isPaused={paused}
                        muted={muted}
                        volume={snapshot?.volume ?? 100}
                        positionSeconds={snapshot?.positionSeconds ?? 0}
                        durationSeconds={snapshot?.durationSeconds ?? 0}
                        isFullscreen={isFullscreen}
                        isRecording={isRecording}
                        openPanel={openPanel}
                        showVolumeSlider={
                            showVolumeSlider ?? multiviewSlot === undefined
                        }
                        onTogglePanel={(p) =>
                            setOpenPanel((cur) => (cur === p ? null : p))
                        }
                        onCommand={sendCmd}
                        onToggleFullscreen={onToggleFullscreen}
                        onToggleRecord={onToggleRecord}
                        onOpenChannelDrawer={onOpenChannelDrawer}
                        onBack={onBack}
                        onBackToOverview={onBackToOverview}
                        onClose={onClose}
                    />
                </div>
            ) : null}
        </div>
    );
}
