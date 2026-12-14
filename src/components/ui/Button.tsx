import type { ButtonHTMLAttributes, ReactNode } from 'react';

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger' | 'cta';
export type ButtonSize = 'sm' | 'md' | 'icon';

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
    variant?: ButtonVariant;
    size?: ButtonSize;
    loading?: boolean;
    leftIcon?: ReactNode;
    rightIcon?: ReactNode;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
    primary:
        'bg-[var(--app-selection-color)] text-[var(--app-selection-on-color)] hover:brightness-110',
    secondary:
        'bg-[var(--app-hover-overlay)] text-[var(--app-heading-color)] border border-[var(--app-line-strong)] hover:bg-[var(--app-card-hover-bg)]',
    ghost:
        'bg-transparent text-[var(--app-body-color)] hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)]',
    danger:
        'bg-[var(--app-danger-surface)] text-[var(--app-danger-text)] border border-transparent hover:brightness-110',
    cta:
        'bg-[var(--app-cta-bg)] text-[var(--app-cta-fg)] hover:bg-[var(--app-cta-hover-bg)]',
};

const SIZE_CLASSES: Record<ButtonSize, string> = {
    sm: 'h-8 px-3 text-[length:var(--app-text-xs)] rounded-[var(--app-radius-md)]',
    md: 'h-10 px-4 text-[length:var(--app-text-md)] rounded-[var(--app-radius-lg)]',
    icon: 'h-8 w-8 p-0 rounded-[var(--app-radius-md)]',
};

export function Button({
    variant = 'secondary',
    size = 'md',
    loading = false,
    leftIcon,
    rightIcon,
    disabled,
    className = '',
    type = 'button',
    children,
    ...rest
}: ButtonProps) {
    const isDisabled = Boolean(disabled || loading);
    return (
        <button
            type={type}
            disabled={isDisabled}
            className={[
                'sv-no-drag inline-flex items-center justify-center gap-2 font-semibold transition-colors select-none cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed shrink-0',
                VARIANT_CLASSES[variant],
                SIZE_CLASSES[size],
                className,
            ].join(' ')}
            {...rest}
        >
            {leftIcon ? <span className="inline-flex shrink-0">{leftIcon}</span> : null}
            {children}
            {rightIcon ? <span className="inline-flex shrink-0">{rightIcon}</span> : null}
        </button>
    );
}
