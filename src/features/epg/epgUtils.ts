import type { EpgProgram } from '../../types';

export function clampEpgOffsetMinutes(minutes: number): number {
    if (!Number.isFinite(minutes)) {
        return 0;
    }
    return Math.max(-720, Math.min(720, Math.round(minutes)));
}

export function parseEpgTimestampSecs(
    raw?: string | null,
    explicitSecs?: number
): number | null {
    if (typeof explicitSecs === 'number' && Number.isFinite(explicitSecs) && explicitSecs > 0) {
        return Math.floor(explicitSecs);
    }
    const trimmed = raw?.trim();
    if (!trimmed) {
        return null;
    }
    const compact =
        /^(\d{4})(\d{2})(\d{2})(\d{2})(\d{2})(\d{2})(?:\s*([+-])(\d{2})(\d{2}))?$/.exec(
            trimmed
        );
    if (compact) {
        const [, yr, mo, dy, hr, mn, sc, sign, offH, offM] = compact;
        const utcMs = Date.UTC(
            Number(yr),
            Number(mo) - 1,
            Number(dy),
            Number(hr),
            Number(mn),
            Number(sc)
        );
        const offsetMins =
            sign && offH && offM
                ? (sign === '-' ? -1 : 1) * (Number(offH) * 60 + Number(offM))
                : 0;
        return Math.floor((utcMs - offsetMins * 60_000) / 1000);
    }
    const parsedMs = Date.parse(trimmed);
    if (!Number.isNaN(parsedMs)) {
        return Math.floor(parsedMs / 1000);
    }
    return null;
}

export function applyEpgOffsetSecs(
    epochSecs: number,
    offsetMinutes: number
): number {
    return epochSecs + clampEpgOffsetMinutes(offsetMinutes) * 60;
}

export function formatEpgClock(epochSecs: number): string {
    const d = new Date(epochSecs * 1000);
    const hh = String(d.getHours()).padStart(2, '0');
    const mm = String(d.getMinutes()).padStart(2, '0');
    return `${hh}:${mm}`;
}

export function formatEpgDateTime(epochSecs: number): string {
    const d = new Date(epochSecs * 1000);
    return `${d.toLocaleDateString()} ${formatEpgClock(epochSecs)}`;
}

export function resolveProgramRangeSecs(
    program: EpgProgram,
    offsetMinutes: number
): { startSecs: number; stopSecs: number } | null {
    const rawStart = parseEpgTimestampSecs(program.start, program.startTimestamp);
    const rawStop = parseEpgTimestampSecs(program.stop, program.stopTimestamp);
    if (rawStart === null || rawStop === null) {
        return null;
    }
    return {
        startSecs: applyEpgOffsetSecs(rawStart, offsetMinutes),
        stopSecs: applyEpgOffsetSecs(rawStop, offsetMinutes),
    };
}

export function computeProgramProgress(
    startSecs: number,
    stopSecs: number,
    nowSecs: number
): number | null {
    if (nowSecs < startSecs || nowSecs >= stopSecs || stopSecs <= startSecs) {
        return null;
    }
    return Math.max(
        0,
        Math.min(100, ((nowSecs - startSecs) / (stopSecs - startSecs)) * 100)
    );
}
