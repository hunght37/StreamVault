import { useVirtualizer } from '@tanstack/react-virtual';
import { Clock } from 'lucide-react';
import { useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import type { EpgProgram } from '../../types';
import type { LiveChannelItem } from '../live/types';
import {
    formatEpgClock,
    resolveProgramRangeSecs,
} from './epgUtils';

export interface EpgTimelineProps {
    channels: LiveChannelItem[];
    programsByChannel: Record<string, EpgProgram[]>;
    offsetMinutes: number;
    anchorEpochSecs?: number;
    selectedChannelId?: string;
    onSelectChannel?: (channel: LiveChannelItem) => void;
    onSelectProgram: (channel: LiveChannelItem, program: EpgProgram) => void;
    onJumpNow?: () => void;
}

const ROW_HEIGHT = 64;
const PX_PER_MINUTE = 3;
const WINDOW_HOURS = 6;
const CHANNEL_COL_WIDTH = 200;

export function EpgTimeline({
    channels,
    programsByChannel,
    offsetMinutes,
    anchorEpochSecs,
    selectedChannelId,
    onSelectChannel,
    onSelectProgram,
    onJumpNow,
}: EpgTimelineProps) {
    const { t } = useTranslation();
    const scrollRef = useRef<HTMLDivElement>(null);

    const nowSecs = Math.floor(Date.now() / 1000);
    const windowStartSecs = useMemo(() => {
        const base = anchorEpochSecs ?? nowSecs - 3600;
        return Math.floor(base / 1800) * 1800;
    }, [anchorEpochSecs, nowSecs]);
    const windowEndSecs = windowStartSecs + WINDOW_HOURS * 3600;
    const timelineWidth = WINDOW_HOURS * 60 * PX_PER_MINUTE;

    const slots = useMemo(() => {
        const out: number[] = [];
        for (let ts = windowStartSecs; ts < windowEndSecs; ts += 1800) {
            out.push(ts);
        }
        return out;
    }, [windowStartSecs, windowEndSecs]);

    const rowVirtualizer = useVirtualizer({
        count: channels.length,
        getScrollElement: () => scrollRef.current,
        estimateSize: () => ROW_HEIGHT,
        overscan: 8,
        initialRect: { width: 960, height: 480 },
    });

    const nowOffsetPx = ((nowSecs - windowStartSecs) / 60) * PX_PER_MINUTE;
    const showNowLine = nowSecs >= windowStartSecs && nowSecs <= windowEndSecs;

    if (channels.length === 0) {
        return <StateView kind="empty" title={t('CHANNELS.NO_CHANNELS_FOUND')} />;
    }

    return (
        <div className="flex flex-col h-full min-h-0 rounded-[var(--app-radius-2xl)] border border-[var(--app-line-subtle)] bg-[var(--app-widget-bg)] overflow-hidden">
            <div className="flex items-center justify-between gap-2 px-4 py-2 border-b border-[var(--app-line-subtle)] bg-[var(--app-widget-header-bg)]">
                <span className="text-[length:var(--app-text-xs)] font-semibold text-[var(--app-heading-color)]">
                    {t('EPG.GUIDE.TITLE')}
                </span>
                {onJumpNow ? (
                    <Button
                        variant="secondary"
                        size="sm"
                        leftIcon={<Clock className="w-3.5 h-3.5" />}
                        onClick={onJumpNow}
                    >
                        {t('EPG.GUIDE.JUMP_NOW')}
                    </Button>
                ) : null}
            </div>

            <div
                ref={scrollRef}
                data-testid="epg-timeline-scroll"
                className="flex-1 overflow-auto relative"
            >
                <div style={{ minWidth: CHANNEL_COL_WIDTH + timelineWidth }}>
                    <div className="sticky top-0 z-20 flex bg-[var(--app-widget-header-bg)] border-b border-[var(--app-line-subtle)]">
                        <div
                            style={{ width: CHANNEL_COL_WIDTH }}
                            className="shrink-0 px-3 py-2 text-[length:var(--app-text-2xs)] font-semibold uppercase tracking-wider text-[var(--app-eyebrow-color)] border-r border-[var(--app-line-subtle)]"
                        >
                            {t('HOME.PLAYLISTS.CHANNELS')}
                        </div>
                        <div
                            className="relative h-8"
                            style={{ width: timelineWidth }}
                        >
                            {slots.map((slotTs) => {
                                const leftPx =
                                    ((slotTs - windowStartSecs) / 60) * PX_PER_MINUTE;
                                return (
                                    <div
                                        key={slotTs}
                                        style={{
                                            left: leftPx,
                                            width: 30 * PX_PER_MINUTE,
                                        }}
                                        className="absolute top-0 bottom-0 px-2 flex items-center border-l border-[var(--app-line-subtle)] sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]"
                                    >
                                        {formatEpgClock(slotTs)}
                                    </div>
                                );
                            })}
                        </div>
                    </div>

                    <div
                        className="relative"
                        style={{ height: rowVirtualizer.getTotalSize() }}
                    >
                        {showNowLine ? (
                            <div
                                aria-hidden="true"
                                style={{
                                    left: CHANNEL_COL_WIDTH + nowOffsetPx,
                                }}
                                className="absolute top-0 bottom-0 w-0.5 bg-[var(--app-status-live)] z-10 pointer-events-none"
                            />
                        ) : null}

                        {rowVirtualizer.getVirtualItems().map((vRow) => {
                            const ch = channels[vRow.index];
                            const key = ch.epgChannelId || ch.name;
                            const programs = programsByChannel[key] ?? [];
                            const isSelected = ch.id === selectedChannelId;

                            return (
                                <div
                                    key={ch.id}
                                    data-index={vRow.index}
                                    style={{
                                        position: 'absolute',
                                        top: 0,
                                        left: 0,
                                        width: '100%',
                                        height: ROW_HEIGHT,
                                        transform: `translateY(${vRow.start}px)`,
                                    }}
                                    className="flex border-b border-[var(--app-line-subtle)]"
                                >
                                    <button
                                        type="button"
                                        onClick={() => onSelectChannel?.(ch)}
                                        style={{ width: CHANNEL_COL_WIDTH }}
                                        className={[
                                            'shrink-0 px-3 flex items-center gap-2 text-left border-r border-[var(--app-line-subtle)] cursor-pointer',
                                            isSelected
                                                ? 'sv-selected-surface'
                                                : 'bg-[var(--app-widget-bg)] hover:bg-[var(--app-card-hover-bg)]',
                                        ].join(' ')}
                                    >
                                        <span className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                                            {ch.channelNumber}
                                        </span>
                                        <span className="text-[length:var(--app-text-xs)] font-semibold text-[var(--app-heading-color)] truncate">
                                            {ch.name}
                                        </span>
                                    </button>

                                    <div
                                        className="relative flex-1 bg-[var(--app-content-bg)]"
                                        style={{ width: timelineWidth }}
                                    >
                                        {programs.map((prog, idx) => {
                                            const range = resolveProgramRangeSecs(
                                                prog,
                                                offsetMinutes
                                            );
                                            if (!range) {
                                                return null;
                                            }
                                            const clampedStart = Math.max(
                                                windowStartSecs,
                                                range.startSecs
                                            );
                                            const clampedStop = Math.min(
                                                windowEndSecs,
                                                range.stopSecs
                                            );
                                            if (clampedStop <= clampedStart) {
                                                return null;
                                            }
                                            const left =
                                                ((clampedStart - windowStartSecs) / 60) *
                                                PX_PER_MINUTE;
                                            const width = Math.max(
                                                28,
                                                ((clampedStop - clampedStart) / 60) *
                                                    PX_PER_MINUTE
                                            );
                                            const airing =
                                                nowSecs >= range.startSecs &&
                                                nowSecs < range.stopSecs;

                                            return (
                                                <button
                                                    key={`${prog.channel}:${prog.start}:${idx}`}
                                                    type="button"
                                                    onClick={() =>
                                                        onSelectProgram(ch, prog)
                                                    }
                                                    style={{
                                                        left,
                                                        width: width - 2,
                                                    }}
                                                    className={[
                                                        'absolute top-1.5 bottom-1.5 px-2 rounded-[var(--app-radius-md)] text-left overflow-hidden cursor-pointer border transition-colors',
                                                        airing
                                                            ? 'sv-selected-surface'
                                                            : 'border-[var(--app-line-subtle)] bg-[var(--app-widget-bg)] hover:bg-[var(--app-card-hover-bg)]',
                                                    ].join(' ')}
                                                >
                                                    <div className="text-[length:var(--app-text-xs)] font-semibold text-[var(--app-heading-color)] truncate">
                                                        {prog.title}
                                                    </div>
                                                    <div className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)] truncate">
                                                        {formatEpgClock(range.startSecs)} -{' '}
                                                        {formatEpgClock(range.stopSecs)}
                                                    </div>
                                                </button>
                                            );
                                        })}
                                    </div>
                                </div>
                            );
                        })}
                    </div>
                </div>
            </div>
        </div>
    );
}
