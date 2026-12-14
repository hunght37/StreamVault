import { Play, X } from 'lucide-react';
import { useEffect, useLayoutEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { usePlayerStore } from '../../state';
import type { PlaybackTarget } from '../../types';

export interface UpNextOverlayProps {
    nextTarget: PlaybackTarget;
    countdownSeconds?: number;
    onPlayNow: (next: PlaybackTarget) => void;
    onDismiss: () => void;
}

export function UpNextOverlay({
    nextTarget,
    countdownSeconds = 10,
    onPlayNow,
    onDismiss,
}: UpNextOverlayProps) {
    const { t } = useTranslation();
    const acquireNativeHwndHide = usePlayerStore((s) => s.acquireNativeHwndHide);
    const releaseNativeHwndHide = usePlayerStore((s) => s.releaseNativeHwndHide);
    const [remaining, setRemaining] = useState(countdownSeconds);

    useLayoutEffect(() => {
        void acquireNativeHwndHide();
        return () => {
            void releaseNativeHwndHide();
        };
    }, [acquireNativeHwndHide, releaseNativeHwndHide]);

    useEffect(() => {
        setRemaining(countdownSeconds);
    }, [countdownSeconds, nextTarget.streamUrl]);

    useEffect(() => {
        if (remaining <= 0) {
            onPlayNow(nextTarget);
            return;
        }
        const timer = window.setTimeout(() => {
            setRemaining((r) => r - 1);
        }, 1000);
        return () => window.clearTimeout(timer);
    }, [remaining, nextTarget, onPlayNow]);

    return (
        <div
            role="status"
            data-testid="up-next-overlay"
            className="sv-no-drag w-72 rounded-[var(--app-radius-xl)] border border-white/15 p-3.5 shadow-2xl"
            style={{
                backgroundColor: 'var(--pc-surface)',
                color: 'var(--pc-text)',
                zIndex: 'var(--app-z-floating)',
            }}
        >
            <div className="flex items-start justify-between gap-2">
                <div>
                    <div className="text-[length:var(--app-text-2xs)] uppercase tracking-wider opacity-70">
                        {t('EMBEDDED_MPV.PLAYER.UP_NEXT')}{' '}
                        {t('EMBEDDED_MPV.PLAYER.UP_NEXT_IN_SECONDS', {
                            seconds: Math.max(0, remaining),
                        })}
                    </div>
                    <div className="mt-1 text-[length:var(--app-text-sm)] font-semibold line-clamp-2">
                        {nextTarget.title}
                    </div>
                </div>
                <Button
                    variant="ghost"
                    size="icon"
                    aria-label={t('CLOSE')}
                    onClick={onDismiss}
                >
                    <X className="w-3.5 h-3.5" />
                </Button>
            </div>
            <div className="mt-3 flex items-center gap-2">
                <Button
                    variant="primary"
                    size="sm"
                    leftIcon={<Play className="w-3.5 h-3.5 fill-current" />}
                    onClick={() => onPlayNow(nextTarget)}
                >
                    {t('EMBEDDED_MPV.PLAYER.PLAY')}
                </Button>
                <Button variant="ghost" size="sm" onClick={onDismiss}>
                    {t('CANCEL')}
                </Button>
            </div>
        </div>
    );
}
