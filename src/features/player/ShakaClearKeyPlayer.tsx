import { ShieldAlert, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import { getShakaProxyUrl } from '../../ipc/tauriBridge';
import { usePlayerStore } from '../../state';
import type { PlaybackTarget } from '../../types';
import { mergeTargetHeaders } from './playerHelpers';

export interface ShakaClearKeyPlayerProps {
    target: PlaybackTarget;
    onTimeUpdate?: (positionSeconds: number, durationSeconds?: number) => void;
    onEnded?: () => void;
    onPlaybackError?: (message: string) => void;
    onClose: () => void;
}

interface ShakaRequestLike {
    uris?: string[];
}

interface ShakaNetworkingEngineLike {
    registerRequestFilter?: (
        filter: (type: unknown, request: ShakaRequestLike) => Promise<void> | void
    ) => void;
    unregisterRequestFilter?: (
        filter: (type: unknown, request: ShakaRequestLike) => Promise<void> | void
    ) => void;
}

function createLoopbackRequestFilter(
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
    if (!hasProxyQuery) {
        return null;
    }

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
        if (cached) {
            return cached;
        }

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
        if (proxyToken) {
            next.searchParams.set('token', proxyToken);
        }
        const built = next.toString();
        proxyCache.set(resolvedUpstream, built);
        return built;
    };

    return async (_type: unknown, request: ShakaRequestLike) => {
        if (!Array.isArray(request?.uris) || request.uris.length === 0) {
            return;
        }
        request.uris = await Promise.all(
            request.uris.map((uri) => rewriteUri(uri))
        );
    };
}

export function ShakaClearKeyPlayer({
    target,
    onTimeUpdate,
    onEnded,
    onPlaybackError,
    onClose,
}: ShakaClearKeyPlayerProps) {
    const { t } = useTranslation();
    const setActiveSession = usePlayerStore((s) => s.setActiveSession);
    const clearSession = usePlayerStore((s) => s.clearSession);

    const videoRef = useRef<HTMLVideoElement>(null);
    const [error, setError] = useState<string | null>(null);
    const [loading, setLoading] = useState(true);

    const unsupportedDrm = Boolean(target.drm && !target.drm.supported);

    useEffect(() => {
        setActiveSession('shaka-web', null, null);
        return () => {
            clearSession();
        };
    }, [setActiveSession, clearSession]);

    useEffect(() => {
        if (unsupportedDrm) {
            setLoading(false);
            return;
        }
        const videoEl = videoRef.current;
        if (!videoEl) return;

        let cancelled = false;
        let playerInstance: {
            destroy: () => Promise<void>;
            getNetworkingEngine?: () => ShakaNetworkingEngineLike | null;
        } | null = null;
        let networkingEngine: ShakaNetworkingEngineLike | null = null;
        let requestFilter:
            | ((type: unknown, request: ShakaRequestLike) => Promise<void>)
            | null = null;

        const initShaka = async () => {
            setLoading(true);
            setError(null);
            try {
                const shakaMod = await import('shaka-player');
                const shaka = shakaMod.default ?? shakaMod;
                shaka.polyfill?.installAll?.();
                if (shaka.Player?.isBrowserSupported && !shaka.Player.isBrowserSupported()) {
                    throw new Error('Shaka Player is not supported in this WebView');
                }

                const headers = mergeTargetHeaders(target);
                const proxiedUrl = await getShakaProxyUrl(target.streamUrl, headers);
                if (cancelled) return;

                const player = new shaka.Player();
                playerInstance = player as unknown as typeof playerInstance;
                await player.attach(videoEl);
                if (cancelled) return;

                networkingEngine =
                    (
                        player as unknown as {
                            getNetworkingEngine?: () => ShakaNetworkingEngineLike | null;
                        }
                    ).getNetworkingEngine?.() ?? null;
                requestFilter = createLoopbackRequestFilter(
                    proxiedUrl,
                    target.streamUrl,
                    headers
                );
                if (networkingEngine && requestFilter) {
                    networkingEngine.registerRequestFilter?.(requestFilter);
                }

                if (
                    target.drm?.clearKeys &&
                    Object.keys(target.drm.clearKeys).length > 0
                ) {
                    player.configure({
                        drm: {
                            clearKeys: target.drm.clearKeys,
                        },
                    });
                }

                await player.load(
                    proxiedUrl,
                    target.startTimeSeconds && target.startTimeSeconds > 0
                        ? target.startTimeSeconds
                        : undefined
                );
                if (!cancelled) {
                    setLoading(false);
                }
            } catch (err) {
                if (!cancelled) {
                    const msg = err instanceof Error ? err.message : String(err);
                    setError(msg);
                    setLoading(false);
                    onPlaybackError?.(msg);
                }
            }
        };

        void initShaka();

        return () => {
            cancelled = true;
            if (networkingEngine && requestFilter) {
                try {
                    networkingEngine.unregisterRequestFilter?.(requestFilter);
                } catch {
                    // Ignore if NetworkingEngine is already torn down
                }
            }
            if (playerInstance) {
                void playerInstance.destroy().catch(() => {});
            }
        };
    }, [target, unsupportedDrm, onPlaybackError]);

    return (
        <div
            data-testid="shaka-clearkey-player"
            className="sv-video-stage relative w-full h-full flex flex-col bg-black select-none"
        >
            <header
                className="sv-no-drag flex items-center justify-between px-4 py-2 border-b border-white/10"
                style={{
                    backgroundColor: 'var(--pc-surface)',
                    color: 'var(--pc-text)',
                }}
            >
                <div className="flex items-center gap-2 min-w-0">
                    <span className="text-[length:var(--app-text-sm)] font-semibold truncate">
                        {target.title}
                    </span>
                    {target.drm?.supported ? (
                        <span className="px-2 py-0.5 rounded-[var(--app-radius-xs)] bg-white/10 text-[length:var(--app-text-2xs)] font-medium">
                            {t('PLAYBACK_DIAGNOSTICS.CLEARKEY_ACTIVE')}
                        </span>
                    ) : null}
                </div>
                <Button
                    variant="ghost"
                    size="icon"
                    aria-label={t('CLOSE')}
                    onClick={onClose}
                >
                    <X className="w-4 h-4" />
                </Button>
            </header>

            <div className="relative flex-1 min-h-0 flex items-center justify-center bg-black">
                {unsupportedDrm ? (
                    <StateView
                        kind="error"
                        icon={<ShieldAlert className="w-6 h-6" />}
                        title={t('PLAYBACK_DIAGNOSTICS.UNSUPPORTED_DRM_TITLE')}
                        description={t(
                            'PLAYBACK_DIAGNOSTICS.UNSUPPORTED_DRM_DESCRIPTION',
                            { licenseType: target.drm?.licenseType ?? 'Unknown' }
                        )}
                        primaryAction={{
                            label: t('CLOSE'),
                            onClick: onClose,
                        }}
                    />
                ) : (
                    <>
                        <video
                            ref={videoRef}
                            controls
                            autoPlay
                            playsInline
                            onTimeUpdate={(e) => {
                                const el = e.currentTarget;
                                onTimeUpdate?.(
                                    el.currentTime,
                                    Number.isFinite(el.duration)
                                        ? el.duration
                                        : undefined
                                );
                            }}
                            onEnded={onEnded}
                            className="w-full h-full object-contain bg-black"
                        />
                        {loading ? (
                            <div className="absolute inset-0 flex items-center justify-center pointer-events-none">
                                <span className="px-3 py-1.5 rounded bg-black/75 text-white text-[length:var(--app-text-sm)]">
                                    {t('EMBEDDED_MPV.PLAYER.LOADING_STREAM')}
                                </span>
                            </div>
                        ) : null}
                        {error ? (
                            <div className="absolute px-4 py-3 rounded-[var(--app-radius-lg)] bg-black/85 border border-white/15 text-[var(--pc-danger)] text-[length:var(--app-text-sm)] max-w-md text-center">
                                {error}
                            </div>
                        ) : null}
                    </>
                )}
            </div>
        </div>
    );
}
