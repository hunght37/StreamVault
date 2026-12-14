import { Maximize2, Minimize2, Minus, Square, Tv, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
    closeAppWindow,
    getSafeCurrentWindow,
    isAppWindowFullscreen,
    isAppWindowMaximized,
    minimizeAppWindow,
    toggleFullscreenAppWindow,
    toggleMaximizeAppWindow,
} from './windowControls';

export interface TitleBarControlsProps {
    isFullscreen?: boolean;
    onFullscreenChange?: (fullscreen: boolean) => void;
}

export function TitleBarControls({
    isFullscreen: controlledFullscreen,
    onFullscreenChange,
}: TitleBarControlsProps) {
    const { t } = useTranslation();
    const [maximized, setMaximized] = useState(false);
    const [internalFullscreen, setInternalFullscreen] = useState(false);
    const fullscreen = controlledFullscreen ?? internalFullscreen;

    useEffect(() => {
        let active = true;
        const win = getSafeCurrentWindow();
        if (!win) {
            return;
        }
        void isAppWindowMaximized().then((val) => {
            if (active) {
                setMaximized(val);
            }
        });
        void isAppWindowFullscreen().then((val) => {
            if (active) {
                setInternalFullscreen(val);
            }
        });

        let unlisten: (() => void) | undefined;
        try {
            void win
                .onResized(async () => {
                    const [isMax, isFs] = await Promise.all([
                        isAppWindowMaximized(),
                        isAppWindowFullscreen(),
                    ]);
                    if (active) {
                        setMaximized(isMax);
                        setInternalFullscreen(isFs);
                        onFullscreenChange?.(isFs);
                    }
                })
                .then((fn) => {
                    unlisten = fn;
                })
                .catch(() => {});
        } catch {
            // Ignore in non-Tauri environments
        }

        return () => {
            active = false;
            unlisten?.();
        };
    }, [onFullscreenChange]);

    const handleToggleFullscreen = async () => {
        const next = await toggleFullscreenAppWindow();
        setInternalFullscreen(next);
        onFullscreenChange?.(next);
    };

    const handleToggleMaximize = async () => {
        const next = await toggleMaximizeAppWindow();
        setMaximized(next);
    };

    return (
        <header
            data-tauri-drag-region=""
            onDoubleClick={() => void handleToggleMaximize()}
            className="sv-drag-region h-9 shrink-0 flex items-center justify-between px-3 bg-[var(--app-header-bg)] border-b border-[var(--app-separator)] select-none"
            style={{ zIndex: 'var(--app-z-window-controls)' }}
        >
            <div
                data-tauri-drag-region=""
                className="flex items-center gap-2 min-w-0 pointer-events-none"
            >
                <span className="w-5 h-5 rounded-[var(--app-radius-sm)] bg-[var(--app-selection-surface)] border border-[var(--app-selection-border)] text-[var(--app-selection-text-color)] inline-flex items-center justify-center shrink-0">
                    <Tv className="w-3.5 h-3.5" />
                </span>
                <span className="text-[length:var(--app-text-xs)] font-semibold tracking-tight text-[var(--app-heading-color)] truncate">
                    {t('HOME.TITLE')}
                </span>
            </div>

            <div className="sv-no-drag flex items-center gap-0.5 shrink-0">
                <button
                    type="button"
                    aria-label={
                        fullscreen
                            ? t('EMBEDDED_MPV.PLAYER.EXIT_FULLSCREEN')
                            : t('EMBEDDED_MPV.PLAYER.ENTER_FULLSCREEN')
                    }
                    title="F11"
                    onClick={() => void handleToggleFullscreen()}
                    className="sv-no-drag w-8 h-7 rounded-[var(--app-radius-sm)] inline-flex items-center justify-center text-[var(--app-muted-color)] hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)] transition-colors cursor-pointer"
                >
                    {fullscreen ? (
                        <Minimize2 className="w-3.5 h-3.5" />
                    ) : (
                        <Maximize2 className="w-3.5 h-3.5" />
                    )}
                </button>
                <button
                    type="button"
                    aria-label={t('WORKSPACE.SHELL.WINDOW_MINIMIZE')}
                    onClick={() => void minimizeAppWindow()}
                    className="sv-no-drag w-9 h-7 rounded-[var(--app-radius-sm)] inline-flex items-center justify-center text-[var(--app-muted-color)] hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)] transition-colors cursor-pointer"
                >
                    <Minus className="w-3.5 h-3.5" />
                </button>
                <button
                    type="button"
                    aria-label={
                        maximized
                            ? t('WORKSPACE.SHELL.WINDOW_RESTORE')
                            : t('WORKSPACE.SHELL.WINDOW_MAXIMIZE')
                    }
                    onClick={() => void handleToggleMaximize()}
                    className="sv-no-drag w-9 h-7 rounded-[var(--app-radius-sm)] inline-flex items-center justify-center text-[var(--app-muted-color)] hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)] transition-colors cursor-pointer"
                >
                    <Square className="w-3 h-3" />
                </button>
                <button
                    type="button"
                    aria-label={t('WORKSPACE.SHELL.WINDOW_CLOSE')}
                    onClick={() => void closeAppWindow()}
                    className="sv-no-drag w-9 h-7 rounded-[var(--app-radius-sm)] inline-flex items-center justify-center text-[var(--app-muted-color)] hover:bg-[var(--app-danger-surface)] hover:text-[var(--app-danger-text)] transition-colors cursor-pointer"
                >
                    <X className="w-3.5 h-3.5" />
                </button>
            </div>
        </header>
    );
}
