import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface TauriInvokeDriver {
    invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

let customInvokeDriver: TauriInvokeDriver | null = null;

/**
 * Allows unit tests or browser harnesses to override IPC invocation without
 * mutating `window.__TAURI_INTERNALS__`. Pass `null` to restore default Tauri IPC.
 */
export function setTauriInvokeDriver(driver: TauriInvokeDriver | null): void {
    customInvokeDriver = driver;
}

export function hasTauriInternals(): boolean {
    return (
        typeof window !== 'undefined' &&
        typeof (window as unknown as { __TAURI_INTERNALS__?: { invoke?: unknown } })
            .__TAURI_INTERNALS__?.invoke === 'function'
    );
}

export async function tauriInvoke<T>(
    cmd: string,
    args?: Record<string, unknown>
): Promise<T> {
    if (customInvokeDriver) {
        return customInvokeDriver.invoke<T>(cmd, args);
    }
    return invoke<T>(cmd, args);
}

export async function tauriListen<T>(
    event: string,
    handler: (payload: T) => void
): Promise<UnlistenFn> {
    if (!hasTauriInternals()) {
        return () => {};
    }
    try {
        return await listen<T>(event, (ev) => handler(ev.payload));
    } catch {
        return () => {};
    }
}
