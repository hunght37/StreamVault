import { create } from 'zustand';

export type ToastVariant = 'info' | 'success' | 'warning' | 'danger';

export interface ToastItem {
    id: string;
    message: string;
    variant: ToastVariant;
    actionLabel?: string;
    onAction?: () => void;
    durationMs: number;
}

interface ToastState {
    toasts: ToastItem[];
    pushToast: (opts: {
        message: string;
        variant?: ToastVariant;
        actionLabel?: string;
        onAction?: () => void;
        durationMs?: number;
    }) => string;
    dismissToast: (id: string) => void;
    clearToasts: () => void;
}

let toastSeq = 0;

export const useToastStore = create<ToastState>((set) => ({
    toasts: [],

    pushToast: ({
        message,
        variant = 'info',
        actionLabel,
        onAction,
        durationMs = 4500,
    }) => {
        const id = `sv-toast-${++toastSeq}`;
        set((state) => ({
            toasts: [
                ...state.toasts.slice(-4),
                { id, message, variant, actionLabel, onAction, durationMs },
            ],
        }));
        return id;
    },

    dismissToast: (id: string) => {
        set((state) => ({
            toasts: state.toasts.filter((t) => t.id !== id),
        }));
    },

    clearToasts: () => set({ toasts: [] }),
}));
