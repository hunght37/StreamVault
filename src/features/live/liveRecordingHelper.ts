import { dvrStartManual, dvrStop, stalkerCreateLink } from '../../ipc/tauriBridge';
import type { ToastVariant } from '../../state';
import type { DvrStartManualParams, EpgProgram, PlaybackTarget, Playlist, RecordingItem } from '../../types';
import type { LiveChannelItem } from './types';

type TranslateFn = (key: string, opts?: Record<string, unknown>) => string;
type PushToastFn = (opts: { message: string; variant?: ToastVariant }) => unknown;

interface BaseToggleOpts {
    playlist?: Playlist | null;
    recordings: readonly RecordingItem[];
    upsertRecordingLocal: (recording: RecordingItem) => void;
    pushToast: PushToastFn;
    t: TranslateFn;
}

function hasHeader(headers: Record<string, string>, name: string): boolean {
    const target = name.toLowerCase();
    return Object.keys(headers).some((k) => k.toLowerCase() === target && Boolean(headers[k]?.trim()));
}

export function mergeLiveChannelHeaders(
    playlist: Playlist | null | undefined,
    headers?: Record<string, string>
): Record<string, string> | undefined {
    const merged: Record<string, string> = { ...(headers ?? {}) };
    for (const [name, val] of [['User-Agent', playlist?.userAgent], ['Referer', playlist?.referrer], ['Origin', playlist?.origin]] as const) {
        const trimmed = val?.trim();
        if (trimmed && !hasHeader(merged, name)) merged[name] = trimmed;
    }
    return Object.keys(merged).length > 0 ? merged : undefined;
}

export function findActiveRecording(
    recordings: readonly RecordingItem[],
    criteria: { sourceItemKey?: string; channelName?: string; streamUrl?: string }
): RecordingItem | undefined {
    const hasIdentity = Boolean(criteria.sourceItemKey || criteria.streamUrl);
    return recordings.find((r) => {
        if (r.status !== 'recording') {
            return false;
        }
        if (criteria.sourceItemKey && r.sourceItemKey && r.sourceItemKey === criteria.sourceItemKey) {
            return true;
        }
        if (criteria.streamUrl && r.streamUrl && r.streamUrl === criteria.streamUrl) {
            return true;
        }
        if (!hasIdentity || (!r.sourceItemKey && !r.streamUrl)) {
            return Boolean(criteria.channelName) && r.channelName === criteria.channelName;
        }
        return false;
    });
}

function isValidStreamUrl(raw: string): boolean {
    try {
        return ['http:', 'https:', 'rtmp:', 'rtmps:', 'rtsp:', 'rtsps:'].includes(
            new URL(raw.trim()).protocol
        );
    } catch {
        return false;
    }
}

export async function resolveChannelDvrStream(
    channel: Pick<LiveChannelItem, 'id' | 'xtreamId' | 'playlistId' | 'sourceType' | 'streamUrl' | 'headers'>,
    playlist?: Playlist | null
): Promise<{ streamUrl: string; headers?: Record<string, string> }> {
    let streamUrl = channel.streamUrl.trim();
    let resolvedHeaders: Record<string, string> | undefined;
    if (channel.sourceType === 'stalker' && !/^https?:\/\//i.test(streamUrl)) {
        const res = await stalkerCreateLink({
            playlistId: channel.playlistId,
            mediaType: 'itv',
            cmd: streamUrl || String(channel.xtreamId ?? channel.id),
        });
        streamUrl = res.streamUrl.trim();
        resolvedHeaders = res.headers;
    }
    const headers = mergeLiveChannelHeaders(
        playlist,
        resolvedHeaders ? { ...channel.headers, ...resolvedHeaders } : channel.headers
    );
    return { streamUrl, headers };
}

async function runToggle(
    activeRec: RecordingItem | undefined,
    buildParams: () => Promise<DvrStartManualParams>,
    { upsertRecordingLocal, pushToast, t }: BaseToggleOpts
): Promise<void> {
    try {
        if (activeRec) {
            await dvrStop(activeRec.id);
            pushToast({ message: t('RECORDINGS.STOP'), variant: 'info' });
            return;
        }
        const resolved = await buildParams();
        if (!isValidStreamUrl(resolved.streamUrl)) {
            pushToast({ message: t('RECORDINGS.ERRORS.INVALID_STREAM_URL'), variant: 'danger' });
            return;
        }
        upsertRecordingLocal(await dvrStartManual(resolved));
        pushToast({ message: t('RECORDINGS.STATUS.RECORDING'), variant: 'success' });
    } catch (err) {
        pushToast({ message: err instanceof Error ? err.message : String(err), variant: 'danger' });
    }
}

export async function toggleChannelRecording(opts: BaseToggleOpts & { channel: LiveChannelItem; currentProgram?: EpgProgram | null }): Promise<void> {
    const { channel, playlist, currentProgram, recordings } = opts;
    const active = findActiveRecording(recordings, { sourceItemKey: channel.id, channelName: channel.name, streamUrl: channel.streamUrl });
    await runToggle(active, async () => {
        const { streamUrl, headers } = await resolveChannelDvrStream(channel, playlist);
        return {
            streamUrl,
            headers,
            drm: channel.drm, channelName: channel.name, channelLogoUrl: channel.logoUrl,
            playlistId: channel.playlistId, playlistName: channel.playlistName, sourceType: channel.sourceType,
            epgChannelId: channel.epgChannelId, programTitle: currentProgram?.title,
            programDescription: currentProgram?.desc, programStart: currentProgram?.start,
            programStop: currentProgram?.stop, sourceItemKey: channel.id,
        };
    }, opts);
}

export async function togglePlaybackTargetRecording(opts: BaseToggleOpts & { target: PlaybackTarget }): Promise<void> {
    const { target, playlist, recordings } = opts;
    const sourceItemKey =
        target.sourceItemKey ??
        (target.playlistId && typeof target.contentId === 'number'
            ? `xtream:${target.playlistId}:${target.contentId}`
            : undefined);
    const active = findActiveRecording(recordings, { sourceItemKey, channelName: target.title, streamUrl: target.streamUrl });
    await runToggle(active, async () => {
        const base: Record<string, string> = { ...(target.headers ?? {}) };
        for (const [k, v] of [['User-Agent', target.userAgent], ['Referer', target.referer], ['Origin', target.origin]] as const) {
            if (v?.trim() && !hasHeader(base, k)) base[k] = v.trim();
        }
        const sourceType = playlist?.type === 'xtream' ? 'xtream' : playlist?.type === 'stalker' ? 'stalker' : 'm3u';
        return {
            streamUrl: target.streamUrl.trim(), headers: mergeLiveChannelHeaders(playlist, base),
            drm: target.drm, channelName: target.title, channelLogoUrl: target.posterUrl,
            playlistId: target.playlistId ?? playlist?._id, playlistName: playlist?.title,
            sourceType, epgChannelId: target.epgChannelId, sourceItemKey,
        };
    }, opts);
}
