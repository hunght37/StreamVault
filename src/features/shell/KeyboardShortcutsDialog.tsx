import { useTranslation } from 'react-i18next';
import { Button, DialogShell } from '../../components/ui';
import { useNavigationStore } from '../../state';

interface ShortcutRow {
    keys: string;
    labelKey: string;
}

const SHORTCUT_ROWS: readonly ShortcutRow[] = [
    { keys: 'Ctrl + K', labelKey: 'WORKSPACE.SHELL.OPEN_COMMAND_PALETTE' },
    { keys: '?', labelKey: 'SETTINGS.KEYBOARD_SHORTCUTS' },
    { keys: 'F11', labelKey: 'EMBEDDED_MPV.PLAYER.ENTER_FULLSCREEN' },
    { keys: 'Alt + Left / Mouse 4', labelKey: 'BACK' },
    { keys: 'Space', labelKey: 'EMBEDDED_MPV.PLAYER.PLAY' },
    { keys: 'M', labelKey: 'EMBEDDED_MPV.PLAYER.MUTE' },
    { keys: 'F', labelKey: 'EMBEDDED_MPV.PLAYER.ENTER_FULLSCREEN' },
    { keys: '0 – 9', labelKey: 'WORKSPACE.SHELL.RAIL_LIVE' },
];

export function KeyboardShortcutsDialog() {
    const { t } = useTranslation();
    const open = useNavigationStore((s) => s.shortcutsDialogOpen);
    const setOpen = useNavigationStore((s) => s.setShortcutsDialogOpen);

    return (
        <DialogShell
            open={open}
            onClose={() => setOpen(false)}
            title={t('WORKSPACE.SHORTCUTS.TITLE')}
            subtitle={t('WORKSPACE.SHORTCUTS.SUBTITLE')}
            size="md"
            footer={
                <Button variant="primary" size="sm" onClick={() => setOpen(false)}>
                    {t('CLOSE')}
                </Button>
            }
        >
            <div className="divide-y divide-[var(--app-separator)]">
                {SHORTCUT_ROWS.map((row) => (
                    <div
                        key={row.keys}
                        className="py-2.5 flex items-center justify-between gap-4"
                    >
                        <span className="text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]">
                            {t(row.labelKey)}
                        </span>
                        <kbd className="sv-mono px-2 py-0.5 rounded-[var(--app-radius-xs)] bg-[var(--app-neutral-tag-surface)] border border-[var(--app-line-strong)] text-[length:var(--app-text-xs)] text-[var(--app-heading-color)] shrink-0">
                            {row.keys}
                        </kbd>
                    </div>
                ))}
            </div>
        </DialogShell>
    );
}
