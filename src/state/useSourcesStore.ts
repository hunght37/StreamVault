import { create } from 'zustand';
import { listPlaylists } from '../ipc/tauriBridge';
import type { DbOperationEvent, Playlist } from '../types';

interface SourcesState {
    playlists: Playlist[];
    activePlaylistId: string | null;
    loading: boolean;
    error: string | null;
    operationProgress: Record<string, DbOperationEvent>;
    loadPlaylists: () => Promise<Playlist[]>;
    setActivePlaylist: (id: string | null) => void;
    upsertPlaylistLocal: (playlist: Playlist) => void;
    removePlaylistLocal: (id: string) => void;
    setOperationProgress: (evt: DbOperationEvent) => void;
    clearOperationProgress: (operationId: string) => void;
}

export const useSourcesStore = create<SourcesState>((set, get) => ({
    playlists: [],
    activePlaylistId: null,
    loading: false,
    error: null,
    operationProgress: {},

    loadPlaylists: async () => {
        set({ loading: true, error: null });
        try {
            const items = await listPlaylists();
            const currentActive = get().activePlaylistId;
            const nextActive =
                currentActive && items.some((p) => p._id === currentActive)
                    ? currentActive
                    : (items[0]?._id ?? null);
            set({ playlists: items, activePlaylistId: nextActive, loading: false });
            return items;
        } catch (err) {
            const message = err instanceof Error ? err.message : String(err);
            set({ loading: false, error: message });
            return [];
        }
    },

    setActivePlaylist: (id: string | null) => {
        set({ activePlaylistId: id });
    },

    upsertPlaylistLocal: (playlist: Playlist) => {
        set((state) => {
            const idx = state.playlists.findIndex((p) => p._id === playlist._id);
            const isNew = idx < 0;
            const next = isNew
                ? [playlist, ...state.playlists]
                : state.playlists.map((p, i) => (i === idx ? playlist : p));
            return {
                playlists: next,
                activePlaylistId: isNew
                    ? playlist._id
                    : (state.activePlaylistId ?? playlist._id),
            };
        });
    },

    removePlaylistLocal: (id: string) => {
        set((state) => {
            const next = state.playlists.filter((p) => p._id !== id);
            const activePlaylistId =
                state.activePlaylistId === id
                    ? (next[0]?._id ?? null)
                    : state.activePlaylistId;
            return { playlists: next, activePlaylistId };
        });
    },

    setOperationProgress: (evt: DbOperationEvent) => {
        if (
            evt.phase === 'completed' ||
            evt.phase === 'canceled' ||
            evt.phase === 'failed'
        ) {
            get().clearOperationProgress(evt.operationId);
            return;
        }
        set((state) => ({
            operationProgress: {
                ...state.operationProgress,
                [evt.operationId]: evt,
            },
        }));
    },

    clearOperationProgress: (operationId: string) => {
        set((state) => {
            const next = { ...state.operationProgress };
            delete next[operationId];
            return { operationProgress: next };
        });
    },
}));
