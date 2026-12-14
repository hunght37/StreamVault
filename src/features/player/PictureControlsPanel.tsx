import { RotateCcw, Sliders, X } from 'lucide-react';
import { useLayoutEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { mpvCommand } from '../../ipc/tauriBridge';
import { usePlayerStore } from '../../state';
import type { MpvPictureAdjustments } from '../../types';

export interface PictureControlsPanelProps {
    open: boolean;
    sessionId: string | null;
    values: MpvPictureAdjustments;
    onClose: () => void;
    onValuesChange?: (next: MpvPictureAdjustments) => void;
}

const DEFAULT_PICTURE: MpvPictureAdjustments = {
    brightness: 0,
    contrast: 0,
    saturation: 0,
    gamma: 0,
    hue: 0,
};

const FIELDS: Array<{ key: keyof MpvPictureAdjustments; labelKey: string }> = [
    { key: 'brightness', labelKey: 'PLAYER_PICTURE.BRIGHTNESS' },
    { key: 'contrast', labelKey: 'PLAYER_PICTURE.CONTRAST' },
    { key: 'saturation', labelKey: 'PLAYER_PICTURE.SATURATION' },
    { key: 'gamma', labelKey: 'PLAYER_PICTURE.GAMMA' },
    { key: 'hue', labelKey: 'PLAYER_PICTURE.HUE' },
];

export function PictureControlsPanel({
    open,
    sessionId,
    values,
    onClose,
    onValuesChange,
}: PictureControlsPanelProps) {
    const { t } = useTranslation();
    const acquireNativeHwndHide = usePlayerStore((s) => s.acquireNativeHwndHide);
    const releaseNativeHwndHide = usePlayerStore((s) => s.releaseNativeHwndHide);
    const [comparing, setComparing] = useState(false);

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

    const applyAdjustments = (next: MpvPictureAdjustments) => {
        onValuesChange?.(next);
        if (sessionId) {
            void mpvCommand(sessionId, {
                type: 'set-picture-adjustments',
                values: next,
            }).catch(() => {});
        }
    };

    const handleCompare = (active: boolean) => {
        setComparing(active);
        if (sessionId) {
            void mpvCommand(sessionId, {
                type: 'set-picture-adjustments',
                values: active ? DEFAULT_PICTURE : values,
            }).catch(() => {});
        }
    };

    return (
        <div
            role="dialog"
            aria-label={t('PLAYER_PICTURE.TITLE')}
            className="sv-no-drag w-72 rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] p-3.5 shadow-xl"
            style={{
                backgroundColor: 'var(--pc-surface)',
                color: 'var(--pc-text)',
                zIndex: 'var(--app-z-popover)',
            }}
        >
            <div className="flex items-center justify-between gap-2 pb-2 mb-3 border-b border-white/10">
                <div className="flex items-center gap-2 text-[length:var(--app-text-sm)] font-semibold">
                    <Sliders className="w-4 h-4" />
                    <span>{t('PLAYER_PICTURE.TITLE')}</span>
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

            <div className="space-y-2.5">
                {FIELDS.map((field) => {
                    const val = values[field.key];
                    return (
                        <label key={field.key} className="block">
                            <div className="flex items-center justify-between text-[length:var(--app-text-xs)] mb-1">
                                <span>{t(field.labelKey)}</span>
                                <span className="sv-mono opacity-80">{val}</span>
                            </div>
                            <input
                                type="range"
                                min={-100}
                                max={100}
                                step={1}
                                value={val}
                                onChange={(e) =>
                                    applyAdjustments({
                                        ...values,
                                        [field.key]: Number(e.target.value),
                                    })
                                }
                                className="w-full accent-[var(--pc-accent)] cursor-pointer"
                            />
                        </label>
                    );
                })}
            </div>

            <div className="mt-3 pt-2.5 border-t border-white/10 flex items-center justify-between gap-2">
                <Button
                    variant={comparing ? 'primary' : 'secondary'}
                    size="sm"
                    onMouseDown={() => handleCompare(true)}
                    onMouseUp={() => handleCompare(false)}
                    onMouseLeave={() => comparing && handleCompare(false)}
                >
                    {t('PLAYER_PICTURE.COMPARE')}
                </Button>
                <Button
                    variant="ghost"
                    size="sm"
                    leftIcon={<RotateCcw className="w-3.5 h-3.5" />}
                    onClick={() => applyAdjustments(DEFAULT_PICTURE)}
                >
                    {t('PLAYER_PICTURE.RESET_ALL')}
                </Button>
            </div>
        </div>
    );
}
