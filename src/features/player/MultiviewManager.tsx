import { Grid2X2, Plus, Volume2, VolumeX, X } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, SegmentedControl } from '../../components/ui';
import { mpvMultiviewSetAudioSlot } from '../../ipc/tauriBridge';
import { usePlayerStore } from '../../state';
import type { PlaybackTarget } from '../../types';
import { MultiviewPickerDialog } from './MultiviewPickerDialog';
import { WglCanvasStage } from './WglCanvasStage';

export type MultiviewLayout = 'pip' | 'side-by-side' | 'grid-2x2' | 'focus-3-1';

export interface MultiviewSlotItem {
    slot: number;
    target: PlaybackTarget | null;
    sessionId: string | null;
}

export interface MultiviewManagerProps {
    initialSlots?: Array<{ slot: number; target: PlaybackTarget }>;
    initialLayout?: MultiviewLayout;
    onExit?: () => void;
}

const MAX_SLOTS = 4;

function buildInitialSlots(
    initial?: Array<{ slot: number; target: PlaybackTarget }>
): MultiviewSlotItem[] {
    const map = new Map<number, PlaybackTarget>();
    for (const item of initial ?? []) {
        if (item.slot >= 1 && item.slot <= MAX_SLOTS) {
            map.set(item.slot, item.target);
        }
    }
    return [1, 2, 3, 4].map((slot) => ({
        slot,
        target: map.get(slot) ?? null,
        sessionId: null,
    }));
}

export function MultiviewManager({
    initialSlots,
    initialLayout = 'grid-2x2',
    onExit,
}: MultiviewManagerProps) {
    const { t } = useTranslation();
    const setMultiviewSlots = usePlayerStore((s) => s.setMultiviewSlots);

    const [layout, setLayout] = useState<MultiviewLayout>(initialLayout);
    const [slots, setSlots] = useState<MultiviewSlotItem[]>(() =>
        buildInitialSlots(initialSlots)
    );
    const [activeAudioSlot, setActiveAudioSlot] = useState<number | null>(() => {
        const first = initialSlots?.find((s) => s.slot >= 1 && s.slot <= MAX_SLOTS);
        return first ? first.slot : null;
    });
    const [pickerSlot, setPickerSlot] = useState<number | null>(null);

    const selectAudioSlot = useCallback((slotNum: number | null) => {
        setActiveAudioSlot(slotNum);
        void mpvMultiviewSetAudioSlot(slotNum ?? undefined).catch(() => {});
    }, []);

    useEffect(() => {
        setMultiviewSlots(
            slots.map((s) => ({
                slot: s.slot,
                sessionId: s.sessionId,
                title: s.target?.title ?? '',
                muted: s.slot !== activeAudioSlot,
            })),
            activeAudioSlot
        );
    }, [slots, activeAudioSlot, setMultiviewSlots]);

    useEffect(() => {
        if (activeAudioSlot !== null) {
            void mpvMultiviewSetAudioSlot(activeAudioSlot).catch(() => {});
        }
        return () => {
            setMultiviewSlots([], null);
        };
    }, []);

    const assignSlotTarget = (slotNum: number, target: PlaybackTarget) => {
        setSlots((prev) =>
            prev.map((s) => (s.slot === slotNum ? { ...s, target } : s))
        );
        if (activeAudioSlot === null) {
            selectAudioSlot(slotNum);
        }
    };

    const clearSlot = (slotNum: number) => {
        setSlots((prev) => {
            const next = prev.map((s) =>
                s.slot === slotNum ? { ...s, target: null, sessionId: null } : s
            );
            if (activeAudioSlot === slotNum) {
                const fallback = next.find((s) => s.target !== null);
                selectAudioSlot(fallback ? fallback.slot : null);
            }
            return next;
        });
    };

    const visibleSlotCount =
        layout === 'side-by-side' ? 2 : MAX_SLOTS;
    const visibleSlots = slots.slice(0, visibleSlotCount);

    const gridClassName =
        layout === 'side-by-side'
            ? 'grid-cols-2 grid-rows-1'
            : layout === 'focus-3-1'
              ? 'grid-cols-4 grid-rows-3'
              : layout === 'pip'
                ? 'relative'
                : 'grid-cols-2 grid-rows-2';

    return (
        <div
            data-testid="multiview-manager"
            className="sv-video-stage flex flex-col w-full h-full min-h-0 bg-black select-none"
        >
            <header
                className="sv-no-drag shrink-0 flex flex-wrap items-center justify-between gap-3 px-4 py-2 border-b border-white/10"
                style={{
                    backgroundColor: 'var(--pc-surface)',
                    color: 'var(--pc-text)',
                }}
            >
                <div className="flex items-center gap-2">
                    <Grid2X2 className="w-4 h-4" />
                    <span className="text-[length:var(--app-text-sm)] font-semibold">
                        {t('TWO_STREAMS.MULTIVIEW')}
                    </span>
                </div>

                <SegmentedControl<MultiviewLayout>
                    ariaLabel={t('TWO_STREAMS.MULTIVIEW')}
                    value={layout}
                    onChange={setLayout}
                    options={[
                        { value: 'grid-2x2', label: t('TWO_STREAMS.OPEN_GRID') },
                        { value: 'side-by-side', label: '1×2' },
                        { value: 'focus-3-1', label: '1+3' },
                        { value: 'pip', label: 'PiP' },
                    ]}
                />

                {onExit ? (
                    <Button variant="secondary" size="sm" onClick={onExit}>
                        {t('TWO_STREAMS.EXIT_MULTIVIEW')}
                    </Button>
                ) : null}
            </header>

            <div className={`flex-1 min-h-0 p-2 gap-2 grid ${gridClassName}`}>
                {visibleSlots.map((slotItem, idx) => {
                    const isAudioOwner =
                        slotItem.target !== null &&
                        activeAudioSlot === slotItem.slot;
                    const focusSpan =
                        layout === 'focus-3-1' && idx === 0
                            ? 'col-span-3 row-span-3'
                            : '';
                    const pipPos =
                        layout === 'pip' && idx > 0
                            ? `absolute right-4 w-64 aspect-video z-10 shadow-2xl`
                            : layout === 'pip' && idx === 0
                              ? 'w-full h-full'
                              : '';
                    const pipBottomStyle =
                        layout === 'pip' && idx > 0
                            ? { bottom: `${16 + (idx - 1) * 156}px` }
                            : undefined;

                    return (
                        <div
                            key={slotItem.slot}
                            data-testid={`multiview-slot-${slotItem.slot}`}
                            data-audio-active={isAudioOwner ? 'true' : 'false'}
                            style={pipBottomStyle}
                            className={[
                                'relative rounded-[var(--app-radius-lg)] overflow-hidden border bg-black min-h-0',
                                isAudioOwner
                                    ? 'border-[var(--pc-accent)]'
                                    : 'border-white/15',
                                focusSpan,
                                pipPos,
                            ].join(' ')}
                        >
                            {slotItem.target ? (
                                <>
                                    <WglCanvasStage
                                        target={slotItem.target}
                                        multiviewSlot={slotItem.slot}
                                        muted={!isAudioOwner}
                                        compact
                                        onSessionReady={(sid) => {
                                            setSlots((prev) =>
                                                prev.map((s) =>
                                                    s.slot === slotItem.slot
                                                        ? { ...s, sessionId: sid }
                                                        : s
                                                )
                                            );
                                        }}
                                        onSessionDispose={() => {
                                            setSlots((prev) =>
                                                prev.map((s) =>
                                                    s.slot === slotItem.slot
                                                        ? { ...s, sessionId: null }
                                                        : s
                                                )
                                            );
                                        }}
                                    />
                                    <div className="sv-no-drag absolute top-2 inset-x-2 flex items-center justify-between gap-2 pointer-events-none">
                                        <span className="px-2 py-0.5 rounded bg-black/75 text-white text-[length:var(--app-text-2xs)] font-semibold truncate">
                                            {slotItem.target.title}
                                        </span>
                                        <div className="flex items-center gap-1 pointer-events-auto">
                                            <Button
                                                variant={
                                                    isAudioOwner
                                                        ? 'primary'
                                                        : 'secondary'
                                                }
                                                size="icon"
                                                aria-label={
                                                    isAudioOwner
                                                        ? t('TWO_STREAMS.SOUND_FROM', {
                                                              title: slotItem.target.title,
                                                          })
                                                        : t('EMBEDDED_MPV.PLAYER.UNMUTE')
                                                }
                                                onClick={() =>
                                                    selectAudioSlot(slotItem.slot)
                                                }
                                            >
                                                {isAudioOwner ? (
                                                    <Volume2 className="w-3.5 h-3.5" />
                                                ) : (
                                                    <VolumeX className="w-3.5 h-3.5" />
                                                )}
                                            </Button>
                                            <Button
                                                variant="secondary"
                                                size="icon"
                                                aria-label={t(
                                                    'TWO_STREAMS.CLOSE_WINDOW',
                                                    { slot: slotItem.slot }
                                                )}
                                                onClick={() =>
                                                    clearSlot(slotItem.slot)
                                                }
                                            >
                                                <X className="w-3.5 h-3.5" />
                                            </Button>
                                        </div>
                                    </div>
                                </>
                            ) : (
                                <div className="w-full h-full flex flex-col items-center justify-center gap-2 text-white/70">
                                    <span className="text-[length:var(--app-text-xs)]">
                                        {t('TWO_STREAMS.WINDOW', {
                                            slot: slotItem.slot,
                                        })}
                                    </span>
                                    <Button
                                        variant="secondary"
                                        size="sm"
                                        leftIcon={<Plus className="w-3.5 h-3.5" />}
                                        onClick={() =>
                                            setPickerSlot(slotItem.slot)
                                        }
                                    >
                                        {t('TWO_STREAMS.ADD_STREAM')}
                                    </Button>
                                </div>
                            )}
                        </div>
                    );
                })}
            </div>

            {pickerSlot !== null ? (
                <MultiviewPickerDialog
                    open
                    slotNumber={pickerSlot}
                    onClose={() => setPickerSlot(null)}
                    onSelect={(target) => assignSlotTarget(pickerSlot, target)}
                />
            ) : null}
        </div>
    );
}
