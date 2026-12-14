import type { CssBounds, LoadStreamRequest, PlaybackTarget } from '../../types';

export function formatPlaybackTime(seconds?: number): string {
    if (seconds === undefined || !Number.isFinite(seconds) || seconds < 0) {
        return '0:00';
    }
    const total = Math.floor(seconds);
    const hrs = Math.floor(total / 3600);
    const mins = Math.floor((total % 3600) / 60);
    const secs = total % 60;
    const mm = hrs > 0 ? String(mins).padStart(2, '0') : String(mins);
    const ss = String(secs).padStart(2, '0');
    return hrs > 0 ? `${hrs}:${mm}:${ss}` : `${mm}:${ss}`;
}

export function measureElementBounds(el: HTMLElement): {
    cssBounds: CssBounds;
    zoomFactor: number;
    displayScaleFactor: number;
} {
    const rect = el.getBoundingClientRect();
    const dpr =
        typeof window !== 'undefined' &&
        Number.isFinite(window.devicePixelRatio) &&
        window.devicePixelRatio > 0
            ? window.devicePixelRatio
            : 1;
    const zoom =
        typeof window !== 'undefined' &&
        window.visualViewport &&
        Number.isFinite(window.visualViewport.scale) &&
        window.visualViewport.scale > 0
            ? window.visualViewport.scale
            : 1;

    return {
        cssBounds: {
            x: rect.left,
            y: rect.top,
            width: Math.max(1, rect.width || el.clientWidth || 640),
            height: Math.max(1, rect.height || el.clientHeight || 360),
        },
        zoomFactor: zoom,
        displayScaleFactor: dpr,
    };
}

export function buildLoadStreamRequest(
    target: PlaybackTarget,
    trustedInsecureTlsHosts: string[]
): LoadStreamRequest {
    return {
        streamUrl: target.streamUrl,
        title: target.title,
        headers: target.headers,
        userAgent: target.userAgent,
        referer: target.referer,
        origin: target.origin,
        isLive: target.isLive,
        startTimeSeconds: target.startTimeSeconds,
        trustedInsecureTlsHosts,
    };
}

export function mergeTargetHeaders(
    target: PlaybackTarget
): Record<string, string> | undefined {
    const merged: Record<string, string> = { ...(target.headers ?? {}) };
    if (target.userAgent?.trim() && !merged['User-Agent']) {
        merged['User-Agent'] = target.userAgent.trim();
    }
    if (target.referer?.trim() && !merged.Referer) {
        merged.Referer = target.referer.trim();
    }
    if (target.origin?.trim() && !merged.Origin) {
        merged.Origin = target.origin.trim();
    }
    return Object.keys(merged).length > 0 ? merged : undefined;
}
