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
    nextTarget: PlaybackTarget | null;
    playerOpen: boolean;
    isFullscreen: boolean;
    requestPlayback: (target: PlaybackTarget, nextTarget?: PlaybackTarget | null) => void;
    setNextTarget: (nextTarget: PlaybackTarget | null) => void;
    setFullscreen: (fullscreen: boolean) => void;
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
    nextTarget: null,
    playerOpen: false,
    isFullscreen: false,

    requestPlayback: (target: PlaybackTarget, nextTarget: PlaybackTarget | null = null) => {
        set({ playbackTarget: target, nextTarget, playerOpen: true });
    },

    setNextTarget: (nextTarget: PlaybackTarget | null) => {
        set({ nextTarget });
    },

    setFullscreen: (isFullscreen: boolean) => {
        set({ isFullscreen });
    },

    closePlayback: () => {
        set({
            playbackTarget: null,
            nextTarget: null,
            playerOpen: false,
            isFullscreen: false,
        });
    },

    setActiveSession: (engine, sessionId, snapshot = null) => {
        const hiddenCount = get().hwndHiddenCount;
        set({
            activeEngine: engine,
            activeSessionId: sessionId,
            snapshot,
        });
        if (engine === 'native-hwnd' && sessionId && hiddenCount > 0) {
            void mpvSetHidden(sessionId, true).catch(() => {});
        }
    },

    clearSession: () => {
        set({
            activeEngine: null,
            activeSessionId: null,
            snapshot: null,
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
        const nextCount = hwndHiddenCount + 1;
        set({ hwndHiddenCount: nextCount });
        if (
            hwndHiddenCount === 0 &&
            activeEngine === 'native-hwnd' &&
            activeSessionId
        ) {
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
            if (hwndHiddenCount !== 0) {
                set({ hwndHiddenCount: 0 });
            }
            return;
        }
        const nextCount = Math.max(0, hwndHiddenCount - 1);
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
