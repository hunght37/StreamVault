import { create } from 'zustand';
import { dvrList } from '../ipc/tauriBridge';
import type { DvrStatusEvent, RecordingItem } from '../types';

interface DvrState {
    recordings: RecordingItem[];
    pendingStatusById: Record<number, DvrStatusEvent>;
    loading: boolean;
    error: string | null;
    loadRecordings: () => Promise<RecordingItem[]>;
    applyStatusEvent: (evt: DvrStatusEvent) => void;
    upsertRecordingLocal: (recording: RecordingItem) => void;
    removeRecordingLocal: (id: number) => void;
}

function mergeRecordingStatus(rec: RecordingItem, evt: DvrStatusEvent): RecordingItem {
    return {
        ...rec,
        status: evt.status,
        filePath: evt.filePath ?? rec.filePath,
        fileSizeBytes: evt.fileSizeBytes,
        errorMessage: evt.errorMessage ?? rec.errorMessage,
    };
}

export const useDvrStore = create<DvrState>((set, get) => ({
    recordings: [],
    pendingStatusById: {},
    loading: false,
    error: null,

    loadRecordings: async () => {
        set({ loading: true, error: null });
        try {
            const recordings = await dvrList();
            set({ recordings, pendingStatusById: {}, loading: false });
            return recordings;
        } catch (err) {
            const message = err instanceof Error ? err.message : String(err);
            set({ loading: false, error: message });
            return get().recordings;
        }
    },

    applyStatusEvent: (evt: DvrStatusEvent) => {
        set((state) => {
            const exists = state.recordings.some((rec) => rec.id === evt.id);
            if (!exists) {
                return {
                    pendingStatusById: {
                        ...state.pendingStatusById,
                        [evt.id]: evt,
                    },
                };
            }
            return {
                recordings: state.recordings.map((rec) =>
                    rec.id === evt.id ? mergeRecordingStatus(rec, evt) : rec
                ),
            };
        });
    },

    upsertRecordingLocal: (recording: RecordingItem) => {
        set((state) => {
            const pending = state.pendingStatusById[recording.id];
            const effective = pending ? mergeRecordingStatus(recording, pending) : recording;
            const idx = state.recordings.findIndex((r) => r.id === effective.id);
            const recordings =
                idx >= 0
                    ? state.recordings.map((r, i) => (i === idx ? effective : r))
                    : [effective, ...state.recordings];
            if (!pending) {
                return { recordings };
            }
            const nextPending = { ...state.pendingStatusById };
            delete nextPending[recording.id];
            return { recordings, pendingStatusById: nextPending };
        });
    },

    removeRecordingLocal: (id: number) => {
        set((state) => {
            const nextPending = { ...state.pendingStatusById };
            delete nextPending[id];
            return {
                recordings: state.recordings.filter((r) => r.id !== id),
                pendingStatusById: nextPending,
            };
        });
    },
}));
