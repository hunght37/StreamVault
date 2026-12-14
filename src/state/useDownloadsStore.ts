import { create } from 'zustand';
import { downloadList, mediaToolsStatus } from '../ipc/tauriBridge';
import type {
    DownloadItem,
    DownloadProgressEvent,
    MediaToolsStatus,
} from '../types';

interface DownloadsState {
    items: DownloadItem[];
    toolsStatus: MediaToolsStatus | null;
    loading: boolean;
    error: string | null;
    loadDownloads: () => Promise<DownloadItem[]>;
    refreshToolsStatus: () => Promise<MediaToolsStatus | null>;
    applyProgressEvent: (evt: DownloadProgressEvent) => void;
    upsertItemLocal: (item: DownloadItem) => void;
    removeItemLocal: (id: number) => void;
}

export const useDownloadsStore = create<DownloadsState>((set, get) => ({
    items: [],
    toolsStatus: null,
    loading: false,
    error: null,

    loadDownloads: async () => {
        set({ loading: true, error: null });
        try {
            const items = await downloadList();
            set({ items, loading: false });
            return items;
        } catch (err) {
            const message = err instanceof Error ? err.message : String(err);
            set({ loading: false, error: message });
            return get().items;
        }
    },

    refreshToolsStatus: async () => {
        try {
            const status = await mediaToolsStatus();
            set({ toolsStatus: status });
            return status;
        } catch {
            return get().toolsStatus;
        }
    },

    applyProgressEvent: (evt: DownloadProgressEvent) => {
        set((state) => ({
            items: state.items.map((item) =>
                item.id === evt.id
                    ? {
                          ...item,
                          status: evt.status,
                          bytesDownloaded: evt.bytesDownloaded,
                          totalBytes: evt.totalBytes ?? item.totalBytes,
                          filePath: evt.filePath ?? item.filePath,
                          errorMessage: evt.errorMessage ?? item.errorMessage,
                      }
                    : item
            ),
        }));
    },

    upsertItemLocal: (item: DownloadItem) => {
        set((state) => {
            const idx = state.items.findIndex((d) => d.id === item.id);
            const items =
                idx >= 0
                    ? state.items.map((d, i) => (i === idx ? item : d))
                    : [item, ...state.items];
            return { items };
        });
    },

    removeItemLocal: (id: number) => {
        set((state) => ({
            items: state.items.filter((d) => d.id !== id),
        }));
    },
}));
