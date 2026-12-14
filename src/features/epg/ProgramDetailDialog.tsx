import { CalendarClock, Download, Play } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell } from '../../components/ui';
import { downloadEnqueue, dvrSchedule } from '../../ipc/tauriBridge';
import { useDvrStore, useToastStore } from '../../state';
import type { DvrSource, EpgProgram } from '../../types';
import { resolveM3uCatchupUrl } from '../../utils';
import type { LiveChannelItem } from '../live/types';
import { formatEpgDateTime, resolveProgramRangeSecs } from './epgUtils';

export interface ProgramDetailDialogProps {
    open: boolean;
    channel: LiveChannelItem | null;
    program: EpgProgram | null;
    offsetMinutes: number;
    onClose: () => void;
    onPlayCatchup?: (catchupUrl: string, program: EpgProgram, channel: LiveChannelItem) => void;
}

function resolveCatchupPlaybackUrl(
    channel: LiveChannelItem,
    program: EpgProgram,
    startSecs: number,
    stopSecs: number
): string | null {
    if (channel.rawChannel) {
        return resolveM3uCatchupUrl(channel.rawChannel, program);
    }
    if (channel.catchupDays > 0 && channel.streamUrl) {
        const durationMins = Math.max(1, Math.round((stopSecs - startSecs) / 60));
        try {
            const url = new URL(channel.streamUrl);
            url.searchParams.set('utc', String(startSecs));
            url.searchParams.set('duration', String(durationMins));
            return url.toString();
        } catch {
            return null;
        }
    }
    return null;
}

function buildDvrSource(channel: LiveChannelItem): DvrSource {
    if (channel.sourceType === 'xtream' && typeof channel.xtreamId === 'number') {
        return {
            sourceType: 'xtream',
            playlistId: channel.playlistId,
            xtreamId: channel.xtreamId,
            streamFormat: 'auto',
        };
    }
    if (channel.sourceType === 'stalker') {
        return {
            sourceType: 'stalker',
            playlistId: channel.playlistId,
            channelId: channel.id,
            cmd: channel.streamUrl,
        };
    }
    return {
        sourceType: 'm3u',
        playlistId: channel.playlistId,
        channelId: channel.id,
        streamUrl: channel.streamUrl,
    };
}

export function ProgramDetailDialog({
    open,
    channel,
    program,
    offsetMinutes,
    onClose,
    onPlayCatchup,
}: ProgramDetailDialogProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);
    const upsertRecordingLocal = useDvrStore((s) => s.upsertRecordingLocal);
    const [busy, setBusy] = useState<'download' | 'dvr' | null>(null);

    if (!open || !channel || !program) {
        return null;
    }

    const range = resolveProgramRangeSecs(program, offsetMinutes);
    const nowSecs = Math.floor(Date.now() / 1000);
    const isPastOrCurrent = range ? range.startSecs <= nowSecs : false;
    const isFutureOrCurrent = range ? range.stopSecs > nowSecs : false;

    const catchupUrl =
        range && isPastOrCurrent
            ? resolveCatchupPlaybackUrl(channel, program, range.startSecs, range.stopSecs)
            : null;

    const handleDownloadCatchup = async () => {
        if (!catchupUrl || !range) {
            return;
        }
        setBusy('download');
        try {
            await downloadEnqueue({
                playlistId: channel.playlistId,
                xtreamId: channel.xtreamId ?? 0,
                contentType: 'catchup',
                programmeStart: range.startSecs,
                catchup: 'shift',
                title: `${channel.name} - ${program.title}`,
                url: catchupUrl,
                posterUrl: program.iconUrl ?? channel.logoUrl,
                requestHeaders: channel.headers,
                drm: channel.drm,
            });
            pushToast({
                message: t('DOWNLOADS.STATUS.QUEUED'),
                variant: 'success',
            });
            onClose();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusy(null);
        }
    };

    const handleScheduleDvr = async () => {
        if (!range) {
            return;
        }
        setBusy('dvr');
        try {
            const recording = await dvrSchedule({
                source: buildDvrSource(channel),
                scheduledStart: new Date(range.startSecs * 1000).toISOString(),
                scheduledStop: new Date(range.stopSecs * 1000).toISOString(),
                channelName: channel.name,
                channelLogoUrl: channel.logoUrl,
                playlistId: channel.playlistId,
                playlistName: channel.playlistName,
                sourceType: channel.sourceType,
                epgChannelId: channel.epgChannelId,
                programTitle: program.title,
                programDescription: program.desc,
                requestHeaders: channel.headers,
            });
            upsertRecordingLocal(recording);
            pushToast({
                message: t('RECORDINGS.STATUS.SCHEDULED'),
                variant: 'success',
            });
            onClose();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusy(null);
        }
    };

    return (
        <DialogShell
            open={open}
            onClose={onClose}
            title={program.title}
            subtitle={channel.name}
            size="md"
            footer={
                <div className="flex flex-wrap items-center justify-end gap-2">
                    {catchupUrl ? (
                        <>
                            {onPlayCatchup ? (
                                <Button
                                    variant="primary"
                                    size="sm"
                                    leftIcon={<Play className="w-3.5 h-3.5" />}
                                    onClick={() => {
                                        onPlayCatchup(catchupUrl, program, channel);
                                        onClose();
                                    }}
                                >
                                    {t('CHANNELS.CATCHUP_AVAILABLE')}
                                </Button>
                            ) : null}
                            <Button
                                variant="secondary"
                                size="sm"
                                loading={busy === 'download'}
                                leftIcon={<Download className="w-3.5 h-3.5" />}
                                onClick={() => void handleDownloadCatchup()}
                            >
                                {t('EPG.PROGRAM_DIALOG.DOWNLOAD_ARCHIVE')}
                            </Button>
                        </>
                    ) : null}

                    {isFutureOrCurrent && range ? (
                        <Button
                            variant="secondary"
                            size="sm"
                            loading={busy === 'dvr'}
                            leftIcon={<CalendarClock className="w-3.5 h-3.5" />}
                            onClick={() => void handleScheduleDvr()}
                        >
                            {t('EPG.PROGRAM_DIALOG.SCHEDULE_RECORDING')}
                        </Button>
                    ) : null}

                    <Button variant="ghost" size="sm" onClick={onClose}>
                        {t('CLOSE')}
                    </Button>
                </div>
            }
        >
            <div className="flex flex-col gap-3">
                {range ? (
                    <div className="sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        {formatEpgDateTime(range.startSecs)} —{' '}
                        {formatEpgDateTime(range.stopSecs)}
                    </div>
                ) : null}

                <div className="flex flex-wrap items-center gap-2">
                    {program.category ? (
                        <span className="px-2 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] bg-[var(--app-neutral-tag-surface)] text-[var(--app-body-color)]">
                            {program.category}
                        </span>
                    ) : null}
                    {program.episodeNum ? (
                        <span className="px-2 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] bg-[var(--app-neutral-tag-surface)] text-[var(--app-body-color)]">
                            {program.episodeNum}
                        </span>
                    ) : null}
                    {program.rating ? (
                        <span className="px-2 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] bg-[var(--app-neutral-tag-surface)] text-[var(--app-body-color)]">
                            {program.rating}
                        </span>
                    ) : null}
                </div>

                <p className="m-0 text-[length:var(--app-text-sm)] text-[var(--app-body-color)] leading-relaxed">
                    {program.desc || t('EPG.NO_PROGRAM_INFO')}
                </p>
            </div>
        </DialogShell>
    );
}
