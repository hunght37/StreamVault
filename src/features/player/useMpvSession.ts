import { useEffect, useRef, useState, type RefObject } from 'react';
import {
    mpvCreateHwndSession,
    mpvCreateWglSession,
    mpvDisposeSession,
    mpvLoadStream,
    mpvSetBounds,
} from '../../ipc/tauriBridge';
import { useNavigationStore, usePlayerStore, useSettingsStore } from '../../state';
import type { PlaybackTarget } from '../../types';
import { buildLoadStreamRequest, measureElementBounds } from './playerHelpers';

export interface UseMpvSessionOptions {
    mode: 'native-hwnd' | 'wgl-offscreen';
    viewportRef: RefObject<HTMLDivElement | null>;
    target: PlaybackTarget;
    multiviewSlot?: number;
    forcedMuted?: boolean;
    onSessionReady?: (sessionId: string) => void;
    onSessionDispose?: (sessionId: string) => void;
}

export function useMpvSession({
    mode,
    viewportRef,
    target,
    multiviewSlot,
    forcedMuted,
    onSessionReady,
    onSessionDispose,
}: UseMpvSessionOptions) {
    const settings = useSettingsStore((s) => s.settings);
    const setActiveSession = usePlayerStore((s) => s.setActiveSession);
    const clearSession = usePlayerStore((s) => s.clearSession);
    const contextPanelOpen = useNavigationStore((s) => s.contextPanelOpen);

    const sessionIdRef = useRef<string | null>(null);
    const [sessionId, setSessionId] = useState<string | null>(null);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        const el = viewportRef.current;
        if (!el) return;
        let disposed = false;

        const init = async () => {
            const bounds = measureElementBounds(el);
            const config = {
                title: target.title,
                initialVolume: forcedMuted ? 0 : 100,
                autoReconnect: settings.embeddedMpvAutoReconnect,
                extraOptions: settings.embeddedMpvExtraOptions,
                trustedInsecureTlsHosts: settings.trustedInsecureTlsHosts,
            };
            try {
                const snap =
                    mode === 'native-hwnd'
                        ? await mpvCreateHwndSession({
                              cssBounds: bounds.cssBounds,
                              zoomFactor: bounds.zoomFactor,
                              displayScaleFactor: bounds.displayScaleFactor,
                              config,
                          })
                        : await mpvCreateWglSession({
                              cssBounds: bounds.cssBounds,
                              zoomFactor: bounds.zoomFactor,
                              displayScaleFactor: bounds.displayScaleFactor,
                              multiviewSlot,
                              config,
                          });
                if (disposed) {
                    void mpvDisposeSession(snap.sessionId).catch(() => {});
                    return;
                }
                sessionIdRef.current = snap.sessionId;
                setSessionId(snap.sessionId);
                if (multiviewSlot === undefined) {
                    setActiveSession(mode, snap.sessionId, snap);
                }
                onSessionReady?.(snap.sessionId);
                setError(null);
            } catch (err) {
                if (!disposed) {
                    setError(err instanceof Error ? err.message : String(err));
                }
            }
        };

        void init();

        return () => {
            disposed = true;
            const sid = sessionIdRef.current;
            sessionIdRef.current = null;
            setSessionId(null);
            if (multiviewSlot === undefined) {
                clearSession();
            }
            if (sid) {
                onSessionDispose?.(sid);
                void mpvDisposeSession(sid).catch(() => {});
            }
        };
    }, [
        mode,
        viewportRef,
        multiviewSlot,
        clearSession,
        setActiveSession,
        settings.embeddedMpvAutoReconnect,
        settings.embeddedMpvExtraOptions,
        settings.trustedInsecureTlsHosts,
    ]);

    useEffect(() => {
        if (!sessionId) return;
        setError(null);
        void mpvLoadStream(
            sessionId,
            buildLoadStreamRequest(target, settings.trustedInsecureTlsHosts)
        ).catch((err) => {
            setError(err instanceof Error ? err.message : String(err));
        });
    }, [sessionId, target, settings.trustedInsecureTlsHosts]);

    useEffect(() => {
        const el = viewportRef.current;
        if (!el || !sessionId) return;
        const syncBounds = () => {
            const bounds = measureElementBounds(el);
            void mpvSetBounds({
                sessionId,
                cssBounds: bounds.cssBounds,
                zoomFactor: bounds.zoomFactor,
                displayScaleFactor: bounds.displayScaleFactor,
            }).catch(() => {});
        };
        syncBounds();
        let observer: ResizeObserver | null = null;
        if (typeof ResizeObserver !== 'undefined') {
            observer = new ResizeObserver(() => syncBounds());
            observer.observe(el);
        }
        window.addEventListener('resize', syncBounds);
        return () => {
            observer?.disconnect();
            window.removeEventListener('resize', syncBounds);
        };
    }, [viewportRef, sessionId]);

    useEffect(() => {
        const el = viewportRef.current;
        if (!el || !sessionId) return;
        const raf =
            typeof requestAnimationFrame === 'function'
                ? requestAnimationFrame(() => {
                      const bounds = measureElementBounds(el);
                      void mpvSetBounds({
                          sessionId,
                          cssBounds: bounds.cssBounds,
                          zoomFactor: bounds.zoomFactor,
                          displayScaleFactor: bounds.displayScaleFactor,
                      }).catch(() => {});
                  })
                : null;
        return () => {
            if (raf !== null && typeof cancelAnimationFrame === 'function') {
                cancelAnimationFrame(raf);
            }
        };
    }, [viewportRef, sessionId, contextPanelOpen]);

    return { sessionId, error, reload: () => {
        if (!sessionId) return;
        void mpvLoadStream(
            sessionId,
            buildLoadStreamRequest(target, settings.trustedInsecureTlsHosts)
        ).catch(() => {});
    } };
}
