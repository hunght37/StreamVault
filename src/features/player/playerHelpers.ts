import { getShakaProxyUrl, savePlaybackPosition } from '../../ipc/tauriBridge';
import type {
    CssBounds,
    ExternalPlayerLaunchRequest,
    LoadStreamRequest,
    MpvSessionSnapshot,
    PlaybackTarget,
    Settings,
} from '../../types';
import type { LiveChannelItem } from '../live/types';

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

export function liveChannelToPlaybackTarget(
    ch: LiveChannelItem
): PlaybackTarget {
    return {
        streamUrl: ch.streamUrl,
        title: ch.name,
        headers: ch.headers,
        drm: ch.drm,
        isLive: true,
        playlistId: ch.playlistId,
        sourceItemKey: ch.id,
        contentId: ch.contentId,
        xtreamId: ch.xtreamId,
        contentType: 'live',
        posterUrl: ch.logoUrl,
        epgChannelId: ch.epgChannelId,
    };
}

export function buildExternalLaunchRequest(
    target: PlaybackTarget,
    settings: Settings
): ExternalPlayerLaunchRequest {
    const player = settings.player === 'vlc' ? 'vlc' : 'mpv';
    return {
        player,
        executablePath:
            player === 'vlc' ? settings.vlcPlayerPath : settings.mpvPlayerPath,
        streamUrl: target.streamUrl,
        title: target.title,
        headers: mergeTargetHeaders(target),
        extraArguments:
            player === 'vlc'
                ? settings.vlcPlayerArguments
                : settings.mpvPlayerArguments,
        reuseInstance:
            player === 'vlc'
                ? settings.vlcReuseInstance
                : settings.mpvReuseInstance,
        startSeconds: target.startTimeSeconds,
    };
}

export function persistTargetPlaybackPosition(
    target: PlaybackTarget | null,
    posSeconds: number,
    durSeconds?: number
): void {
    if (!target?.playlistId || !target.xtreamId) return;
    if (target.contentType !== 'vod' && target.contentType !== 'episode') {
        return;
    }
    if (posSeconds <= 0) return;
    void savePlaybackPosition(target.playlistId, {
        contentXtreamId: target.xtreamId,
        contentType: target.contentType,
        seriesXtreamId: target.seriesId,
        seasonNumber: target.seasonNumber,
        episodeNumber: target.episodeNumber,
        positionSeconds: Math.floor(posSeconds),
        durationSeconds: durSeconds ? Math.floor(durSeconds) : undefined,
    }).catch(() => {});
}

export function shouldShowUpNextCard(
    nextTarget: PlaybackTarget | null,
    settings: Settings,
    dismissed: boolean,
    snapshot: MpvSessionSnapshot | null
): boolean {
    if (
        !nextTarget ||
        !settings.seriesAutoplay ||
        !settings.playerUpNextCard ||
        dismissed ||
        !snapshot
    ) {
        return false;
    }
    return Boolean(
        (snapshot.durationSeconds &&
            snapshot.durationSeconds > 30 &&
            snapshot.durationSeconds - snapshot.positionSeconds <= 15) ||
            snapshot.status === 'ended'
    );
}

export interface ShakaRequestLike {
    uris?: string[];
}

export interface ShakaNetworkingEngineLike {
    registerRequestFilter?: (
        filter: (type: unknown, request: ShakaRequestLike) => Promise<void> | void
    ) => void;
    unregisterRequestFilter?: (
        filter: (type: unknown, request: ShakaRequestLike) => Promise<void> | void
    ) => void;
}

export function createLoopbackRequestFilter(
    proxiedUrl: string,
    fallbackUpstreamUrl: string,
    headers: Record<string, string> | undefined
): ((type: unknown, request: ShakaRequestLike) => Promise<void>) | null {
    let proxyUrlObj: URL;
    try {
        proxyUrlObj = new URL(proxiedUrl);
    } catch {
        return null;
    }
    const hasProxyQuery =
        proxyUrlObj.searchParams.has('url') &&
        (proxyUrlObj.pathname === '/stream' ||
            proxyUrlObj.searchParams.has('token'));
    if (!hasProxyQuery) return null;

    const proxyOrigin = proxyUrlObj.origin;
    const proxyPathname = proxyUrlObj.pathname;
    const proxyToken = proxyUrlObj.searchParams.get('token');
    const upstreamBaseUrl =
        proxyUrlObj.searchParams.get('url') || fallbackUpstreamUrl;
    const proxyCache = new Map<string, string>([[upstreamBaseUrl, proxiedUrl]]);

    const rewriteUri = async (rawUri: string): Promise<string> => {
        if (!rawUri || rawUri.startsWith('data:') || rawUri.startsWith('blob:')) {
            return rawUri;
        }
        let parsed: URL;
        try {
            parsed = new URL(rawUri, proxiedUrl);
        } catch {
            return rawUri;
        }
        if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
            return rawUri;
        }

        let resolvedUpstream: string;
        if (parsed.origin === proxyOrigin) {
            if (
                parsed.pathname === proxyPathname &&
                parsed.searchParams.has('url')
            ) {
                if (proxyToken && !parsed.searchParams.get('token')) {
                    parsed.searchParams.set('token', proxyToken);
                    return parsed.toString();
                }
                return rawUri;
            }
            const relPath =
                parsed.pathname.replace(/^\/+/u, '') +
                parsed.search +
                parsed.hash;
            try {
                resolvedUpstream = new URL(relPath, upstreamBaseUrl).toString();
            } catch {
                return rawUri;
            }
        } else {
            resolvedUpstream = parsed.toString();
        }

        const cached = proxyCache.get(resolvedUpstream);
        if (cached) return cached;

        if (headers && Object.keys(headers).length > 0) {
            try {
                const candidate = await getShakaProxyUrl(resolvedUpstream, headers);
                const parsedCandidate = new URL(candidate);
                if (parsedCandidate.searchParams.get('url') === resolvedUpstream) {
                    proxyCache.set(resolvedUpstream, candidate);
                    return candidate;
                }
            } catch {
                // Fall back to synchronous token-preserving proxy URL
            }
        }

        const next = new URL(proxiedUrl);
        next.search = '';
        next.searchParams.set('url', resolvedUpstream);
        if (proxyToken) next.searchParams.set('token', proxyToken);
        const built = next.toString();
        proxyCache.set(resolvedUpstream, built);
        return built;
    };

    return async (_type: unknown, request: ShakaRequestLike) => {
        if (!Array.isArray(request?.uris) || request.uris.length === 0) return;
        request.uris = await Promise.all(request.uris.map((uri) => rewriteUri(uri)));
    };
}
