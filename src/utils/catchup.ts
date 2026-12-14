import type { Channel, EpgProgram } from '../types';

type CatchupSupportMode = 'none' | 'source' | 'shift' | 'append';

const TEMPLATE_TOKENS = [
    '{utc}',
    '${utc}',
    '{start}',
    '${start}',
    '{end}',
    '${end}',
    '{utcend}',
    '${utcend}',
    '{lutc}',
    '${lutc}',
    '{now}',
    '${now}',
    '{duration}',
    '${duration}',
    '{offset}',
    '${offset}',
    '{Y}',
    '${Y}',
    '{m}',
    '${m}',
    '{d}',
    '${d}',
    '{H}',
    '${H}',
    '{M}',
    '${M}',
    '{S}',
    '${S}',
];

export function getM3uArchiveDays(channel: Channel): number {
    const candidate = [
        channel.catchup?.days,
        channel.timeshift,
        channel.tvg?.rec,
    ].find((v) => typeof v === 'string' && v.trim() !== '');
    if (!candidate) {
        return 0;
    }
    const parsed = Number(candidate.trim());
    if (!Number.isFinite(parsed) || parsed <= 0) {
        return 0;
    }
    return Math.floor(parsed);
}

export function isM3uCatchupPlaybackSupported(channel: Channel): boolean {
    return getM3uCatchupSupportMode(channel) !== 'none';
}

export function resolveM3uCatchupUrl(
    channel: Channel,
    program: EpgProgram,
    nowTimestampSeconds?: number
): string | null {
    const supportMode = getM3uCatchupSupportMode(channel);
    if (supportMode === 'none') {
        return null;
    }

    const startTs = resolveTimestampSeconds(program.start, program.startTimestamp);
    if (startTs === null) {
        return null;
    }
    const endTs =
        resolveTimestampSeconds(program.stop, program.stopTimestamp) ?? startTs;
    const nowTs =
        typeof nowTimestampSeconds === 'number' &&
        Number.isFinite(nowTimestampSeconds) &&
        nowTimestampSeconds > 0
            ? Math.floor(nowTimestampSeconds)
            : Math.floor(Date.now() / 1000);

    let baseUrl = '';
    if (supportMode === 'source') {
        baseUrl = (channel.catchup?.source ?? '').trim();
    } else if (supportMode === 'shift') {
        baseUrl = channel.url.trim();
    } else if (supportMode === 'append') {
        baseUrl = `${channel.url.trim()}${(channel.catchup?.source ?? '').trim()}`;
    }

    if (!baseUrl) {
        return null;
    }

    if (
        (supportMode === 'source' || supportMode === 'append') &&
        TEMPLATE_TOKENS.some((tok) => baseUrl.includes(tok))
    ) {
        const substituted = substituteCatchupTemplate(
            baseUrl,
            startTs,
            endTs,
            nowTs
        );
        return isHttpUrl(substituted) ? substituted : null;
    }

    return setCatchupQueryParams(baseUrl, startTs, nowTs);
}

export function getM3uCatchupWindowEndSeconds(
    playbackUrl?: string | null
): number | null {
    if (!playbackUrl) {
        return null;
    }
    try {
        const parsed = new URL(playbackUrl.trim());
        const lutc = parsed.searchParams.get('lutc');
        if (!lutc) {
            return null;
        }
        const ts = Number.parseInt(lutc, 10);
        return Number.isFinite(ts) && ts > 0 ? ts : null;
    } catch {
        return null;
    }
}

function getM3uCatchupSupportMode(channel: Channel): CatchupSupportMode {
    if (getM3uArchiveDays(channel) === 0) {
        return 'none';
    }
    const catchupSource = (channel.catchup?.source ?? '').trim();
    const catchupType = (channel.catchup?.type ?? '').trim().toLowerCase();
    const streamUrl = channel.url.trim();

    if (isHttpUrl(catchupSource)) {
        return 'source';
    }
    if (catchupType === 'append' && catchupSource && isHttpUrl(streamUrl)) {
        return 'append';
    }
    if ((catchupType === 'shift' || catchupType === '') && isHttpUrl(streamUrl)) {
        return 'shift';
    }
    return 'none';
}

function resolveTimestampSeconds(
    dateStr: string,
    unixTs?: number
): number | null {
    if (typeof unixTs === 'number' && Number.isFinite(unixTs) && unixTs > 0) {
        return Math.floor(unixTs);
    }
    const trimmed = dateStr.trim();
    if (!trimmed) {
        return null;
    }
    const ms = Date.parse(trimmed);
    if (!Number.isNaN(ms)) {
        return Math.floor(ms / 1000);
    }
    const compact = /^(\d{4})(\d{2})(\d{2})(\d{2})(\d{2})(\d{2})(?:\s*([+-])(\d{2})(\d{2}))?$/.exec(
        trimmed
    );
    if (!compact) {
        return null;
    }
    const [, yr, mo, dy, hr, mn, sc, sign, offH, offM] = compact;
    const utcMs = Date.UTC(
        Number(yr),
        Number(mo) - 1,
        Number(dy),
        Number(hr),
        Number(mn),
        Number(sc)
    );
    const offsetMinutes =
        sign && offH && offM
            ? (sign === '-' ? -1 : 1) * (Number(offH) * 60 + Number(offM))
            : 0;
    return Math.floor((utcMs - offsetMinutes * 60_000) / 1000);
}

function substituteCatchupTemplate(
    template: string,
    startTs: number,
    endTs: number,
    nowTs: number
): string {
    const dt = new Date(startTs * 1000);
    const pad2 = (n: number) => String(n).padStart(2, '0');
    const duration = Math.max(0, endTs - startTs);
    const offset = Math.max(0, nowTs - startTs);

    const replacements: Array<[string, string]> = [
        ['${utcend}', String(endTs)],
        ['{utcend}', String(endTs)],
        ['${start}', String(startTs)],
        ['{start}', String(startTs)],
        ['${utc}', String(startTs)],
        ['{utc}', String(startTs)],
        ['${end}', String(endTs)],
        ['{end}', String(endTs)],
        ['${lutc}', String(nowTs)],
        ['{lutc}', String(nowTs)],
        ['${now}', String(nowTs)],
        ['{now}', String(nowTs)],
        ['${duration}', String(duration)],
        ['{duration}', String(duration)],
        ['${offset}', String(offset)],
        ['{offset}', String(offset)],
        ['${Y}', String(dt.getUTCFullYear())],
        ['{Y}', String(dt.getUTCFullYear())],
        ['${m}', pad2(dt.getUTCMonth() + 1)],
        ['{m}', pad2(dt.getUTCMonth() + 1)],
        ['${d}', pad2(dt.getUTCDate())],
        ['{d}', pad2(dt.getUTCDate())],
        ['${H}', pad2(dt.getUTCHours())],
        ['{H}', pad2(dt.getUTCHours())],
        ['${M}', pad2(dt.getUTCMinutes())],
        ['{M}', pad2(dt.getUTCMinutes())],
        ['${S}', pad2(dt.getUTCSeconds())],
        ['{S}', pad2(dt.getUTCSeconds())],
    ];

    let out = template;
    for (const [token, val] of replacements) {
        out = out.split(token).join(val);
    }
    return out;
}

function setCatchupQueryParams(
    rawUrl: string,
    utc: number,
    lutc: number
): string | null {
    try {
        const url = new URL(rawUrl.trim());
        url.searchParams.delete('utc');
        url.searchParams.delete('lutc');
        url.searchParams.append('utc', String(utc));
        url.searchParams.append('lutc', String(lutc));
        return url.toString();
    } catch {
        return null;
    }
}

function isHttpUrl(value: string): boolean {
    try {
        const url = new URL(value);
        return url.protocol === 'http:' || url.protocol === 'https:';
    } catch {
        return false;
    }
}
