import { create } from 'zustand';
import { mpvSetHidden } from '../ipc/tauriBridge';
import type {
    ActiveVideoEngine,
    ExternalPlayerSessionInfo,
    MpvSessionSnapshot,
    PlaybackTarget,
} from '../types';

export interface MultiviewSlotState {
    slot: number;
    sessionId: string | null;
    title: string;
    muted: boolean;
}

interface PlayerState {
    activeEngine: ActiveVideoEngine | null;
    activeSessionId: string | null;
    snapshot: MpvSessionSnapshot | null;
    externalSession: ExternalPlayerSessionInfo | null;
    hwndHiddenCount: number;
    multiviewSlots: MultiviewSlotState[];
    activeAudioSlot: number | null;
    playbackTarget: PlaybackTarget | null;
    playerOpen: boolean;
    requestPlayback: (target: PlaybackTarget) => void;
    closePlayback: () => void;
    setActiveSession: (
        engine: ActiveVideoEngine,
        sessionId: string | null,
        snapshot?: MpvSessionSnapshot | null
    ) => void;
    clearSession: () => void;
    updateSnapshot: (snapshot: MpvSessionSnapshot) => void;
    setExternalSession: (session: ExternalPlayerSessionInfo | null) => void;
    setMultiviewSlots: (slots: MultiviewSlotState[], audioSlot?: number | null) => void;
    acquireNativeHwndHide: () => Promise<void>;
    releaseNativeHwndHide: () => Promise<void>;
}

export const usePlayerStore = create<PlayerState>((set, get) => ({
    activeEngine: null,
    activeSessionId: null,
    snapshot: null,
    externalSession: null,
    hwndHiddenCount: 0,
    multiviewSlots: [],
    activeAudioSlot: null,
    playbackTarget: null,
    playerOpen: false,

    requestPlayback: (target: PlaybackTarget) => {
        set({ playbackTarget: target, playerOpen: true });
    },

    closePlayback: () => {
        set({ playbackTarget: null, playerOpen: false });
    },

    setActiveSession: (engine, sessionId, snapshot = null) => {
        set({
            activeEngine: engine,
            activeSessionId: sessionId,
            snapshot,
            hwndHiddenCount: 0,
        });
    },

    clearSession: () => {
        set({
            activeEngine: null,
            activeSessionId: null,
            snapshot: null,
            hwndHiddenCount: 0,
        });
    },

    updateSnapshot: (snapshot: MpvSessionSnapshot) => {
        if (get().activeSessionId === snapshot.sessionId) {
            set({ snapshot });
        }
    },

    setExternalSession: (session: ExternalPlayerSessionInfo | null) => {
        set({ externalSession: session });
    },

    setMultiviewSlots: (slots, audioSlot = null) => {
        set({ multiviewSlots: slots, activeAudioSlot: audioSlot });
    },

    acquireNativeHwndHide: async () => {
        const { activeEngine, activeSessionId, hwndHiddenCount } = get();
        if (activeEngine !== 'native-hwnd' || !activeSessionId) {
            return;
        }
        const nextCount = hwndHiddenCount + 1;
        set({ hwndHiddenCount: nextCount });
        if (hwndHiddenCount === 0) {
            try {
                await mpvSetHidden(activeSessionId, true);
            } catch {
                // Keep UI interactive even if native session already disposed.
            }
        }
    },

    releaseNativeHwndHide: async () => {
        const { activeEngine, activeSessionId, hwndHiddenCount } = get();
        if (hwndHiddenCount <= 0) {
            return;
        }
        const nextCount = hwndHiddenCount - 1;
        set({ hwndHiddenCount: nextCount });
        if (nextCount === 0 && activeEngine === 'native-hwnd' && activeSessionId) {
            try {
                await mpvSetHidden(activeSessionId, false);
            } catch {
                // Ignore if session was disposed while modal was open.
            }
        }
    },
}));
