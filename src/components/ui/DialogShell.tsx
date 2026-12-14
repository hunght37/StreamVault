import { X } from 'lucide-react';
import { useEffect, useId, useLayoutEffect, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { usePlayerStore } from '../../state';
import { Button } from './Button';

export type DialogSize = 'sm' | 'md' | 'lg' | 'xl';

export interface DialogShellProps {
    open: boolean;
    onClose: () => void;
    title: string;
    subtitle?: string;
    size?: DialogSize;
    disableBackdropClose?: boolean;
    footer?: ReactNode;
    children: ReactNode;
    className?: string;
}

const SIZE_WIDTH: Record<DialogSize, string> = {
    sm: 'max-w-[420px]',
    md: 'max-w-[540px]',
    lg: 'max-w-[720px]',
    xl: 'max-w-[920px]',
};

/**
 * Shared modal shell.
 * CRITICAL INVARIANT: Whenever `open` is true and a `NativeHwnd` libmpv session
 * is active, acquires `mpv_set_hidden(sessionId, true)` before displaying and
 * releases (`mpv_set_hidden(sessionId, false)`) on close or unmount.
 */
export function DialogShell({
    open,
    onClose,
    title,
    subtitle,
    size = 'md',
    disableBackdropClose = false,
    footer,
    children,
    className = '',
}: DialogShellProps) {
    const { t } = useTranslation();
    const titleId = useId();
    const subtitleId = useId();
    const acquireNativeHwndHide = usePlayerStore((s) => s.acquireNativeHwndHide);
    const releaseNativeHwndHide = usePlayerStore((s) => s.releaseNativeHwndHide);

    useLayoutEffect(() => {
        if (!open) {
            return;
        }
        void acquireNativeHwndHide();
        return () => {
            void releaseNativeHwndHide();
        };
    }, [open, acquireNativeHwndHide, releaseNativeHwndHide]);

    useEffect(() => {
        if (!open) {
            return;
        }
        const handleKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                event.stopPropagation();
                onClose();
            }
        };
        window.addEventListener('keydown', handleKeyDown);
        return () => window.removeEventListener('keydown', handleKeyDown);
    }, [open, onClose]);

    if (!open) {
        return null;
    }

    return (
        <div
            className="sv-no-drag fixed inset-0 flex items-center justify-center p-4"
            style={{
                zIndex: 'var(--app-z-overlay)',
                backgroundColor: 'var(--app-popover-backdrop)',
            }}
            onMouseDown={(e) => {
                if (!disableBackdropClose && e.target === e.currentTarget) {
                    onClose();
                }
            }}
        >
            <div
                role="dialog"
                aria-modal="true"
                aria-labelledby={titleId}
                aria-describedby={subtitle ? subtitleId : undefined}
                className={[
                    'w-full flex flex-col max-h-[88vh] overflow-hidden rounded-[var(--app-radius-3xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] text-[var(--app-heading-color)]',
                    SIZE_WIDTH[size],
                    className,
                ].join(' ')}
                style={{ boxShadow: 'var(--app-popover-shadow)' }}
            >
                <header className="flex items-start justify-between gap-4 px-5 py-4 border-b border-[var(--app-widget-header-border)] bg-[var(--app-widget-header-bg)]">
                    <div className="min-w-0">
                        <h2
                            id={titleId}
                            className="m-0 text-[length:var(--app-text-xl)] font-semibold text-[var(--app-heading-color)] truncate"
                        >
                            {title}
                        </h2>
                        {subtitle ? (
                            <p
                                id={subtitleId}
                                className="mt-1 mb-0 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]"
                            >
                                {subtitle}
                            </p>
                        ) : null}
                    </div>
                    <Button
                        variant="ghost"
                        size="icon"
                        aria-label={t('CLOSE_DIALOG')}
                        onClick={onClose}
                    >
                        <X className="w-4 h-4" />
                    </Button>
                </header>

                <div className="flex-1 overflow-y-auto px-5 py-4 text-[length:var(--app-text-sm)] text-[var(--app-body-color)]">
                    {children}
                </div>

                {footer ? (
                    <footer className="flex items-center justify-end gap-2 px-5 py-3 border-t border-[var(--app-widget-header-border)] bg-[var(--app-widget-header-bg)]">
                        {footer}
                    </footer>
                ) : null}
            </div>
        </div>
    );
}
