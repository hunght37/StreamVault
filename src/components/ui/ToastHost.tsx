import { X } from 'lucide-react';
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useToastStore, type ToastVariant } from '../../state';

const ACCENT_DOT: Record<ToastVariant, string> = {
    info: 'bg-[var(--app-status-info)]',
    success: 'bg-[var(--app-status-success)]',
    warning: 'bg-[var(--app-status-warning)]',
    danger: 'bg-[var(--app-status-danger)]',
};

export function ToastHost() {
    const { t } = useTranslation();
    const toasts = useToastStore((s) => s.toasts);
    const dismissToast = useToastStore((s) => s.dismissToast);

    useEffect(() => {
        if (toasts.length === 0) {
            return;
        }
        const timers = toasts
            .filter((item) => item.durationMs > 0)
            .map((item) =>
                window.setTimeout(() => dismissToast(item.id), item.durationMs)
            );
        return () => {
            for (const timer of timers) {
                window.clearTimeout(timer);
            }
        };
    }, [toasts, dismissToast]);

    if (toasts.length === 0) {
        return null;
    }

    return (
        <div
            aria-live="polite"
            className="sv-no-drag fixed bottom-4 right-4 flex flex-col gap-2 max-w-sm w-full pointer-events-none"
            style={{ zIndex: 'var(--app-z-floating)' }}
        >
            {toasts.map((toast) => (
                <div
                    key={toast.id}
                    role="status"
                    className="pointer-events-auto flex items-center gap-3 px-3.5 py-2.5 rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] text-[var(--app-heading-color)]"
                    style={{ boxShadow: 'var(--app-elev-4)' }}
                >
                    <span
                        aria-hidden="true"
                        className={[
                            'w-2 h-2 rounded-full shrink-0',
                            ACCENT_DOT[toast.variant],
                        ].join(' ')}
                    />
                    <span className="flex-1 text-[length:var(--app-text-sm)] font-medium leading-snug">
                        {toast.message}
                    </span>
                    {toast.actionLabel && toast.onAction ? (
                        <button
                            type="button"
                            onClick={() => {
                                toast.onAction?.();
                                dismissToast(toast.id);
                            }}
                            className="text-[length:var(--app-text-xs)] font-semibold text-[var(--app-selection-text-color)] hover:underline cursor-pointer shrink-0"
                        >
                            {toast.actionLabel}
                        </button>
                    ) : null}
                    <button
                        type="button"
                        aria-label={t('CLOSE')}
                        onClick={() => dismissToast(toast.id)}
                        className="p-1 rounded-[var(--app-radius-sm)] text-[var(--app-muted-color)] hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)] cursor-pointer shrink-0"
                    >
                        <X className="w-3.5 h-3.5" />
                    </button>
                </div>
            ))}
        </div>
    );
}
