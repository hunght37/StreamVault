import { create } from 'zustand';
import {
    checkForAppUpdate,
    getAppDisplayVersion,
    installPendingAppUpdate,
    type AppUpdateInfo,
    type PendingAppUpdate,
} from '../ipc/updaterBridge';
import { useToastStore } from './useToastStore';

export type UpdaterStatus =
    | 'idle'
    | 'checking'
    | 'up-to-date'
    | 'available'
    | 'downloading'
    | 'installing'
    | 'error';

export interface UpdaterStoreState {
    appVersion: string;
    status: UpdaterStatus;
    availableUpdate: AppUpdateInfo | null;
    downloadedBytes: number;
    totalBytes: number | null;
    error: string | null;
    lastCheckedAt: number | null;
    dialogOpen: boolean;

    initAppVersion: () => Promise<void>;
    checkForUpdates: (options?: {
        silent?: boolean;
        notifyAvailable?: (version: string) => void;
    }) => Promise<void>;
    installUpdate: () => Promise<void>;
    setDialogOpen: (open: boolean) => void;
    resetUpdaterState: () => void;
}

let activePendingUpdate: PendingAppUpdate | null = null;
let notifiedVersion: string | null = null;

function fallbackBuildVersion(): string {
    return typeof __APP_VERSION__ === 'string' && __APP_VERSION__
        ? __APP_VERSION__
        : '0.1.1';
}

export const useUpdaterStore = create<UpdaterStoreState>((set, get) => ({
    appVersion: fallbackBuildVersion(),
    status: 'idle',
    availableUpdate: null,
    downloadedBytes: 0,
    totalBytes: null,
    error: null,
    lastCheckedAt: null,
    dialogOpen: false,

    initAppVersion: async () => {
        const version = await getAppDisplayVersion();
        set({ appVersion: version });
    },

    checkForUpdates: async (options) => {
        const currentStatus = get().status;
        if (
            currentStatus === 'checking' ||
            currentStatus === 'downloading' ||
            currentStatus === 'installing'
        ) {
            return;
        }

        set({ status: 'checking', error: null });
        try {
            const pending = await checkForAppUpdate();
            const now = Date.now();
            if (!pending) {
                activePendingUpdate = null;
                set({
                    status: 'up-to-date',
                    availableUpdate: null,
                    lastCheckedAt: now,
                    error: null,
                });
                return;
            }

            activePendingUpdate = pending;
            set({
                status: 'available',
                availableUpdate: pending.info,
                lastCheckedAt: now,
                error: null,
            });

            if (options?.notifyAvailable && notifiedVersion !== pending.info.version) {
                notifiedVersion = pending.info.version;
                options.notifyAvailable(pending.info.version);
            }
        } catch (err) {
            activePendingUpdate = null;
            if (options?.silent) {
                set({ status: 'idle', error: null });
                return;
            }
            const message = err instanceof Error ? err.message : String(err);
            set({ status: 'error', error: message });
            useToastStore.getState().pushToast({
                message,
                variant: 'danger',
            });
        }
    },

    installUpdate: async () => {
        const pending = activePendingUpdate;
        if (!pending) {
            return;
        }
        const currentStatus = get().status;
        if (currentStatus === 'downloading' || currentStatus === 'installing') {
            return;
        }

        set({
            status: 'downloading',
            downloadedBytes: 0,
            totalBytes: null,
            error: null,
        });

        try {
            await installPendingAppUpdate(pending, (evt) => {
                if (evt.event === 'Started') {
                    set({
                        downloadedBytes: 0,
                        totalBytes: evt.data.contentLength ?? null,
                    });
                } else if (evt.event === 'Progress') {
                    set((state) => ({
                        downloadedBytes: state.downloadedBytes + evt.data.chunkLength,
                    }));
                } else if (evt.event === 'Finished') {
                    set({ status: 'installing' });
                }
            });
        } catch (err) {
            const message = err instanceof Error ? err.message : String(err);
            set({ status: 'error', error: message });
            useToastStore.getState().pushToast({
                message,
                variant: 'danger',
            });
        }
    },

    setDialogOpen: (open) => set({ dialogOpen: open }),

    resetUpdaterState: () => {
        activePendingUpdate = null;
        notifiedVersion = null;
        set({
            appVersion: fallbackBuildVersion(),
            status: 'idle',
            availableUpdate: null,
            downloadedBytes: 0,
            totalBytes: null,
            error: null,
            lastCheckedAt: null,
            dialogOpen: false,
        });
    },
}));
