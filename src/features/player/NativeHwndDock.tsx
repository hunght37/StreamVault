import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { mpvCommand } from '../../ipc/tauriBridge';
import { usePlayerStore } from '../../state';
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

export interface NativeHwndDockProps {
    target: PlaybackTarget;
    snapshot: MpvSessionSnapshot | null;
    isFullscreen: boolean;
    isRecording?: boolean;
    onToggleFullscreen: () => void;
    onToggleRecord?: () => void;
    onOpenChannelDrawer?: () => void;
    onPlaybackError?: (message: string) => void;
    onBack?: () => void;
    onBackToOverview?: () => void;
    onClose: () => void;
}

const DEFAULT_PICTURE: MpvPictureAdjustments = {
    brightness: 0,
    contrast: 0,
    saturation: 0,
    gamma: 0,
    hue: 0,
};

export function NativeHwndDock({
    target,
    snapshot,
    isFullscreen,
    isRecording = false,
    onToggleFullscreen,
    onToggleRecord,
    onOpenChannelDrawer,
    onPlaybackError,
    onBack,
    onBackToOverview,
    onClose,
}: NativeHwndDockProps) {
    const viewportRef = useRef<HTMLDivElement>(null);
    const acquireNativeHwndHide = usePlayerStore((s) => s.acquireNativeHwndHide);
    const releaseNativeHwndHide = usePlayerStore((s) => s.releaseNativeHwndHide);
    const [openPanel, setOpenPanel] = useState<PlayerOverlayPanel>(null);
    const [pictureValues, setPictureValues] =
        useState<MpvPictureAdjustments>(DEFAULT_PICTURE);

    useEffect(() => {
        if (snapshot?.pictureAdjustments) {
            setPictureValues(snapshot.pictureAdjustments);
        }
    }, [snapshot?.pictureAdjustments]);

    const { sessionId, error, reload } = useMpvSession({
        mode: 'native-hwnd',
        viewportRef,
        target,
    });

    const errorMessage = error ?? snapshot?.error ?? null;
    const hasError = Boolean(errorMessage);

    useLayoutEffect(() => {
        if (!hasError) return;
        void acquireNativeHwndHide();
        return () => {
            void releaseNativeHwndHide();
        };
    }, [hasError, sessionId, acquireNativeHwndHide, releaseNativeHwndHide]);

    useEffect(() => {
        if (error) {
            onPlaybackError?.(error);
        }
    }, [error, onPlaybackError]);

    const sendCmd = (cmd: MpvCommand) => {
        if (!sessionId) return;
        void mpvCommand(sessionId, cmd).catch(() => {});
    };

    const togglePanel = (panel: Exclude<PlayerOverlayPanel, null>) => {
        setOpenPanel((cur) => (cur === panel ? null : panel));
    };

    return (
        <div
            data-testid="native-hwnd-dock"
            className="sv-video-stage relative flex flex-col w-full h-full min-h-0 select-none"
        >
            <div
                ref={viewportRef}
                data-testid="native-hwnd-viewport"
                className="relative flex-1 min-h-0 bg-black flex items-center justify-center"
            >
                {errorMessage ? (
                    <div
                        role="alert"
                        data-testid="native-hwnd-error"
                        className="relative z-10 px-4 py-3 rounded-[var(--app-radius-lg)] bg-black/85 border border-white/15 text-[var(--pc-danger)] text-[length:var(--app-text-sm)] max-w-md text-center"
                    >
                        {errorMessage}
                    </div>
                ) : null}
            </div>

            {openPanel ? (
                <div
                    className="fixed bottom-16 right-4"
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
                            engine="native-hwnd"
                            target={target}
                            snapshot={snapshot}
                            onClose={() => setOpenPanel(null)}
                            onRetry={reload}
                        />
                    )}
                </div>
            ) : null}

            <footer
                data-testid="native-hwnd-controls"
                className="sv-no-drag shrink-0 px-4 py-2.5 border-t border-white/12"
                style={{
                    backgroundColor: 'var(--pc-surface)',
                    color: 'var(--pc-text)',
                }}
            >
                <PlayerTransportBar
                    title={target.title}
                    isLive={target.isLive}
                    isPaused={snapshot?.status === 'paused'}
                    muted={snapshot?.muted ?? false}
                    volume={snapshot?.volume ?? 100}
                    positionSeconds={snapshot?.positionSeconds ?? 0}
                    durationSeconds={snapshot?.durationSeconds ?? 0}
                    isFullscreen={isFullscreen}
                    isRecording={isRecording}
                    openPanel={openPanel}
                    onTogglePanel={togglePanel}
                    onCommand={sendCmd}
                    onToggleFullscreen={onToggleFullscreen}
                    onToggleRecord={onToggleRecord}
                    onOpenChannelDrawer={onOpenChannelDrawer}
                    onBack={onBack}
                    onBackToOverview={onBackToOverview}
                    onClose={onClose}
                />
            </footer>
        </div>
    );
}
