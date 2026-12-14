import { CalendarClock, XCircle } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import { dvrCancelSchedule } from '../../ipc/tauriBridge';
import { useToastStore } from '../../state';
import type { RecordingItem } from '../../types';
import { ScheduleDvrForm } from './ScheduleDvrForm';

export interface ScheduledDvrListProps {
    scheduled: RecordingItem[];
    onRefresh: () => void;
    onScheduledCreated?: (item: RecordingItem) => void;
}

export function ScheduledDvrList({
    scheduled,
    onRefresh,
    onScheduledCreated,
}: ScheduledDvrListProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const handleCancel = async (id: number) => {
        try {
            await dvrCancelSchedule(id);
            onRefresh();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    return (
        <div className="flex flex-col gap-5">
            <ScheduleDvrForm
                onRefresh={onRefresh}
                onScheduledCreated={onScheduledCreated}
            />

            {scheduled.length === 0 ? (
                <StateView
                    kind="empty"
                    icon={<CalendarClock className="w-5 h-5" />}
                    title="No scheduled recordings"
                    description="Upcoming timed recordings appear here until broadcast begins."
                />
            ) : (
                <div className="flex flex-col gap-2.5">
                    {scheduled.map((item) => (
                        <div
                            key={item.id}
                            className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-4 flex flex-wrap items-center justify-between gap-3"
                        >
                            <div className="min-w-0">
                                <div className="flex items-center gap-2">
                                    <h3 className="m-0 text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)]">
                                        {item.channelName}
                                    </h3>
                                    <span className="px-2 py-0.5 rounded-[var(--app-radius-full)] text-[length:var(--app-text-2xs)] font-semibold bg-[var(--app-selection-surface)] text-[var(--app-selection-text-color)]">
                                        {t('RECORDINGS.STATUS.SCHEDULED')}
                                    </span>
                                </div>
                                {item.programTitle ? (
                                    <div className="mt-0.5 text-[length:var(--app-text-sm)] text-[var(--app-body-color)]">
                                        {item.programTitle}
                                    </div>
                                ) : null}
                                <div className="mt-1 sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                                    {item.scheduledStart ?? item.programStart} →{' '}
                                    {item.scheduledStop ?? item.programStop}
                                </div>
                            </div>

                            <Button
                                size="sm"
                                variant="secondary"
                                leftIcon={<XCircle className="w-3.5 h-3.5" />}
                                onClick={() => void handleCancel(item.id)}
                            >
                                {t('RECORDINGS.CANCEL_SCHEDULE')}
                            </Button>
                        </div>
                    ))}
                </div>
            )}
        </div>
    );
}
