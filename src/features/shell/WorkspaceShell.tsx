import { ExternalLink, X } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, ToastHost } from '../../components/ui';
import {
    useKeyboardShortcuts,
    useParentalRelock,
    useWindowBackGestures,
} from '../../hooks';
import { closeExternalPlayer } from '../../ipc/tauriBridge';
import { usePlayerStore, useSettingsStore } from '../../state';
import { CommandPalette } from './CommandPalette';
import { ContextPanel } from './ContextPanel';
import { KeyboardShortcutsDialog } from './KeyboardShortcutsDialog';
import { LeftRail } from './LeftRail';
import { ParentalLockModal } from './ParentalLockModal';
import { TitleBarControls } from './TitleBarControls';
import { TopHeader } from './TopHeader';
import { UpdateAvailableDialog } from './UpdateAvailableDialog';

export interface WorkspaceShellProps {
    children: ReactNode;
}

export function WorkspaceShell({ children }: WorkspaceShellProps) {
    const { t } = useTranslation();
    const isFullscreen = usePlayerStore((s) => s.isFullscreen);
    const playerOpen = usePlayerStore((s) => s.playerOpen);
    const setFullscreen = usePlayerStore((s) => s.setFullscreen);

    const externalSession = usePlayerStore((s) => s.externalSession);
    const setExternalSession = usePlayerStore((s) => s.setExternalSession);
    const showExternalPlaybackBar = useSettingsStore(
        (s) => s.settings.showExternalPlaybackBar
    );

    useKeyboardShortcuts({
        onFullscreenChanged: setFullscreen,
    });
    useWindowBackGestures();
    useParentalRelock();

    return (
        <div className="h-screen w-screen overflow-hidden flex flex-col bg-[var(--app-shell-bg)] text-[var(--app-on-surface)]">
            <TitleBarControls
                isFullscreen={isFullscreen}
                hidden={isFullscreen && playerOpen}
                onFullscreenChange={setFullscreen}
            />

            <div className="flex-1 min-h-0 flex overflow-hidden">
                <LeftRail />

                <div className="flex-1 min-w-0 min-h-0 flex flex-col bg-[var(--app-content-bg)]">
                    <TopHeader />

                    <div className="flex-1 min-h-0 flex overflow-hidden">
                        <main className="flex-1 min-w-0 min-h-0 overflow-y-auto">
                            {children}
                        </main>
                        <ContextPanel />
                    </div>

                    {showExternalPlaybackBar && externalSession ? (
                        <footer
                            role="status"
                            aria-label={t('REMOTE_CONTROL.NOW_PLAYING')}
                            className="h-10 shrink-0 px-4 flex items-center justify-between gap-3 bg-[var(--app-header-bg)] border-t border-[var(--app-separator)]"
                        >
                            <div className="flex items-center gap-2 min-w-0">
                                <ExternalLink className="w-4 h-4 text-[var(--app-selection-text-color)] shrink-0" />
                                <span className="sv-mono text-[length:var(--app-text-2xs)] uppercase px-1.5 py-0.5 rounded bg-[var(--app-selection-surface)] text-[var(--app-selection-text-color)] shrink-0">
                                    {externalSession.player}.exe
                                </span>
                                <span className="text-[length:var(--app-text-sm)] font-medium text-[var(--app-heading-color)] truncate">
                                    {externalSession.title}
                                </span>
                            </div>
                            <Button
                                variant="ghost"
                                size="sm"
                                leftIcon={<X className="w-3.5 h-3.5" />}
                                onClick={() => {
                                    void closeExternalPlayer(
                                        externalSession.sessionId
                                    ).finally(() => setExternalSession(null));
                                }}
                            >
                                {t('CLOSE')}
                            </Button>
                        </footer>
                    ) : null}
                </div>
            </div>

            <ToastHost />
            <CommandPalette />
            <KeyboardShortcutsDialog />
            <ParentalLockModal />
            <UpdateAvailableDialog />
        </div>
    );
}
