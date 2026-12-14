import type { ReactNode } from 'react';

export interface SegmentedOption<T extends string> {
    value: T;
    label: string;
    icon?: ReactNode;
    disabled?: boolean;
}

export interface SegmentedControlProps<T extends string> {
    value: T;
    onChange: (value: T) => void;
    options: readonly SegmentedOption<T>[];
    ariaLabel: string;
    className?: string;
}

export function SegmentedControl<T extends string>({
    value,
    onChange,
    options,
    ariaLabel,
    className = '',
}: SegmentedControlProps<T>) {
    return (
        <div
            role="radiogroup"
            aria-label={ariaLabel}
            className={[
                'sv-no-drag inline-flex items-center gap-0.5 h-8 p-0.5 rounded-[var(--app-radius-lg)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)]',
                className,
            ].join(' ')}
        >
            {options.map((opt) => {
                const selected = opt.value === value;
                return (
                    <button
                        key={opt.value}
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        disabled={opt.disabled}
                        onClick={() => onChange(opt.value)}
                        className={[
                            'h-[26px] px-2.5 rounded-[var(--app-radius-md)] inline-flex items-center gap-1.5 text-[length:var(--app-text-xs)] font-medium transition-colors cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed',
                            selected
                                ? 'bg-[var(--app-widget-bg)] text-[var(--app-heading-color)] shadow-xs'
                                : 'text-[var(--app-body-color)] hover:text-[var(--app-heading-color)]',
                        ].join(' ')}
                    >
                        {opt.icon ? (
                            <span className="inline-flex shrink-0">{opt.icon}</span>
                        ) : null}
                        <span>{opt.label}</span>
                    </button>
                );
            })}
        </div>
    );
}
