import { useEffect } from 'react';
import { toggleFullscreenAppWindow } from '../features/shell/windowControls';
import { useNavigationStore } from '../state';

const handledBackKeyEvents = new WeakSet<KeyboardEvent>();

export function markBackKeyEventHandled(event: KeyboardEvent): boolean {
    if (handledBackKeyEvents.has(event)) {
        return false;
    }
    handledBackKeyEvents.add(event);
    return true;
}

function isEditableTarget(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) {
        return false;
    }
    const tag = target.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') {
        return true;
    }
    return target.isContentEditable;
}

export interface UseKeyboardShortcutsOptions {
    enabled?: boolean;
    onFullscreenChanged?: (fullscreen: boolean) => void;
}

/**
 * Global workspace keyboard shortcuts:
 * - Ctrl+K: Toggle Command Palette
 * - ?: Open Keyboard Shortcuts dialog (when not typing in an input)
 * - F11: Toggle fullscreen window
 * - Alt+ArrowLeft: Navigate back
 */
export function useKeyboardShortcuts(
    options: UseKeyboardShortcutsOptions = {}
): void {
    const { enabled = true, onFullscreenChanged } = options;

    useEffect(() => {
        if (!enabled || typeof window === 'undefined') {
            return;
        }

        const handleKeyDown = (event: KeyboardEvent) => {
            if (event.ctrlKey && !event.altKey && event.key.toLowerCase() === 'k') {
                event.preventDefault();
                const nav = useNavigationStore.getState();
                nav.setCommandPaletteOpen(!nav.commandPaletteOpen);
                return;
            }

            if (event.key === 'F11') {
                event.preventDefault();
                void toggleFullscreenAppWindow().then((next) => {
                    onFullscreenChanged?.(next);
                });
                return;
            }

            if (
                event.altKey &&
                !event.ctrlKey &&
                !event.metaKey &&
                event.key === 'ArrowLeft'
            ) {
                event.preventDefault();
                if (markBackKeyEventHandled(event)) {
                    useNavigationStore.getState().goBack();
                }
                return;
            }

            if (
                event.key === '?' &&
                !event.ctrlKey &&
                !event.metaKey &&
                !event.altKey &&
                !isEditableTarget(event.target)
            ) {
                event.preventDefault();
                const nav = useNavigationStore.getState();
                nav.setShortcutsDialogOpen(!nav.shortcutsDialogOpen);
            }
        };

        window.addEventListener('keydown', handleKeyDown);
        return () => window.removeEventListener('keydown', handleKeyDown);
    }, [enabled, onFullscreenChanged]);
}
