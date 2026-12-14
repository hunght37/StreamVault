import { create } from 'zustand';
import { dvrList } from '../ipc/tauriBridge';
import type { DvrStatusEvent, RecordingItem } from '../types';

interface DvrState {
    recordings: RecordingItem[];
    loading: boolean;
    error: string | null;
    loadRecordings: () => Promise<RecordingItem[]>;
    applyStatusEvent: (evt: DvrStatusEvent) => void;
    upsertRecordingLocal: (recording: RecordingItem) => void;
    removeRecordingLocal: (id: number) => void;
}

export const useDvrStore = create<DvrState>((set, get) => ({
    recordings: [],
    loading: false,
    error: null,

    loadRecordings: async () => {
        set({ loading: true, error: null });
        try {
            const recordings = await dvrList();
            set({ recordings, loading: false });
            return recordings;
        } catch (err) {
            const message = err instanceof Error ? err.message : String(err);
            set({ loading: false, error: message });
            return get().recordings;
        }
    },

    applyStatusEvent: (evt: DvrStatusEvent) => {
        set((state) => ({
            recordings: state.recordings.map((rec) =>
                rec.id === evt.id
                    ? {
                          ...rec,
                          status: evt.status,
                          filePath: evt.filePath ?? rec.filePath,
                          fileSizeBytes: evt.fileSizeBytes,
                          errorMessage: evt.errorMessage ?? rec.errorMessage,
                      }
                    : rec
            ),
        }));
    },

    upsertRecordingLocal: (recording: RecordingItem) => {
        set((state) => {
            const idx = state.recordings.findIndex((r) => r.id === recording.id);
            const recordings =
                idx >= 0
                    ? state.recordings.map((r, i) => (i === idx ? recording : r))
                    : [recording, ...state.recordings];
            return { recordings };
        });
    },

    removeRecordingLocal: (id: number) => {
        set((state) => ({
            recordings: state.recordings.filter((r) => r.id !== id),
        }));
    },
}));
