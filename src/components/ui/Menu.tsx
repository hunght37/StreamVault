import { Check } from 'lucide-react';
import {
    useCallback,
    useEffect,
    useLayoutEffect,
    useRef,
    useState,
    type ReactNode,
} from 'react';
import { usePlayerStore } from '../../state';

export interface MenuItemEntry {
    type?: 'item';
    id: string;
    label: string;
    icon?: ReactNode;
    shortcut?: string;
    danger?: boolean;
    disabled?: boolean;
    role?: 'menuitem' | 'menuitemradio';
    checked?: boolean;
    onSelect: () => void;
}

export interface MenuDividerEntry {
    type: 'divider';
    id: string;
}

export interface MenuLabelEntry {
    type: 'label';
    id: string;
    label: string;
}

export type MenuEntry = MenuItemEntry | MenuDividerEntry | MenuLabelEntry;

export interface MenuProps {
    open?: boolean;
    onOpenChange?: (open: boolean) => void;
    trigger: (props: {
        onClick: () => void;
        'aria-expanded': boolean;
        'aria-haspopup': 'menu';
    }) => ReactNode;
    items: MenuEntry[];
    align?: 'left' | 'right';
    widthClassName?: string;
    ariaLabel?: string;
}

/**
 * Token-styled popover menu. Acquires `NativeHwnd` hide while open so Win32 child
 * video windows never occlude dropdowns.
 */
export function Menu({
    open: controlledOpen,
    onOpenChange,
    trigger,
    items,
    align = 'right',
    widthClassName = 'w-60',
    ariaLabel,
}: MenuProps) {
    const [internalOpen, setInternalOpen] = useState(false);
    const isOpen = controlledOpen ?? internalOpen;
    const setOpen = useCallback(
        (next: boolean) => {
            if (controlledOpen === undefined) {
                setInternalOpen(next);
            }
            onOpenChange?.(next);
        },
        [controlledOpen, onOpenChange]
    );

    const containerRef = useRef<HTMLDivElement>(null);
    const acquireNativeHwndHide = usePlayerStore((s) => s.acquireNativeHwndHide);
    const releaseNativeHwndHide = usePlayerStore((s) => s.releaseNativeHwndHide);

    useLayoutEffect(() => {
        if (!isOpen) {
            return;
        }
        void acquireNativeHwndHide();
        return () => {
            void releaseNativeHwndHide();
        };
    }, [isOpen, acquireNativeHwndHide, releaseNativeHwndHide]);

    useEffect(() => {
        if (!isOpen) {
            return;
        }
        const handlePointerDown = (ev: MouseEvent) => {
            if (
                containerRef.current &&
                !containerRef.current.contains(ev.target as Node)
            ) {
                setOpen(false);
            }
        };
        const handleKeyDown = (ev: KeyboardEvent) => {
            if (ev.key === 'Escape') {
                ev.stopPropagation();
                setOpen(false);
            }
        };
        window.addEventListener('mousedown', handlePointerDown);
        window.addEventListener('keydown', handleKeyDown);
        return () => {
            window.removeEventListener('mousedown', handlePointerDown);
            window.removeEventListener('keydown', handleKeyDown);
        };
    }, [isOpen, setOpen]);

    const hasRadio = items.some(
        (entry) => entry.type !== 'divider' && entry.type !== 'label' && entry.role === 'menuitemradio'
    );

    return (
        <div ref={containerRef} className="sv-no-drag relative inline-block">
            {trigger({
                onClick: () => setOpen(!isOpen),
                'aria-expanded': isOpen,
                'aria-haspopup': 'menu',
            })}
            {isOpen ? (
                <div
                    role="menu"
                    aria-label={ariaLabel}
                    className={[
                        'absolute mt-1.5 max-h-[480px] overflow-y-auto p-1.5 rounded-[var(--app-radius-lg)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)]',
                        align === 'right' ? 'right-0' : 'left-0',
                        widthClassName,
                    ].join(' ')}
                    style={{
                        zIndex: 'var(--app-z-popover)',
                        boxShadow: 'var(--app-popover-shadow)',
                    }}
                >
                    {items.map((entry) => {
                        if (entry.type === 'divider') {
                            return (
                                <div
                                    key={entry.id}
                                    role="separator"
                                    className="my-1 h-px bg-[var(--app-separator)]"
                                />
                            );
                        }
                        if (entry.type === 'label') {
                            return (
                                <div
                                    key={entry.id}
                                    className="px-2.5 py-1 text-[length:var(--app-text-2xs)] font-semibold uppercase tracking-wider text-[var(--app-eyebrow-color)]"
                                >
                                    {entry.label}
                                </div>
                            );
                        }
                        const isChecked = Boolean(entry.checked);
                        const itemRole = entry.role ?? 'menuitem';
                        return (
                            <button
                                key={entry.id}
                                type="button"
                                role={itemRole}
                                aria-checked={itemRole === 'menuitemradio' ? isChecked : undefined}
                                disabled={entry.disabled}
                                onClick={() => {
                                    if (!entry.disabled) {
                                        entry.onSelect();
                                        setOpen(false);
                                    }
                                }}
                                className={[
                                    'w-full h-9 px-2.5 rounded-[var(--app-radius-sm)] flex items-center gap-2.5 text-left text-[length:var(--app-text-sm)] font-medium transition-colors cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed',
                                    entry.danger
                                        ? 'text-[var(--app-danger-text)] hover:bg-[var(--app-danger-surface)]'
                                        : isChecked
                                          ? 'bg-[var(--app-list-selected-bg)] text-[var(--app-list-selected-fg)]'
                                          : 'text-[var(--app-heading-color)] hover:bg-[var(--app-card-hover-bg)]',
                                ].join(' ')}
                            >
                                {hasRadio ? (
                                    <span className="w-4 h-4 inline-flex items-center justify-center shrink-0">
                                        {isChecked ? <Check className="w-4 h-4" /> : null}
                                    </span>
                                ) : null}
                                {entry.icon ? (
                                    <span className="w-4 h-4 inline-flex items-center justify-center shrink-0">
                                        {entry.icon}
                                    </span>
                                ) : null}
                                <span className="flex-1 truncate">{entry.label}</span>
                                {entry.shortcut ? (
                                    <kbd className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                                        {entry.shortcut}
                                    </kbd>
                                ) : null}
                            </button>
                        );
                    })}
                </div>
            ) : null}
        </div>
    );
}
