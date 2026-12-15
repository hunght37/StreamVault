import { getVersion } from '@tauri-apps/api/app';
import { relaunch } from '@tauri-apps/plugin-process';
import { check, type DownloadEvent } from '@tauri-apps/plugin-updater';
import { hasTauriInternals, tauriInvoke } from './core';

export interface AppUpdateInfo {
    version: string;
    currentVersion: string;
    date?: string;
    body?: string;
}

export type UpdateDownloadProgressEvent =
    | { event: 'Started'; data: { contentLength?: number } }
    | { event: 'Progress'; data: { chunkLength: number } }
    | { event: 'Finished' };

export interface PendingAppUpdate {
    info: AppUpdateInfo;
    download: (
        onEvent?: (evt: UpdateDownloadProgressEvent) => void
    ) => Promise<void>;
    install: () => Promise<void>;
}

export interface UpdaterDriver {
    getVersion?: () => Promise<string>;
    check: () => Promise<PendingAppUpdate | null>;
    relaunch?: () => Promise<void>;
}

let customUpdaterDriver: UpdaterDriver | null = null;

/**
 * Allows unit tests to inject a deterministic updater backend without
 * monkey-patching Tauri plugin modules.
 */
export function setUpdaterDriver(driver: UpdaterDriver | null): void {
    customUpdaterDriver = driver;
}

function getBuildFallbackVersion(): string {
    return typeof __APP_VERSION__ === 'string' && __APP_VERSION__
        ? __APP_VERSION__
        : '0.1.1';
}

export async function getAppDisplayVersion(): Promise<string> {
    if (customUpdaterDriver?.getVersion) {
        try {
            return await customUpdaterDriver.getVersion();
        } catch {
            return getBuildFallbackVersion();
        }
    }
    if (!hasTauriInternals()) {
        return getBuildFallbackVersion();
    }
    try {
        return await getVersion();
    } catch {
        return getBuildFallbackVersion();
    }
}

export async function prepareForUpdateRestart(): Promise<void> {
    if (!hasTauriInternals()) {
        return;
    }
    await tauriInvoke<void>('prepare_for_update_restart');
}

function mapDownloadEvent(evt: DownloadEvent): UpdateDownloadProgressEvent {
    if (evt.event === 'Started') {
        return {
            event: 'Started',
            data: { contentLength: evt.data.contentLength },
        };
    }
    if (evt.event === 'Progress') {
        return {
            event: 'Progress',
            data: { chunkLength: evt.data.chunkLength },
        };
    }
    return { event: 'Finished' };
}

export async function checkForAppUpdate(): Promise<PendingAppUpdate | null> {
    if (customUpdaterDriver) {
        return customUpdaterDriver.check();
    }
    if (!hasTauriInternals()) {
        return null;
    }
    const update = await check();
    if (!update) {
        return null;
    }
    return {
        info: {
            version: update.version,
            currentVersion: update.currentVersion,
            date: update.date,
            body: update.body,
        },
        download: async (onEvent) => {
            await update.download((evt) => {
                onEvent?.(mapDownloadEvent(evt));
            });
        },
        install: async () => {
            await update.install();
        },
    };
}

export async function installPendingAppUpdate(
    pending: PendingAppUpdate,
    onEvent?: (evt: UpdateDownloadProgressEvent) => void
): Promise<void> {
    await pending.download(onEvent);
    await prepareForUpdateRestart().catch(() => {
        // Ignore cleanup errors in unit/shim environments
    });
    await pending.install();
    if (customUpdaterDriver?.relaunch) {
        await customUpdaterDriver.relaunch();
    } else if (hasTauriInternals()) {
        await relaunch().catch(() => {
            // Windows NSIS/MSI install calls std::process::exit(0) after relaunch scheduling
        });
    }
}
