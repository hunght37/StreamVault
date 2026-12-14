import { Languages, Subtitles, X } from 'lucide-react';
import { useLayoutEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { mpvCommand } from '../../ipc/tauriBridge';
import { usePlayerStore } from '../../state';
import type { MpvSessionSnapshot } from '../../types';

export interface TracksPopoverProps {
    open: boolean;
    sessionId: string | null;
    snapshot: MpvSessionSnapshot | null;
    onClose: () => void;
}

const SPEED_OPTIONS = [0.5, 0.75, 1, 1.25, 1.5, 2];
const ASPECT_OPTIONS = [
    { value: 'no', label: 'Auto' },
    { value: '16:9', label: '16:9' },
    { value: '4:3', label: '4:3' },
    { value: '21:9', label: '21:9' },
];

export function TracksPopover({
    open,
    sessionId,
    snapshot,
    onClose,
}: TracksPopoverProps) {
    const { t } = useTranslation();
    const acquireNativeHwndHide = usePlayerStore((s) => s.acquireNativeHwndHide);
    const releaseNativeHwndHide = usePlayerStore((s) => s.releaseNativeHwndHide);

    useLayoutEffect(() => {
        if (!open) return;
        void acquireNativeHwndHide();
        return () => {
            void releaseNativeHwndHide();
        };
    }, [open, acquireNativeHwndHide, releaseNativeHwndHide]);

    if (!open) {
        return null;
    }

    const audioTracks = snapshot?.audioTracks ?? [];
    const subtitleTracks = snapshot?.subtitleTracks ?? [];
    const speed = snapshot?.playbackSpeed ?? 1;
    const aspect = snapshot?.aspectOverride ?? 'no';
    const deinterlace = snapshot?.deinterlace ?? false;

    const send = (cmd: Parameters<typeof mpvCommand>[1]) => {
        if (!sessionId) return;
        void mpvCommand(sessionId, cmd).catch(() => {});
    };

    return (
        <div
            role="dialog"
            aria-label={t('EMBEDDED_MPV.PLAYER.AUDIO_TRACKS')}
            className="sv-no-drag w-80 max-h-[420px] overflow-y-auto rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] p-3.5 shadow-xl space-y-4"
            style={{
                backgroundColor: 'var(--pc-surface)',
                color: 'var(--pc-text)',
                zIndex: 'var(--app-z-popover)',
            }}
        >
            <div className="flex items-center justify-between pb-2 border-b border-white/10">
                <span className="text-[length:var(--app-text-sm)] font-semibold">
                    {t('EMBEDDED_MPV.PLAYER.AUDIO_TRACKS')} &amp;{' '}
                    {t('EMBEDDED_MPV.PLAYER.SUBTITLES')}
                </span>
                <Button
                    variant="ghost"
                    size="icon"
                    aria-label={t('CLOSE')}
                    onClick={onClose}
                >
                    <X className="w-4 h-4" />
                </Button>
            </div>

            <div>
                <div className="flex items-center gap-1.5 text-[length:var(--app-text-xs)] font-semibold opacity-75 mb-1.5">
                    <Languages className="w-3.5 h-3.5" />
                    <span>{t('EMBEDDED_MPV.PLAYER.AUDIO_TRACKS')}</span>
                </div>
                <div className="space-y-1">
                    {audioTracks.length === 0 ? (
                        <div className="text-[length:var(--app-text-xs)] opacity-60">
                            Default
                        </div>
                    ) : (
                        audioTracks.map((track) => (
                            <button
                                key={track.id}
                                type="button"
                                onClick={() =>
                                    send({
                                        type: 'set-audio-track',
                                        trackId: track.id,
                                    })
                                }
                                className={[
                                    'w-full px-2.5 py-1.5 rounded-[var(--app-radius-sm)] text-left text-[length:var(--app-text-xs)] cursor-pointer transition-colors',
                                    track.selected
                                        ? 'bg-[var(--pc-accent)] text-black font-semibold'
                                        : 'hover:bg-white/10',
                                ].join(' ')}
                            >
                                {track.title ||
                                    track.language ||
                                    `Track ${track.id}`}
                            </button>
                        ))
                    )}
                </div>
            </div>

            <div>
                <div className="flex items-center gap-1.5 text-[length:var(--app-text-xs)] font-semibold opacity-75 mb-1.5">
                    <Subtitles className="w-3.5 h-3.5" />
                    <span>{t('EMBEDDED_MPV.PLAYER.SUBTITLES')}</span>
                </div>
                <div className="space-y-1">
                    <button
                        type="button"
                        onClick={() =>
                            send({ type: 'set-subtitle-track', trackId: -1 })
                        }
                        className={[
                            'w-full px-2.5 py-1.5 rounded-[var(--app-radius-sm)] text-left text-[length:var(--app-text-xs)] cursor-pointer transition-colors',
                            !snapshot?.selectedSubtitleTrackId
                                ? 'bg-[var(--pc-accent)] text-black font-semibold'
                                : 'hover:bg-white/10',
                        ].join(' ')}
                    >
                        {t('EMBEDDED_MPV.PLAYER.SUBTITLES_OFF')}
                    </button>
                    {subtitleTracks.map((track) => (
                        <button
                            key={track.id}
                            type="button"
                            onClick={() =>
                                send({
                                    type: 'set-subtitle-track',
                                    trackId: track.id,
                                })
                            }
                            className={[
                                'w-full px-2.5 py-1.5 rounded-[var(--app-radius-sm)] text-left text-[length:var(--app-text-xs)] cursor-pointer transition-colors',
                                track.selected
                                    ? 'bg-[var(--pc-accent)] text-black font-semibold'
                                    : 'hover:bg-white/10',
                            ].join(' ')}
                        >
                            {track.title ||
                                track.language ||
                                `Subtitle ${track.id}`}
                        </button>
                    ))}
                </div>
            </div>

            <div>
                <div className="text-[length:var(--app-text-xs)] font-semibold opacity-75 mb-1.5">
                    {t('EMBEDDED_MPV.PLAYER.PLAYBACK_SPEED')}
                </div>
                <div className="flex flex-wrap gap-1">
                    {SPEED_OPTIONS.map((val) => (
                        <button
                            key={val}
                            type="button"
                            onClick={() => send({ type: 'set-speed', speed: val })}
                            className={[
                                'px-2 py-1 rounded-[var(--app-radius-sm)] text-[length:var(--app-text-xs)] cursor-pointer',
                                Math.abs(speed - val) < 0.01
                                    ? 'bg-[var(--pc-accent)] text-black font-semibold'
                                    : 'bg-white/10 hover:bg-white/20',
                            ].join(' ')}
                        >
                            {val}×
                        </button>
                    ))}
                </div>
            </div>

            <div>
                <div className="text-[length:var(--app-text-xs)] font-semibold opacity-75 mb-1.5">
                    {t('EMBEDDED_MPV.PLAYER.ASPECT_RATIO')}
                </div>
                <div className="flex flex-wrap gap-1">
                    {ASPECT_OPTIONS.map((opt) => (
                        <button
                            key={opt.value}
                            type="button"
                            onClick={() =>
                                send({ type: 'set-aspect', aspect: opt.value })
                            }
                            className={[
                                'px-2 py-1 rounded-[var(--app-radius-sm)] text-[length:var(--app-text-xs)] cursor-pointer',
                                aspect === opt.value
                                    ? 'bg-[var(--pc-accent)] text-black font-semibold'
                                    : 'bg-white/10 hover:bg-white/20',
                            ].join(' ')}
                        >
                            {opt.label}
                        </button>
                    ))}
                </div>
            </div>

            <div className="pt-2 border-t border-white/10 flex items-center justify-between">
                <span className="text-[length:var(--app-text-xs)]">
                    Deinterlace
                </span>
                <button
                    type="button"
                    aria-pressed={deinterlace}
                    onClick={() =>
                        send({ type: 'set-deinterlace', enabled: !deinterlace })
                    }
                    className={[
                        'px-2.5 py-1 rounded-[var(--app-radius-sm)] text-[length:var(--app-text-xs)] cursor-pointer',
                        deinterlace
                            ? 'bg-[var(--pc-accent)] text-black font-semibold'
                            : 'bg-white/10',
                    ].join(' ')}
                >
                    {deinterlace ? t('YES') : t('NO')}
                </button>
            </div>
        </div>
    );
}
