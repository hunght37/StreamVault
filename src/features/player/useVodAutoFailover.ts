import { useCallback, useEffect, useRef } from 'react';
import {
    getPlaylist,
    getVodAlternatives,
    stalkerCreateLink,
    xtreamGetVodInfo,
} from '../../ipc/tauriBridge';
import { useSourcesStore } from '../../state';
import type { MpvSessionSnapshot, PlaybackTarget, Playlist } from '../../types';
import { buildPlaylistHeaders, buildXtreamVodUrl } from '../vod/vodHelpers';

interface ToastFn {
    (toast: { message: string; variant?: 'info' | 'success' | 'warning' | 'danger' }): void;
}

function buildTriedKey(playlistId?: string, contentId?: number, streamUrl?: string): string {
    return `${playlistId ?? ''}:${contentId ?? streamUrl ?? ''}`;
}

export async function resolveAlternativeVodUrl(
    playlist: Playlist | null,
    alt: {
        playlistId: string;
        contentId: number;
        xtreamId: number;
        streamUrl?: string;
    }
): Promise<{ url: string; headers?: Record<string, string> } | null> {
    const headers = buildPlaylistHeaders(playlist);
    const direct = alt.streamUrl?.trim();
    if (direct && /^https?:\/\//iu.test(direct)) {
        return { url: direct, headers };
    }
    if (playlist?.type === 'xtream') {
        let ext = 'mp4';
        try {
            const info = await xtreamGetVodInfo(playlist._id, alt.xtreamId);
            const movieData = info?.movie_data as Record<string, unknown> | undefined;
            if (typeof movieData?.container_extension === 'string' && movieData.container_extension.trim()) {
                ext = movieData.container_extension.trim();
            }
        } catch {
            // Fall back to mp4 extension when vod_info is unavailable
        }
        return {
            url: buildXtreamVodUrl(playlist, alt.xtreamId, ext),
            headers,
        };
    }
    if (playlist?.type === 'stalker') {
        const resolved = await stalkerCreateLink({
            playlistId: playlist._id,
            mediaType: 'vod',
            cmd: direct || String(alt.xtreamId),
        });
        return {
            url: resolved.streamUrl,
            headers: { ...headers, ...resolved.headers },
        };
    }
    return null;
}

export function useVodAutoFailover(options: {
    enabled: boolean;
    playbackTarget: PlaybackTarget | null;
    snapshot: MpvSessionSnapshot | null;
    requestPlayback: (target: PlaybackTarget) => void;
    pushToast: ToastFn;
}) {
    const { enabled, playbackTarget, snapshot, requestPlayback, pushToast } = options;
    const triedRef = useRef<Set<string>>(new Set());
    const lastFailoverUrlRef = useRef<string | null>(null);
    const inFlightRef = useRef(false);

    useEffect(() => {
        if (!playbackTarget) {
            triedRef.current.clear();
            lastFailoverUrlRef.current = null;
            return;
        }
        if (playbackTarget.streamUrl !== lastFailoverUrlRef.current) {
            triedRef.current = new Set([
                buildTriedKey(
                    playbackTarget.playlistId,
                    playbackTarget.contentId,
                    playbackTarget.streamUrl
                ),
            ]);
            lastFailoverUrlRef.current = null;
        }
    }, [playbackTarget]);

    const attemptFailover = useCallback(async () => {
        if (
            !enabled ||
            !playbackTarget ||
            playbackTarget.contentType !== 'vod' ||
            inFlightRef.current
        ) {
            return;
        }
        inFlightRef.current = true;
        triedRef.current.add(
            buildTriedKey(
                playbackTarget.playlistId,
                playbackTarget.contentId,
                playbackTarget.streamUrl
            )
        );
        try {
            const alternatives = await getVodAlternatives({
                title: playbackTarget.title,
                excludePlaylistId: playbackTarget.playlistId,
            });
            const playlists = useSourcesStore.getState().playlists;
            for (const alt of alternatives) {
                const key = buildTriedKey(alt.playlistId, alt.contentId);
                if (triedRef.current.has(key)) {
                    continue;
                }
                triedRef.current.add(key);
                const pl =
                    playlists.find((p) => p._id === alt.playlistId) ??
                    (await getPlaylist(alt.playlistId).catch(() => null));
                const resolved = await resolveAlternativeVodUrl(pl, alt).catch(
                    () => null
                );
                if (!resolved?.url) {
                    continue;
                }
                lastFailoverUrlRef.current = resolved.url;
                triedRef.current.add(
                    buildTriedKey(alt.playlistId, alt.contentId, resolved.url)
                );
                pushToast({
                    message: `${alt.playlistTitle || alt.title}`,
                    variant: 'info',
                });
                requestPlayback({
                    ...playbackTarget,
                    streamUrl: resolved.url,
                    headers: resolved.headers,
                    playlistId: alt.playlistId,
                    contentId: alt.contentId,
                    xtreamId: alt.xtreamId,
                    title: alt.title || playbackTarget.title,
                });
                return;
            }
        } catch {
            // Keep original error state if alternative lookup fails
        } finally {
            inFlightRef.current = false;
        }
    }, [enabled, playbackTarget, requestPlayback, pushToast]);

    useEffect(() => {
        if (!enabled || !playbackTarget || playbackTarget.contentType !== 'vod') {
            return;
        }
        if (snapshot?.status === 'error' || Boolean(snapshot?.error)) {
            void attemptFailover();
        }
    }, [
        enabled,
        playbackTarget,
        snapshot?.status,
        snapshot?.error,
        attemptFailover,
    ]);

    return attemptFailover;
}
