import { useVirtualizer } from '@tanstack/react-virtual';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import type { EpgProgram } from '../../types';
import type { LiveChannelItem } from '../live/types';
import {
    computeProgramProgress,
    formatEpgClock,
    resolveProgramRangeSecs,
} from './epgUtils';

export interface EpgListViewProps {
    channel: LiveChannelItem | null;
    programs: EpgProgram[];
    offsetMinutes: number;
    dayOffset: number;
    onChangeDayOffset: (nextDayOffset: number) => void;
    onSelectProgram: (channel: LiveChannelItem, program: EpgProgram) => void;
}

export function EpgListView({
    channel,
    programs,
    offsetMinutes,
    dayOffset,
    onChangeDayOffset,
    onSelectProgram,
}: EpgListViewProps) {
    const { t } = useTranslation();
    const scrollRef = useRef<HTMLDivElement>(null);

    const nowSecs = Math.floor(Date.now() / 1000);

    const dayWindow = useMemo(() => {
        const d = new Date();
        d.setHours(0, 0, 0, 0);
        d.setDate(d.getDate() + dayOffset);
        const start = Math.floor(d.getTime() / 1000);
        return { start, end: start + 86400, label: d.toLocaleDateString() };
    }, [dayOffset]);

    const visiblePrograms = useMemo(() => {
        return programs
            .map((program) => ({
                program,
                range: resolveProgramRangeSecs(program, offsetMinutes),
            }))
            .filter(
                (
                    entry
                ): entry is {
                    program: EpgProgram;
                    range: { startSecs: number; stopSecs: number };
                } =>
                    entry.range !== null &&
                    entry.range.stopSecs > dayWindow.start &&
                    entry.range.startSecs < dayWindow.end
            );
    }, [programs, offsetMinutes, dayWindow.start, dayWindow.end]);

    const virtualizer = useVirtualizer({
        count: visiblePrograms.length,
        getScrollElement: () => scrollRef.current,
        estimateSize: () => 68,
        overscan: 8,
        initialRect: { width: 640, height: 480 },
    });

    if (!channel) {
        return <StateView kind="empty" title={t('CHANNELS.NO_CHANNELS_FOUND')} />;
    }

    return (
        <div className="flex flex-col h-full min-h-0 rounded-[var(--app-radius-2xl)] border border-[var(--app-line-subtle)] bg-[var(--app-widget-bg)] overflow-hidden">
            <header className="flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 border-b border-[var(--app-line-subtle)] bg-[var(--app-widget-header-bg)]">
                <div className="min-w-0">
                    <div className="text-[length:var(--app-text-sm)] font-semibold text-[var(--app-heading-color)] truncate">
                        {channel.name}
                    </div>
                    <div className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                        {dayWindow.label}
                    </div>
                </div>
                <div className="flex items-center gap-1.5">
                    <Button
                        variant="ghost"
                        size="sm"
                        leftIcon={<ChevronLeft className="w-3.5 h-3.5" />}
                        onClick={() => onChangeDayOffset(dayOffset - 1)}
                    >
                        {t('EPG.PREVIOUS_DAY')}
                    </Button>
                    <Button
                        variant={dayOffset === 0 ? 'primary' : 'secondary'}
                        size="sm"
                        onClick={() => onChangeDayOffset(0)}
                    >
                        {t('EPG.GUIDE.TODAY')}
                    </Button>
                    <Button
                        variant="ghost"
                        size="sm"
                        rightIcon={<ChevronRight className="w-3.5 h-3.5" />}
                        onClick={() => onChangeDayOffset(dayOffset + 1)}
                    >
                        {t('EPG.NEXT_DAY')}
                    </Button>
                </div>
            </header>

            {visiblePrograms.length === 0 ? (
                <StateView kind="empty" title={t('EPG.NO_PROGRAM_INFO')} />
            ) : (
                <div
                    ref={scrollRef}
                    data-testid="epg-list-scroll"
                    className="flex-1 overflow-y-auto p-2"
                >
                    <div
                        className="relative"
                        style={{ height: virtualizer.getTotalSize() }}
                    >
                        {virtualizer.getVirtualItems().map((vRow) => {
                            const { program, range } = visiblePrograms[vRow.index];
                            const progress = computeProgramProgress(
                                range.startSecs,
                                range.stopSecs,
                                nowSecs
                            );
                            const airing = progress !== null;

                            return (
                                <button
                                    key={`${program.channel}:${program.start}:${vRow.index}`}
                                    type="button"
                                    onClick={() => onSelectProgram(channel, program)}
                                    style={{
                                        position: 'absolute',
                                        top: 0,
                                        left: 0,
                                        width: '100%',
                                        height: 64,
                                        transform: `translateY(${vRow.start}px)`,
                                    }}
                                    className={[
                                        'px-3 py-2 rounded-[var(--app-radius-xl)] text-left flex items-center gap-3 cursor-pointer transition-colors',
                                        airing
                                            ? 'sv-selected-surface'
                                            : 'border border-transparent hover:bg-[var(--app-card-hover-bg)]',
                                    ].join(' ')}
                                >
                                    <div className="sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] shrink-0 w-28">
                                        {formatEpgClock(range.startSecs)} –{' '}
                                        {formatEpgClock(range.stopSecs)}
                                    </div>
                                    <div className="min-w-0 flex-1">
                                        <div className="flex items-center gap-2">
                                            <span className="text-[length:var(--app-text-sm)] font-semibold text-[var(--app-heading-color)] truncate">
                                                {program.title}
                                            </span>
                                            {airing ? (
                                                <span className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] font-semibold bg-[var(--app-danger-surface)] text-[var(--app-status-live)] shrink-0">
                                                    {t('EPG.LIVE_STREAM')}
                                                </span>
                                            ) : null}
                                        </div>
                                        {program.desc ? (
                                            <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] truncate">
                                                {program.desc}
                                            </div>
                                        ) : null}
                                    </div>
                                </button>
                            );
                        })}
                    </div>
                </div>
            )}
        </div>
    );
}
