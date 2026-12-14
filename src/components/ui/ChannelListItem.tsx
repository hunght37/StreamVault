import { Clock, Heart, Radio, Tv } from 'lucide-react';
import { useState, type MouseEvent, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

export interface ChannelListItemProps {
    name: string;
    logoUrl?: string;
    channelNumber?: number;
    isRadio?: boolean;
    compact?: boolean;
    active?: boolean;
    isFavorite?: boolean;
    catchupDays?: number;
    isRecording?: boolean;
    programTitle?: string;
    startTime?: string;
    endTime?: string;
    progressPercent?: number;
    trailingActions?: ReactNode;
    onSelect?: () => void;
    onDoubleClick?: () => void;
    onToggleFavorite?: () => void;
    onContextMenu?: (event: MouseEvent<HTMLDivElement>) => void;
    className?: string;
}

/**
 * Canonical channel row (`68px` regular / `52px` compact).
 * Enforces Quiet Projection Booth: zero left vertical accent strips; active rows
 * use `--app-selection-surface` + full border + glow.
 */
export function ChannelListItem({
    name,
    logoUrl,
    channelNumber,
    isRadio = false,
    compact = false,
    active = false,
    isFavorite = false,
    catchupDays = 0,
    isRecording = false,
    programTitle,
    startTime,
    endTime,
    progressPercent,
    trailingActions,
    onSelect,
    onDoubleClick,
    onToggleFavorite,
    onContextMenu,
    className = '',
}: ChannelListItemProps) {
    const { t } = useTranslation();
    const [logoFailed, setLogoFailed] = useState(false);
    const hasLogo = Boolean(logoUrl && logoUrl.trim() && !logoFailed);
    const clampedProgress =
        typeof progressPercent === 'number' && Number.isFinite(progressPercent)
            ? Math.max(0, Math.min(100, progressPercent))
            : null;

    return (
        <div
            data-compact={compact ? 'true' : 'false'}
            data-active={active ? 'true' : 'false'}
            onContextMenu={onContextMenu}
            className={[
                'group flex items-center gap-3 rounded-[var(--app-radius-xl)] transition-colors select-none',
                compact
                    ? 'h-[52px] min-h-[52px] px-2.5 py-1.5'
                    : 'h-[68px] min-h-[68px] py-2 pr-2.5 pl-3',
                active
                    ? 'sv-selected-surface'
                    : 'border border-transparent hover:bg-[var(--app-card-hover-bg)]',
                className,
            ].join(' ')}
        >
            <button
                type="button"
                aria-current={active ? 'true' : undefined}
                onClick={onSelect}
                onDoubleClick={onDoubleClick}
                className="sv-focus-ring-inset flex-1 min-w-0 h-full flex items-center gap-3 text-left bg-transparent border-0 p-0 cursor-pointer"
            >
                <div
                    className={[
                        'shrink-0 rounded-[var(--app-radius-md)] bg-[var(--app-widget-bg)] flex items-center justify-center overflow-hidden',
                        compact ? 'w-9 h-9' : 'w-11 h-11',
                    ].join(' ')}
                >
                    {hasLogo ? (
                        <img
                            src={logoUrl}
                            alt=""
                            loading="lazy"
                            onError={() => setLogoFailed(true)}
                            className="w-full h-full object-contain p-0.5"
                        />
                    ) : isRadio ? (
                        <Radio
                            aria-hidden="true"
                            className="w-4 h-4 text-[var(--app-muted-color)]"
                        />
                    ) : (
                        <Tv
                            aria-hidden="true"
                            className="w-4 h-4 text-[var(--app-muted-color)]"
                        />
                    )}
                </div>

                <div className="flex-1 min-w-0 flex flex-col justify-center">
                    <div className="flex items-center gap-1.5 min-w-0">
                        {typeof channelNumber === 'number' ? (
                            <span className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)] shrink-0">
                                {channelNumber}
                            </span>
                        ) : null}
                        <span
                            className={[
                                'text-[length:var(--app-text-md)] font-semibold truncate',
                                active
                                    ? 'text-[var(--app-selection-text-color)]'
                                    : 'text-[var(--app-heading-color)]',
                            ].join(' ')}
                        >
                            {name}
                        </span>
                    </div>

                    {!compact && programTitle ? (
                        <div className="mt-0.5 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] truncate">
                            {programTitle}
                        </div>
                    ) : null}

                    {!compact && clampedProgress !== null ? (
                        <div className="mt-1 flex items-center gap-2 text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                            {startTime ? (
                                <span className="sv-mono shrink-0">{startTime}</span>
                            ) : null}
                            <div className="flex-1 h-1 rounded-[var(--app-radius-full)] bg-[var(--app-hover-overlay)] overflow-hidden">
                                <div
                                    className="h-full rounded-[var(--app-radius-full)] bg-[var(--app-progress-color)]"
                                    style={{ width: `${clampedProgress}%` }}
                                />
                            </div>
                            {endTime ? (
                                <span className="sv-mono shrink-0">{endTime}</span>
                            ) : null}
                        </div>
                    ) : null}
                </div>
            </button>

            <div className="shrink-0 flex items-center gap-1.5">
                {isRecording ? (
                    <span
                        data-badge="dvr"
                        className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] font-semibold bg-[var(--app-danger-surface)] text-[var(--app-status-live)]"
                    >
                        REC
                    </span>
                ) : null}

                {catchupDays > 0 ? (
                    <span
                        data-badge="catchup"
                        title={t('CHANNELS.CATCHUP_AVAILABLE_DAYS', { days: catchupDays })}
                        className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] font-medium bg-[var(--app-neutral-tag-surface)] text-[var(--app-muted-color)]"
                    >
                        <Clock className="w-3 h-3" aria-hidden="true" />
                        <span>{catchupDays}d</span>
                    </span>
                ) : null}

                {onToggleFavorite ? (
                    <button
                        type="button"
                        data-badge="favorite"
                        aria-label={
                            isFavorite
                                ? t('CHANNELS.REMOVE_FAVORITE')
                                : t('CHANNELS.ADD_FAVORITE')
                        }
                        aria-pressed={isFavorite}
                        onClick={onToggleFavorite}
                        className="w-7 h-7 rounded-[var(--app-radius-md)] inline-flex items-center justify-center text-[var(--app-muted-color)] hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)] cursor-pointer"
                    >
                        <Heart
                            className={[
                                'w-3.5 h-3.5',
                                isFavorite
                                    ? 'fill-[var(--app-selection-color)] text-[var(--app-selection-color)]'
                                    : '',
                            ].join(' ')}
                        />
                    </button>
                ) : isFavorite ? (
                    <span
                        data-badge="favorite"
                        aria-label={t('CHANNELS.FAVORITE')}
                        className="inline-flex items-center justify-center text-[var(--app-selection-color)]"
                    >
                        <Heart className="w-3.5 h-3.5 fill-current" aria-hidden="true" />
                    </span>
                ) : null}

                {trailingActions}
            </div>
        </div>
    );
}
