import { Activity, Copy, ExternalLink, RefreshCw, X } from 'lucide-react';
import { useLayoutEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { launchExternalPlayer } from '../../ipc/tauriBridge';
import { usePlayerStore, useSettingsStore, useToastStore } from '../../state';
import type { MpvSessionSnapshot, PlaybackTarget } from '../../types';
import { mergeTargetHeaders } from './playerHelpers';

export interface StreamDiagnosticsPopoverProps {
    open: boolean;
    engine: string;
    target: PlaybackTarget;
    snapshot: MpvSessionSnapshot | null;
    onClose: () => void;
    onRetry?: () => void;
}

function formatBitrate(bps?: number): string {
    if (!bps || !Number.isFinite(bps) || bps <= 0) return '—';
    if (bps >= 1_000_000) return `${(bps / 1_000_000).toFixed(2)} Mbps`;
    return `${Math.round(bps / 1000)} kbps`;
}

export function StreamDiagnosticsPopover({
    open,
    engine,
    target,
    snapshot,
    onClose,
    onRetry,
}: StreamDiagnosticsPopoverProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const setExternalSession = usePlayerStore((s) => s.setExternalSession);
    const acquireNativeHwndHide = usePlayerStore((s) => s.acquireNativeHwndHide);
    const releaseNativeHwndHide = usePlayerStore((s) => s.releaseNativeHwndHide);
    const pushToast = useToastStore((s) => s.pushToast);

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

    const stats = snapshot?.stats;
    const resolution =
        snapshot?.videoWidth && snapshot?.videoHeight
            ? `${snapshot.videoWidth}×${snapshot.videoHeight}`
            : '—';

    const copyDiagnostics = () => {
        const text = JSON.stringify(
            {
                engine,
                status: snapshot?.status,
                resolution,
                stats,
                error: snapshot?.error,
                drm: target.drm?.licenseType,
            },
            null,
            2
        );
        void navigator.clipboard?.writeText(text).catch(() => {});
        pushToast({ message: t('PLAYBACK_DIAGNOSTICS.ACTION_COPY_DIAGNOSTIC') });
    };

    const openExternal = async (player: 'mpv' | 'vlc') => {
        const executablePath =
            player === 'vlc' ? settings.vlcPlayerPath : settings.mpvPlayerPath;
        try {
            const info = await launchExternalPlayer({
                player,
                executablePath,
                streamUrl: target.streamUrl,
                title: target.title,
                headers: mergeTargetHeaders(target),
                extraArguments:
                    player === 'vlc'
                        ? settings.vlcPlayerArguments
                        : settings.mpvPlayerArguments,
                reuseInstance:
                    player === 'vlc'
                        ? settings.vlcReuseInstance
                        : settings.mpvReuseInstance,
                startSeconds: snapshot?.positionSeconds ?? target.startTimeSeconds,
            });
            setExternalSession(info);
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    return (
        <div
            role="dialog"
            aria-label={t('EMBEDDED_MPV.PLAYER.STREAM_INFO')}
            className="sv-no-drag w-80 rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] p-3.5 shadow-xl space-y-3"
            style={{
                backgroundColor: 'var(--pc-surface)',
                color: 'var(--pc-text)',
                zIndex: 'var(--app-z-popover)',
            }}
        >
            <div className="flex items-center justify-between pb-2 border-b border-white/10">
                <div className="flex items-center gap-2 text-[length:var(--app-text-sm)] font-semibold">
                    <Activity className="w-4 h-4" />
                    <span>{t('EMBEDDED_MPV.PLAYER.STREAM_INFO')}</span>
                </div>
                <Button
                    variant="ghost"
                    size="icon"
                    aria-label={t('CLOSE')}
                    onClick={onClose}
                >
                    <X className="w-4 h-4" />
                </Button>
            </div>

            <dl className="grid grid-cols-2 gap-y-1.5 text-[length:var(--app-text-xs)] m-0">
                <dt className="opacity-70">Engine</dt>
                <dd className="sv-mono text-right m-0">{engine}</dd>

                <dt className="opacity-70">
                    {t('EMBEDDED_MPV.PLAYER.STATS_RESOLUTION')}
                </dt>
                <dd className="sv-mono text-right m-0">{resolution}</dd>

                <dt className="opacity-70">
                    {t('EMBEDDED_MPV.PLAYER.STATS_FRAME_RATE')}
                </dt>
                <dd className="sv-mono text-right m-0">
                    {stats?.fps ? `${stats.fps.toFixed(2)} fps` : '—'}
                </dd>

                <dt className="opacity-70">
                    {t('EMBEDDED_MPV.PLAYER.STATS_VIDEO')}
                </dt>
                <dd className="sv-mono text-right m-0 truncate">
                    {stats?.videoCodec ?? '—'} ·{' '}
                    {formatBitrate(stats?.videoBitrateBps)}
                </dd>

                <dt className="opacity-70">
                    {t('EMBEDDED_MPV.PLAYER.STATS_AUDIO')}
                </dt>
                <dd className="sv-mono text-right m-0 truncate">
                    {stats?.audioCodec ?? '—'} ·{' '}
                    {formatBitrate(stats?.audioBitrateBps)}
                </dd>

                <dt className="opacity-70">
                    {t('EMBEDDED_MPV.PLAYER.STATS_BUFFER')}
                </dt>
                <dd className="sv-mono text-right m-0">
                    {stats?.bufferedAheadSeconds !== undefined
                        ? `${stats.bufferedAheadSeconds.toFixed(1)}s`
                        : '—'}
                </dd>

                <dt className="opacity-70">
                    {t('EMBEDDED_MPV.PLAYER.STATS_DROPPED_FRAMES')}
                </dt>
                <dd className="sv-mono text-right m-0">
                    {stats?.droppedFrames ?? 0}
                </dd>
            </dl>

            <div className="pt-2 border-t border-white/10 flex flex-wrap gap-1.5">
                {onRetry ? (
                    <Button
                        variant="secondary"
                        size="sm"
                        leftIcon={<RefreshCw className="w-3.5 h-3.5" />}
                        onClick={onRetry}
                    >
                        {t('PLAYBACK_DIAGNOSTICS.ACTION_RETRY')}
                    </Button>
                ) : null}
                <Button
                    variant="secondary"
                    size="sm"
                    leftIcon={<Copy className="w-3.5 h-3.5" />}
                    onClick={copyDiagnostics}
                >
                    {t('PLAYBACK_DIAGNOSTICS.ACTION_COPY_DIAGNOSTIC')}
                </Button>
                {settings.mpvPlayerPath.trim() ? (
                    <Button
                        variant="secondary"
                        size="sm"
                        leftIcon={<ExternalLink className="w-3.5 h-3.5" />}
                        onClick={() => void openExternal('mpv')}
                    >
                        {t('PLAYBACK_DIAGNOSTICS.ACTION_OPEN_MPV')}
                    </Button>
                ) : null}
                {settings.vlcPlayerPath.trim() ? (
                    <Button
                        variant="secondary"
                        size="sm"
                        leftIcon={<ExternalLink className="w-3.5 h-3.5" />}
                        onClick={() => void openExternal('vlc')}
                    >
                        {t('PLAYBACK_DIAGNOSTICS.ACTION_OPEN_VLC')}
                    </Button>
                ) : null}
            </div>
        </div>
    );
}
