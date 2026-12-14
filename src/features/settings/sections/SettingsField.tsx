import type { ReactNode } from 'react';

export interface SectionHeaderProps {
    title: string;
    subtitle?: string;
}

export function SectionHeader({ title, subtitle }: SectionHeaderProps) {
    return (
        <div className="pb-3 border-b border-[var(--app-separator)]">
            <h2 className="m-0 text-[length:var(--app-text-xl)] font-semibold text-[var(--app-heading-color)]">
                {title}
            </h2>
            {subtitle ? (
                <p className="mt-1 mb-0 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                    {subtitle}
                </p>
            ) : null}
        </div>
    );
}

export interface SettingsRowProps {
    label: string;
    description?: string;
    children: ReactNode;
}

export function SettingsRow({ label, description, children }: SettingsRowProps) {
    return (
        <div className="flex flex-wrap items-center justify-between gap-4 py-2.5">
            <div className="min-w-0 flex-1">
                <div className="text-[length:var(--app-text-md)] font-medium text-[var(--app-heading-color)]">
                    {label}
                </div>
                {description ? (
                    <div className="mt-0.5 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        {description}
                    </div>
                ) : null}
            </div>
            <div className="shrink-0">{children}</div>
        </div>
    );
}

export interface ToggleRowProps {
    label: string;
    description?: string;
    checked: boolean;
    onChange: (checked: boolean) => void;
    ariaLabel?: string;
}

export function ToggleRow({
    label,
    description,
    checked,
    onChange,
    ariaLabel,
}: ToggleRowProps) {
    return (
        <SettingsRow label={label} description={description}>
            <button
                type="button"
                role="switch"
                aria-checked={checked}
                aria-label={ariaLabel ?? label}
                onClick={() => onChange(!checked)}
                className={[
                    'w-11 h-6 rounded-[var(--app-radius-full)] p-0.5 transition-colors cursor-pointer flex items-center',
                    checked
                        ? 'bg-[var(--app-selection-color)] justify-end'
                        : 'bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] justify-start',
                ].join(' ')}
            >
                <span
                    className={[
                        'w-5 h-5 rounded-full transition-transform',
                        checked
                            ? 'bg-[var(--app-selection-on-color)]'
                            : 'bg-[var(--app-muted-color)]',
                    ].join(' ')}
                />
            </button>
        </SettingsRow>
    );
}
