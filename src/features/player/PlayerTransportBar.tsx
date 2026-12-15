import {
    Activity,
    ArrowLeft,
    LayoutDashboard,
    List,
    Maximize2,
    Minimize2,
    Pause,
    Play,
    Radio,
    Sliders,
    Square,
    Subtitles,
    Volume2,
    VolumeX,
    X,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import type { MpvCommand } from '../../types';
import { formatPlaybackTime } from './playerHelpers';

export type PlayerOverlayPanel = 'picture' | 'tracks' | 'diagnostics' | null;

export interface PlayerTransportBarProps {
    title: string;
    isLive?: boolean;
    isPaused: boolean;
    muted: boolean;
    volume: number;
    positionSeconds: number;
    durationSeconds: number;
    isFullscreen?: boolean;
    isRecording?: boolean;
    openPanel: PlayerOverlayPanel;
    onTogglePanel: (panel: Exclude<PlayerOverlayPanel, null>) => void;
    onCommand: (cmd: MpvCommand) => void;
    onToggleFullscreen?: () => void;
    onToggleRecord?: () => void;
    onOpenChannelDrawer?: () => void;
    onBack?: () => void;
    onBackToOverview?: () => void;
    onClose?: () => void;
    showVolumeSlider?: boolean;
}

export function PlayerTransportBar({
    title,
    isLive,
    isPaused,
    muted,
    volume,
    positionSeconds,
    durationSeconds,
    isFullscreen = false,
    isRecording = false,
    openPanel,
    onTogglePanel,
    onCommand,
    onToggleFullscreen,
    onToggleRecord,
    onOpenChannelDrawer,
    onBack,
    onBackToOverview,
    onClose,
    showVolumeSlider = true,
}: PlayerTransportBarProps) {
    const { t } = useTranslation();

    return (
        <div className="flex flex-col gap-2">
            {!isLive && durationSeconds > 0 ? (
                <div className="flex items-center gap-2.5 text-[length:var(--app-text-xs)]">
                    <span className="sv-mono w-12 text-right opacity-80">
                        {formatPlaybackTime(positionSeconds)}
                    </span>
                    <input
                        type="range"
                        aria-label="Seek"
                        min={0}
                        max={durationSeconds}
                        step={1}
                        value={Math.min(positionSeconds, durationSeconds)}
                        onChange={(e) =>
                            onCommand({
                                type: 'seek',
                                seconds: Number(e.target.value),
                            })
                        }
                        className="flex-1 accent-[var(--pc-progress)] cursor-pointer"
                    />
                    <span className="sv-mono w-12 opacity-80">
                        {formatPlaybackTime(durationSeconds)}
                    </span>
                </div>
            ) : null}

            <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 min-w-0">
                    {onBack ? (
                        <Button
                            variant="ghost"
                            size="icon"
                            aria-label={t('EMBEDDED_MPV.PLAYER.BACK')}
                            title={t('EMBEDDED_MPV.PLAYER.BACK')}
                            onClick={onBack}
                        >
                            <ArrowLeft className="w-4 h-4" />
                        </Button>
                    ) : null}
                    {onBackToOverview ? (
                        <Button
                            variant="ghost"
                            size="icon"
                            aria-label={t('EMBEDDED_MPV.PLAYER.BACK_TO_OVERVIEW')}
                            title={t('EMBEDDED_MPV.PLAYER.BACK_TO_OVERVIEW')}
                            onClick={onBackToOverview}
                        >
                            <LayoutDashboard className="w-4 h-4" />
                        </Button>
                    ) : null}
                    <Button
                        variant="ghost"
                        size="icon"
                        aria-label={
                            isPaused
                                ? t('EMBEDDED_MPV.PLAYER.PLAY')
                                : t('EMBEDDED_MPV.PLAYER.PAUSE')
                        }
                        onClick={() =>
                            onCommand({ type: 'set-paused', paused: !isPaused })
                        }
                    >
                        {isPaused ? (
                            <Play className="w-4 h-4 fill-current" />
                        ) : (
                            <Pause className="w-4 h-4" />
                        )}
                    </Button>

                    <Button
                        variant="ghost"
                        size="icon"
                        aria-label={
                            muted
                                ? t('EMBEDDED_MPV.PLAYER.UNMUTE')
                                : t('EMBEDDED_MPV.PLAYER.MUTE')
                        }
                        onClick={() =>
                            onCommand({ type: 'set-muted', muted: !muted })
                        }
                    >
                        {muted ? (
                            <VolumeX className="w-4 h-4" />
                        ) : (
                            <Volume2 className="w-4 h-4" />
                        )}
                    </Button>

                    {showVolumeSlider ? (
                        <input
                            type="range"
                            aria-label={t('EMBEDDED_MPV.PLAYER.VOLUME')}
                            min={0}
                            max={100}
                            value={muted ? 0 : volume}
                            onChange={(e) =>
                                onCommand({
                                    type: 'set-volume',
                                    volume: Number(e.target.value),
                                })
                            }
                            className="w-20 accent-[var(--pc-accent)] cursor-pointer"
                        />
                    ) : null}

                    <span className="ml-2 text-[length:var(--app-text-sm)] font-medium truncate">
                        {title}
                    </span>
                    {isLive ? (
                        <span
                            className="px-1.5 py-0.5 rounded text-[length:var(--app-text-2xs)] font-bold uppercase"
                            style={{
                                backgroundColor: 'var(--pc-live)',
                                color: '#000000',
                            }}
                        >
                            {t('EPG.LIVE_STREAM')}
                        </span>
                    ) : null}
                </div>

                <div className="flex items-center gap-1 shrink-0">
                    {onToggleRecord ? (
                        <Button
                            variant={isRecording ? 'danger' : 'ghost'}
                            size="icon"
                            aria-label={
                                isRecording
                                    ? t('EMBEDDED_MPV.PLAYER.STOP_RECORDING')
                                    : t('EMBEDDED_MPV.PLAYER.RECORD')
                            }
                            aria-pressed={isRecording}
                            title={
                                isRecording
                                    ? t('EMBEDDED_MPV.PLAYER.STOP_RECORDING')
                                    : t('EMBEDDED_MPV.PLAYER.RECORD')
                            }
                            onClick={onToggleRecord}
                        >
                            {isRecording ? (
                                <Square className="w-4 h-4 fill-current" />
                            ) : (
                                <Radio className="w-4 h-4" />
                            )}
                        </Button>
                    ) : null}
                    <Button
                        variant={openPanel === 'tracks' ? 'primary' : 'ghost'}
                        size="icon"
                        aria-label={t('EMBEDDED_MPV.PLAYER.AUDIO_TRACKS')}
                        onClick={() => onTogglePanel('tracks')}
                    >
                        <Subtitles className="w-4 h-4" />
                    </Button>
                    <Button
                        variant={openPanel === 'picture' ? 'primary' : 'ghost'}
                        size="icon"
                        aria-label={t('PLAYER_PICTURE.TITLE')}
                        onClick={() => onTogglePanel('picture')}
                    >
                        <Sliders className="w-4 h-4" />
                    </Button>
                    <Button
                        variant={
                            openPanel === 'diagnostics' ? 'primary' : 'ghost'
                        }
                        size="icon"
                        aria-label={t('EMBEDDED_MPV.PLAYER.STREAM_INFO')}
                        onClick={() => onTogglePanel('diagnostics')}
                    >
                        <Activity className="w-4 h-4" />
                    </Button>
                    {onOpenChannelDrawer ? (
                        <Button
                            variant="ghost"
                            size="icon"
                            aria-label={t('EMBEDDED_MPV.PLAYER.CHANNEL_LIST')}
                            onClick={onOpenChannelDrawer}
                        >
                            <List className="w-4 h-4" />
                        </Button>
                    ) : null}
                    {onToggleFullscreen ? (
                        <Button
                            variant="ghost"
                            size="icon"
                            aria-label={
                                isFullscreen
                                    ? t('EMBEDDED_MPV.PLAYER.EXIT_FULLSCREEN')
                                    : t('EMBEDDED_MPV.PLAYER.ENTER_FULLSCREEN')
                            }
                            onClick={onToggleFullscreen}
                        >
                            {isFullscreen ? (
                                <Minimize2 className="w-4 h-4" />
                            ) : (
                                <Maximize2 className="w-4 h-4" />
                            )}
                        </Button>
                    ) : null}
                    {onClose ? (
                        <Button
                            variant="ghost"
                            size="icon"
                            aria-label={t('CLOSE')}
                            onClick={onClose}
                        >
                            <X className="w-4 h-4" />
                        </Button>
                    ) : null}
                </div>
            </div>
        </div>
    );
}
