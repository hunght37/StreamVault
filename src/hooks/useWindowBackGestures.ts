import { useEffect } from 'react';
import { useNavigationStore } from '../state';
import { markBackKeyEventHandled } from './useKeyboardShortcuts';

export interface UseWindowBackGesturesOptions {
    enabled?: boolean;
}

/**
 * Supports Windows mouse Back button (`button === 3`) and `Alt+ArrowLeft`
 * navigation back across workspace routes.
 */
export function useWindowBackGestures(
    options: UseWindowBackGesturesOptions = {}
): void {
    const { enabled = true } = options;

    useEffect(() => {
        if (!enabled || typeof window === 'undefined') {
            return;
        }

        const handleMouseUp = (event: MouseEvent) => {
            if (event.button === 3) {
                event.preventDefault();
                useNavigationStore.getState().goBack();
            }
        };

        const handleKeyDown = (event: KeyboardEvent) => {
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
            }
        };

        window.addEventListener('mouseup', handleMouseUp);
        window.addEventListener('keydown', handleKeyDown);
        return () => {
            window.removeEventListener('mouseup', handleMouseUp);
            window.removeEventListener('keydown', handleKeyDown);
        };
    }, [enabled]);
}
