import { AlertTriangle, Plus, Settings } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
    Button,
    DialogShell,
    SegmentedControl,
    StateView,
} from '../../components/ui';
import { dvrStartManual, onDvrStatus } from '../../ipc/tauriBridge';
import {
    useDownloadsStore,
    useDvrStore,
    useNavigationStore,
    useToastStore,
} from '../../state';
import { RecordingsList } from './RecordingsList';
import { ScheduledDvrList } from './ScheduledDvrList';

type DvrTab = 'recordings' | 'scheduled';

export function DvrPage() {
    const { t } = useTranslation();
    const navigate = useNavigationStore((s) => s.navigate);
    const pushToast = useToastStore((s) => s.pushToast);

    const recordings = useDvrStore((s) => s.recordings);
    const loading = useDvrStore((s) => s.loading);
    const loadRecordings = useDvrStore((s) => s.loadRecordings);
    const applyStatusEvent = useDvrStore((s) => s.applyStatusEvent);
    const upsertRecordingLocal = useDvrStore((s) => s.upsertRecordingLocal);

    const toolsStatus = useDownloadsStore((s) => s.toolsStatus);
    const refreshToolsStatus = useDownloadsStore((s) => s.refreshToolsStatus);

    const [tab, setTab] = useState<DvrTab>('recordings');
    const [manualOpen, setManualOpen] = useState(false);
    const [manualChannel, setManualChannel] = useState('');
    const [manualUrl, setManualUrl] = useState('');
    const [manualProgram, setManualProgram] = useState('');
    const [manualSubmitting, setManualSubmitting] = useState(false);

    useEffect(() => {
        void loadRecordings();
        void refreshToolsStatus();
        let unlisten: (() => void) | undefined;
        void onDvrStatus((evt) => {
            applyStatusEvent(evt);
        }).then((fn) => {
            unlisten = fn;
        });
        return () => {
            unlisten?.();
        };
    }, [loadRecordings, refreshToolsStatus, applyStatusEvent]);

    const scheduledItems = useMemo(
        () => recordings.filter((r) => r.status === 'scheduled'),
        [recordings]
    );
    const nonScheduledItems = useMemo(
        () => recordings.filter((r) => r.status !== 'scheduled'),
        [recordings]
    );

    const missingTools: string[] = [];
    if (toolsStatus && !toolsStatus.ffmpeg.available) {
        missingTools.push('ffmpeg.exe');
    }
    if (toolsStatus && !toolsStatus.nM3u8dlRe.available) {
        missingTools.push('N_m3u8DL-RE.exe');
    }

    const handleStartManual = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!manualChannel.trim() || !manualUrl.trim()) {
            return;
        }
        setManualSubmitting(true);
        try {
            const created = await dvrStartManual({
                channelName: manualChannel.trim(),
                streamUrl: manualUrl.trim(),
                programTitle: manualProgram.trim() || undefined,
            });
            upsertRecordingLocal(created);
            setManualOpen(false);
            setManualChannel('');
            setManualUrl('');
            setManualProgram('');
            setTab('recordings');
            pushToast({ message: 'Live DVR recording started.', variant: 'success' });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setManualSubmitting(false);
        }
    };

    const tabOptions = [
        {
            value: 'recordings' as const,
            label: `Recordings (${nonScheduledItems.length})`,
        },
        {
            value: 'scheduled' as const,
            label: `${t('RECORDINGS.STATUS.SCHEDULED')} (${scheduledItems.length})`,
        },
    ];

    return (
        <section className="h-full flex flex-col gap-4 p-5 overflow-y-auto">
            <header className="flex flex-wrap items-center justify-between gap-3">
                <div>
                    <h1 className="m-0 text-[length:var(--app-text-2xl)] font-semibold text-[var(--app-heading-color)]">
                        {t('RECORDINGS.TITLE')}
                    </h1>
                    <p className="mt-1 mb-0 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                        Manual captures and scheduled live broadcasts
                    </p>
                </div>

                <div className="flex flex-wrap items-center gap-2.5">
                    <SegmentedControl
                        value={tab}
                        onChange={setTab}
                        options={tabOptions}
                        ariaLabel="DVR views"
                    />
                    <Button
                        size="sm"
                        variant="primary"
                        leftIcon={<Plus className="w-3.5 h-3.5" />}
                        onClick={() => setManualOpen(true)}
                    >
                        {t('RECORDINGS.START_MANUAL')}
                    </Button>
                </div>
            </header>

            {missingTools.length > 0 ? (
                <div
                    role="status"
                    className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-expiry-warn-surface)] p-3.5 flex flex-wrap items-center justify-between gap-3"
                >
                    <div className="flex items-center gap-2.5 text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]">
                        <AlertTriangle
                            className="w-4 h-4 text-[var(--app-status-warning)] shrink-0"
                            aria-hidden="true"
                        />
                        <span>
                            {t('DOWNLOADS.ERROR_MISSING_TOOL', {
                                tool: missingTools.join(', '),
                            })}
                        </span>
                    </div>
                    <Button
                        size="sm"
                        variant="secondary"
                        leftIcon={<Settings className="w-3.5 h-3.5" />}
                        onClick={() => navigate('settings', 'playback')}
                    >
                        {t('SETTINGS.PLAYBACK')}
                    </Button>
                </div>
            ) : null}

            {loading && recordings.length === 0 ? (
                <StateView kind="loading" title={t('LOADING')} />
            ) : tab === 'recordings' ? (
                <RecordingsList
                    recordings={nonScheduledItems}
                    onRefresh={() => void loadRecordings()}
                />
            ) : (
                <ScheduledDvrList
                    scheduled={scheduledItems}
                    onRefresh={() => void loadRecordings()}
                    onScheduledCreated={(item) => upsertRecordingLocal(item)}
                />
            )}

            <DialogShell
                open={manualOpen}
                onClose={() => setManualOpen(false)}
                title={t('RECORDINGS.START_MANUAL')}
                subtitle="Capture a live stream immediately to your recording folder."
                size="sm"
                footer={
                    <>
                        <Button
                            variant="ghost"
                            size="sm"
                            onClick={() => setManualOpen(false)}
                        >
                            {t('CANCEL')}
                        </Button>
                        <Button
                            type="submit"
                            form="sv-manual-dvr-form"
                            variant="primary"
                            size="sm"
                            loading={manualSubmitting}
                        >
                            {t('RECORDINGS.START_MANUAL')}
                        </Button>
                    </>
                }
            >
                <form
                    id="sv-manual-dvr-form"
                    onSubmit={(e) => void handleStartManual(e)}
                    className="flex flex-col gap-3"
                >
                    <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        <span>Channel name</span>
                        <input
                            type="text"
                            required
                            value={manualChannel}
                            onChange={(e) => setManualChannel(e.target.value)}
                            placeholder="Sports 1 HD"
                            className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                        />
                    </label>
                    <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        <span>Stream URL</span>
                        <input
                            type="url"
                            required
                            value={manualUrl}
                            onChange={(e) => setManualUrl(e.target.value)}
                            placeholder="http://127.0.0.1:8080/live/stream.m3u8"
                            className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                        />
                    </label>
                    <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        <span>Programme title (optional)</span>
                        <input
                            type="text"
                            value={manualProgram}
                            onChange={(e) => setManualProgram(e.target.value)}
                            placeholder="Live Match"
                            className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                        />
                    </label>
                </form>
            </DialogShell>
        </section>
    );
}
