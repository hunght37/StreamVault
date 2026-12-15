import { useVirtualizer } from '@tanstack/react-virtual';
import {
    useCallback,
    useEffect,
    useMemo,
    useRef,
    useState,
    type KeyboardEvent as ReactKeyboardEvent,
    type ReactNode,
} from 'react';
import { useTranslation } from 'react-i18next';
import { ChannelListItem, StateView } from '../../components/ui';
import type { EpgNowPlayingEntry } from '../../types';
import { applyChannelNameStrip } from '../../utils';
import { computeProgramProgress, formatEpgClock, resolveProgramRangeSecs } from '../epg/epgUtils';
import type { LiveChannelItem } from './types';

export interface VirtualizedChannelListProps {
    channels: LiveChannelItem[];
    activeChannelId?: string | null;
    compact?: boolean;
    stripCountryPrefix?: boolean;
    doubleClickToPlay?: boolean;
    epgOffsetMinutes?: number;
    favoriteIds?: ReadonlySet<string>;
    recordingChannelKeys?: ReadonlySet<string>;
    nowPlayingMap?: Record<string, EpgNowPlayingEntry>;
    numberCommitDelayMs?: number;
    onSelectChannel: (channel: LiveChannelItem) => void;
    onPlayChannel: (channel: LiveChannelItem) => void;
    onToggleFavorite?: (channel: LiveChannelItem) => void;
    renderTrailingActions?: (channel: LiveChannelItem) => ReactNode;
}

const NUMBER_ENTRY_DEFAULT_DELAY_MS = 850;

export function VirtualizedChannelList({
    channels,
    activeChannelId = null,
    compact = false,
    stripCountryPrefix = false,
    doubleClickToPlay = false,
    epgOffsetMinutes = 0,
    favoriteIds,
    recordingChannelKeys,
    nowPlayingMap,
    numberCommitDelayMs = NUMBER_ENTRY_DEFAULT_DELAY_MS,
    onSelectChannel,
    onPlayChannel,
    onToggleFavorite,
    renderTrailingActions,
}: VirtualizedChannelListProps) {
    const { t } = useTranslation();
    const scrollRef = useRef<HTMLDivElement>(null);
    const numberTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
    const handledEventsRef = useRef(new WeakSet<Event>());
    const [numberBuffer, setNumberBuffer] = useState('');

    const rowHeight = compact ? 52 : 68;
    const activeIndex = useMemo(
        () => channels.findIndex((c) => c.id === activeChannelId),
        [channels, activeChannelId]
    );

    const virtualizer = useVirtualizer({
        count: channels.length,
        getScrollElement: () => scrollRef.current,
        estimateSize: () => rowHeight,
        getItemKey: (index) => channels[index]?.id ?? index,
        overscan: 10,
        initialRect: { width: 400, height: 600 },
    });

    const clearNumberTimer = useCallback(() => {
        if (numberTimerRef.current !== null) {
            clearTimeout(numberTimerRef.current);
            numberTimerRef.current = null;
        }
    }, []);

    useEffect(() => clearNumberTimer, [clearNumberTimer]);

    const commitChannelNumber = useCallback(
        (rawDigits: string) => {
            clearNumberTimer();
            setNumberBuffer('');
            const targetNumber = Number.parseInt(rawDigits, 10);
            if (!Number.isFinite(targetNumber) || targetNumber <= 0) {
                return;
            }
            let idx = channels.findIndex((c) => c.channelNumber === targetNumber);
            if (idx < 0 && targetNumber <= channels.length) {
                idx = targetNumber - 1;
            }
            if (idx >= 0 && channels[idx]) {
                virtualizer.scrollToIndex(idx, { align: 'center' });
                onSelectChannel(channels[idx]);
                onPlayChannel(channels[idx]);
            }
        },
        [channels, clearNumberTimer, onPlayChannel, onSelectChannel, virtualizer]
    );

    const processKey = useCallback(
        (
            key: string,
            target: EventTarget | null,
            preventDefault: () => void
        ) => {
            const el = target as HTMLElement | null;
            const tag = el?.tagName?.toLowerCase();
            if (tag === 'input' || tag === 'textarea' || tag === 'select') {
                return;
            }
            if (channels.length === 0) {
                return;
            }

            if (/^[0-9]$/.test(key)) {
                preventDefault();
                setNumberBuffer((prev) => {
                    const next = prev.length >= 6 ? prev : `${prev}${key}`;
                    clearNumberTimer();
                    numberTimerRef.current = setTimeout(() => {
                        commitChannelNumber(next);
                    }, numberCommitDelayMs);
                    return next;
                });
                return;
            }

            if (key === 'Backspace' && numberBuffer.length > 0) {
                preventDefault();
                const trimmed = numberBuffer.slice(0, -1);
                setNumberBuffer(trimmed);
                clearNumberTimer();
                if (trimmed.length > 0) {
                    numberTimerRef.current = setTimeout(() => {
                        commitChannelNumber(trimmed);
                    }, numberCommitDelayMs);
                }
                return;
            }

            if (key === 'Escape' && numberBuffer.length > 0) {
                preventDefault();
                clearNumberTimer();
                setNumberBuffer('');
                return;
            }

            if (key === 'ArrowDown') {
                preventDefault();
                const nextIdx =
                    activeIndex < 0 ? 0 : Math.min(channels.length - 1, activeIndex + 1);
                virtualizer.scrollToIndex(nextIdx, { align: 'auto' });
                onSelectChannel(channels[nextIdx]);
                return;
            }

            if (key === 'ArrowUp') {
                preventDefault();
                const nextIdx =
                    activeIndex < 0 ? channels.length - 1 : Math.max(0, activeIndex - 1);
                virtualizer.scrollToIndex(nextIdx, { align: 'auto' });
                onSelectChannel(channels[nextIdx]);
                return;
            }

            if (key === 'Enter') {
                if (numberBuffer.length > 0) {
                    preventDefault();
                    commitChannelNumber(numberBuffer);
                    return;
                }
                if (activeIndex >= 0 && channels[activeIndex]) {
                    preventDefault();
                    onPlayChannel(channels[activeIndex]);
                }
            }
        },
        [
            activeIndex,
            channels,
            clearNumberTimer,
            commitChannelNumber,
            numberBuffer,
            numberCommitDelayMs,
            onPlayChannel,
            onSelectChannel,
            virtualizer,
        ]
    );

    const handleContainerKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
        handledEventsRef.current.add(event.nativeEvent);
        processKey(event.key, event.target, () => event.preventDefault());
    };

    useEffect(() => {
        const handleWindowKeyDown = (event: KeyboardEvent) => {
            if (handledEventsRef.current.has(event)) {
                return;
            }
            if (event.ctrlKey || event.metaKey || event.altKey) {
                return;
            }
            processKey(event.key, event.target, () => event.preventDefault());
        };
        window.addEventListener('keydown', handleWindowKeyDown);
        return () => window.removeEventListener('keydown', handleWindowKeyDown);
    }, [processKey]);

    if (channels.length === 0) {
        return (
            <StateView
                kind="empty"
                title={t('CHANNELS.NO_CHANNELS_FOUND')}
                description={t('CHANNELS.TRY_DIFFERENT_SEARCH')}
            />
        );
    }

    const nowSecs = Math.floor(Date.now() / 1000);

    return (
        <div
            ref={scrollRef}
            tabIndex={0}
            role="listbox"
            aria-label={t('PORTALS.LIVE_TV')}
            data-testid="virtualized-channel-list"
            onKeyDown={handleContainerKeyDown}
            className="sv-focus-ring-inset relative flex-1 h-full overflow-y-auto px-2 py-2 outline-none"
        >
            {numberBuffer ? (
                <div
                    role="status"
                    data-testid="channel-number-buffer"
                    className="sticky top-2 z-30 ml-auto w-fit px-3 py-1 rounded-[var(--app-radius-lg)] bg-[var(--app-selection-color)] text-[var(--app-selection-on-color)] sv-mono text-[length:var(--app-text-md)] font-bold shadow-md"
                >
                    #{numberBuffer}
                </div>
            ) : null}

            <div
                className="relative w-full"
                style={{ height: virtualizer.getTotalSize() }}
            >
                {virtualizer.getVirtualItems().map((vRow) => {
                    const ch = channels[vRow.index];
                    const epgKey = ch.epgChannelId || ch.name;
                    const nowEntry = nowPlayingMap?.[epgKey];
                    const currentProg = nowEntry?.current;
                    const range = currentProg
                        ? resolveProgramRangeSecs(currentProg, epgOffsetMinutes)
                        : null;
                    const progressPercent = range
                        ? computeProgramProgress(range.startSecs, range.stopSecs, nowSecs) ??
                          undefined
                        : undefined;

                    const displayName = applyChannelNameStrip(
                        ch.name,
                        stripCountryPrefix
                    );
                    const isFavorite = favoriteIds?.has(ch.id) ?? false;
                    const isRecording =
                        recordingChannelKeys?.has(ch.id) ||
                        recordingChannelKeys?.has(ch.streamUrl) ||
                        recordingChannelKeys?.has(ch.name) ||
                        false;

                    return (
                        <div
                            key={ch.id}
                            data-index={vRow.index}
                            style={{
                                position: 'absolute',
                                top: 0,
                                left: 0,
                                width: '100%',
                                height: rowHeight,
                                transform: `translateY(${vRow.start}px)`,
                            }}
                        >
                            <ChannelListItem
                                name={displayName}
                                logoUrl={ch.logoUrl}
                                channelNumber={ch.channelNumber}
                                isRadio={ch.isRadio}
                                compact={compact}
                                active={ch.id === activeChannelId}
                                isFavorite={isFavorite}
                                catchupDays={ch.catchupDays}
                                isRecording={isRecording}
                                programTitle={currentProg?.title}
                                startTime={
                                    range ? formatEpgClock(range.startSecs) : undefined
                                }
                                endTime={
                                    range ? formatEpgClock(range.stopSecs) : undefined
                                }
                                progressPercent={progressPercent}
                                onSelect={() => {
                                    onSelectChannel(ch);
                                    if (!doubleClickToPlay) {
                                        onPlayChannel(ch);
                                    }
                                }}
                                onDoubleClick={() => {
                                    if (doubleClickToPlay) {
                                        onPlayChannel(ch);
                                    }
                                }}
                                onToggleFavorite={
                                    onToggleFavorite ? () => onToggleFavorite(ch) : undefined
                                }
                                trailingActions={renderTrailingActions?.(ch)}
                            />
                        </div>
                    );
                })}
            </div>
        </div>
    );
}
