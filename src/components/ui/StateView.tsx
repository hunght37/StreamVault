import { Loader2 } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button, type ButtonVariant } from './Button';

export type StateViewKind = 'loading' | 'empty' | 'error' | 'offline';

export interface StateViewAction {
    label: string;
    onClick: () => void;
    variant?: ButtonVariant;
}

export interface StateViewProps {
    kind?: StateViewKind;
    title: string;
    description?: string;
    icon?: ReactNode;
    primaryAction?: StateViewAction;
    secondaryAction?: StateViewAction;
    className?: string;
}

export function StateView({
    kind = 'empty',
    title,
    description,
    icon,
    primaryAction,
    secondaryAction,
    className = '',
}: StateViewProps) {
    const isError = kind === 'error' || kind === 'offline';
    const isLoading = kind === 'loading';

    return (
        <div
            role={isError ? 'alert' : 'status'}
            className={[
                'flex flex-col items-center justify-center text-center px-6 py-10 max-w-md mx-auto select-none',
                className,
            ].join(' ')}
        >
            {isLoading ? (
                <Loader2
                    aria-hidden="true"
                    className="w-7 h-7 mb-3 animate-spin text-[var(--app-selection-color)]"
                />
            ) : icon ? (
                <div
                    aria-hidden="true"
                    className={[
                        'mb-3 inline-flex items-center justify-center w-11 h-11 rounded-[var(--app-radius-xl)]',
                        isError
                            ? 'bg-[var(--app-danger-surface)] text-[var(--app-danger-text)]'
                            : 'bg-[var(--app-neutral-tag-surface)] text-[var(--app-muted-color)]',
                    ].join(' ')}
                >
                    {icon}
                </div>
            ) : null}

            <h3 className="m-0 text-[length:var(--app-text-lg)] font-semibold text-[var(--app-heading-color)]">
                {title}
            </h3>

            {description ? (
                <p className="mt-1.5 mb-0 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)] leading-relaxed">
                    {description}
                </p>
            ) : null}

            {primaryAction || secondaryAction ? (
                <div className="mt-4 flex flex-wrap items-center justify-center gap-2">
                    {primaryAction ? (
                        <Button
                            variant={primaryAction.variant ?? 'primary'}
                            size="sm"
                            onClick={primaryAction.onClick}
                        >
                            {primaryAction.label}
                        </Button>
                    ) : null}
                    {secondaryAction ? (
                        <Button
                            variant={secondaryAction.variant ?? 'secondary'}
                            size="sm"
                            onClick={secondaryAction.onClick}
                        >
                            {secondaryAction.label}
                        </Button>
                    ) : null}
                </div>
            ) : null}
        </div>
    );
}
