import { getCurrentWindow } from '@tauri-apps/api/window';
import type { StartupWindowMode } from '../../types';

function hasTauriWindowRuntime(): boolean {
    return (
        typeof window !== 'undefined' &&
        typeof (window as unknown as { __TAURI_INTERNALS__?: unknown })
            .__TAURI_INTERNALS__ !== 'undefined'
    );
}

export function getSafeCurrentWindow() {
    if (!hasTauriWindowRuntime()) {
        return null;
    }
    try {
        return getCurrentWindow();
    } catch {
        return null;
    }
}

export async function minimizeAppWindow(): Promise<void> {
    const win = getSafeCurrentWindow();
    if (!win) {
        return;
    }
    try {
        await win.minimize();
    } catch {
        // Ignore in non-Tauri environments
    }
}

export async function toggleMaximizeAppWindow(): Promise<boolean> {
    const win = getSafeCurrentWindow();
    if (!win) {
        return false;
    }
    try {
        await win.toggleMaximize();
        return await win.isMaximized();
    } catch {
        try {
            const wasMax = await win.isMaximized();
            if (wasMax) {
                await win.unmaximize();
            } else {
                await win.maximize();
            }
            return await win.isMaximized();
        } catch {
            return false;
        }
    }
}

export async function isAppWindowMaximized(): Promise<boolean> {
    const win = getSafeCurrentWindow();
    if (!win) {
        return false;
    }
    try {
        return await win.isMaximized();
    } catch {
        return false;
    }
}

export async function isAppWindowFullscreen(): Promise<boolean> {
    const win = getSafeCurrentWindow();
    if (!win) {
        return false;
    }
    try {
        return await win.isFullscreen();
    } catch {
        return false;
    }
}

export async function setAppWindowFullscreen(next: boolean): Promise<boolean> {
    const win = getSafeCurrentWindow();
    if (!win) {
        return false;
    }
    try {
        await win.setFullscreen(next);
    } catch {
        return false;
    }
    try {
        return await win.isFullscreen();
    } catch {
        return next;
    }
}

export async function toggleFullscreenAppWindow(): Promise<boolean> {
    const win = getSafeCurrentWindow();
    if (!win) {
        return false;
    }
    try {
        const current = await win.isFullscreen();
        return await setAppWindowFullscreen(!current);
    } catch {
        return false;
    }
}

export async function closeAppWindow(): Promise<void> {
    const win = getSafeCurrentWindow();
    if (!win) {
        return;
    }
    try {
        await win.close();
    } catch {
        // Ignore in non-Tauri environments
    }
}

export async function applyStartupWindowMode(
    mode: StartupWindowMode
): Promise<void> {
    const win = getSafeCurrentWindow();
    if (!win) {
        return;
    }
    try {
        if (mode === 'fullscreen') {
            await win.setFullscreen(true);
        } else if (mode === 'maximized') {
            await win.maximize();
        }
    } catch {
        // Ignore if window API is unavailable
    }
}
