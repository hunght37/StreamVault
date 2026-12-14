import { CalendarClock, Download, Play } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell } from '../../components/ui';
import { downloadEnqueue, dvrSchedule } from '../../ipc/tauriBridge';
import { useDvrStore, useSourcesStore, useToastStore } from '../../state';
import type { DvrSource, EpgProgram, Playlist } from '../../types';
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

function formatXtreamStart(epochSecs: number, serverTimezone?: string): string {
    const pad2 = (n: number) => String(n).padStart(2, '0');
    const tz = serverTimezone?.trim();
    if (tz) {
        if (tz === 'UTC') {
            const d = new Date(epochSecs * 1000);
            return `${d.getUTCFullYear()}-${pad2(d.getUTCMonth() + 1)}-${pad2(d.getUTCDate())}:${pad2(d.getUTCHours())}-${pad2(d.getUTCMinutes())}`;
        }
        const fixedMatch = /^UTC([+-])(\d{2}):(\d{2})$/.exec(tz);
        if (fixedMatch) {
            const sign = fixedMatch[1] === '-' ? -1 : 1;
            const offsetMins =
                sign * (Number(fixedMatch[2]) * 60 + Number(fixedMatch[3]));
            const d = new Date((epochSecs + offsetMins * 60) * 1000);
            return `${d.getUTCFullYear()}-${pad2(d.getUTCMonth() + 1)}-${pad2(d.getUTCDate())}:${pad2(d.getUTCHours())}-${pad2(d.getUTCMinutes())}`;
        }
        try {
            const parts = new Intl.DateTimeFormat('en-CA', {
                timeZone: tz,
                year: 'numeric',
                month: '2-digit',
                day: '2-digit',
                hour: '2-digit',
                minute: '2-digit',
                hourCycle: 'h23',
            }).formatToParts(new Date(epochSecs * 1000));
            const get = (type: string) =>
                parts.find((p) => p.type === type)?.value ?? '';
            const yr = get('year');
            const mo = get('month');
            const dy = get('day');
            const hr = get('hour') === '24' ? '00' : get('hour');
            const mn = get('minute');
            if (yr && mo && dy && hr && mn) {
                return `${yr}-${mo}-${dy}:${hr}-${mn}`;
            }
        } catch {
            // Fall back to UTC below.
        }
    }
    const d = new Date(epochSecs * 1000);
    return `${d.getUTCFullYear()}-${pad2(d.getUTCMonth() + 1)}-${pad2(d.getUTCDate())}:${pad2(d.getUTCHours())}-${pad2(d.getUTCMinutes())}`;
}

function buildXtreamTimeshiftUrl(
    channel: LiveChannelItem,
    playlist: Playlist | null,
    startSecs: number,
    stopSecs: number
): string | null {
    const durationMins = Math.max(1, Math.round((stopSecs - startSecs) / 60));
    const formattedStart = formatXtreamStart(startSecs, playlist?.serverTimezone);

    let base = '';
    let user = '';
    let pass = '';
    let streamId = channel.xtreamId ? String(channel.xtreamId) : '';
    let ext = 'ts';

    if (channel.streamUrl) {
        try {
            const parsed = new URL(channel.streamUrl);
            const match = /^(.*)\/live\/([^/]+)\/([^/]+)\/(\d+)\.([a-z0-9]+)$/i.exec(
                parsed.pathname
            );
            if (match) {
                base = `${parsed.origin}${match[1]}`;
                user = match[2];
                pass = match[3];
                streamId = streamId || match[4];
                ext = match[5] || 'ts';
            }
        } catch {
            // Fall back to playlist fields below.
        }
    }

    if (!base && playlist) {
        base = (playlist.serverUrl ?? playlist.url ?? '')
            .trim()
            .replace(/\/+$/u, '')
            .replace(/\/(get\.php|player_api\.php|panel_api\.php)$/iu, '');
    }
    if (!user && playlist?.username) {
        user = encodeURIComponent(playlist.username.trim());
    }
    if (!pass && playlist?.password) {
        pass = encodeURIComponent(playlist.password.trim());
    }

    if (!base || !user || !pass || !streamId) {
        return null;
    }
    return `${base}/timeshift/${user}/${pass}/${durationMins}/${formattedStart}/${streamId}.${ext}`;
}

function resolveCatchupPlaybackUrl(
    channel: LiveChannelItem,
    program: EpgProgram,
    playlist: Playlist | null,
    startSecs: number,
    stopSecs: number
): string | null {
    if (channel.rawChannel) {
        return resolveM3uCatchupUrl(channel.rawChannel, program);
    }
    if (channel.catchupDays > 0 && channel.sourceType === 'xtream') {
        return buildXtreamTimeshiftUrl(channel, playlist, startSecs, stopSecs);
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
    const playlists = useSourcesStore((s) => s.playlists);
    const pushToast = useToastStore((s) => s.pushToast);
    const upsertRecordingLocal = useDvrStore((s) => s.upsertRecordingLocal);
    const [busy, setBusy] = useState<'download' | 'dvr' | null>(null);

    if (!open || !channel || !program) {
        return null;
    }

    const sourcePlaylist =
        playlists.find((p) => p._id === channel.playlistId) ?? null;
    const range = resolveProgramRangeSecs(program, offsetMinutes);
    const nowSecs = Math.floor(Date.now() / 1000);
    const isPastOrCurrent = range ? range.startSecs <= nowSecs : false;
    const isFutureOrCurrent = range ? range.stopSecs > nowSecs : false;

    const catchupUrl =
        range && isPastOrCurrent
            ? resolveCatchupPlaybackUrl(
                  channel,
                  program,
                  sourcePlaylist,
                  range.startSecs,
                  range.stopSecs
              )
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
                catchup:
                    channel.rawChannel?.catchup?.type ||
                    (channel.sourceType === 'xtream' ? 'shift' : undefined),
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
