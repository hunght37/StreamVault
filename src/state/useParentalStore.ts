import { create } from 'zustand';
import {
    getParentalStatus,
    lockParental,
    verifyParentalPin,
} from '../ipc/tauriBridge';
import type { ParentalStatus } from '../types';

interface ParentalState {
    status: ParentalStatus;
    pinDialogOpen: boolean;
    lastActivityAt: number;
    refreshStatus: () => Promise<ParentalStatus>;
    unlockWithPin: (pin: string) => Promise<boolean>;
    lockNow: () => Promise<ParentalStatus>;
    setPinDialogOpen: (open: boolean) => void;
    touchActivity: () => void;
}

const DEFAULT_PARENTAL_STATUS: ParentalStatus = {
    enabled: false,
    unlocked: true,
    active: false,
    hasPin: false,
    relockMinutes: 15,
};

export const useParentalStore = create<ParentalState>((set, get) => ({
    status: DEFAULT_PARENTAL_STATUS,
    pinDialogOpen: false,
    lastActivityAt: Date.now(),

    refreshStatus: async () => {
        try {
            const status = await getParentalStatus();
            if (status && typeof status === 'object' && 'enabled' in status) {
                set({ status });
                return status;
            }
            return get().status;
        } catch {
            return get().status;
        }
    },

    unlockWithPin: async (pin: string) => {
        const ok = await verifyParentalPin(pin);
        if (ok) {
            await get().refreshStatus();
            set({ pinDialogOpen: false, lastActivityAt: Date.now() });
        }
        return ok;
    },

    lockNow: async () => {
        const status = await lockParental();
        if (status && typeof status === 'object' && 'enabled' in status) {
            set({ status });
            return status;
        }
        return get().status;
    },

    setPinDialogOpen: (open: boolean) => set({ pinDialogOpen: open }),
    touchActivity: () => set({ lastActivityAt: Date.now() }),
}));
