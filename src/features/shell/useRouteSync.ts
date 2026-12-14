import { useEffect } from 'react';
import { remoteUpdateStatus } from '../../ipc/tauriBridge';
import type { ContentRow, PlaybackTarget, Playlist, Settings } from '../../types';
import type { WorkspaceRoute } from '../../state';
import {
    resolveContentRowByParam,
    resolveNextEpisodeTarget,
    toRemotePortal,
} from './routeHelpers';

export interface SelectedMedia {
    item: ContentRow;
    playlist: Playlist;
}

export function useRouteSync(params: {
    route: WorkspaceRoute;
    routeParam?: string;
    activePlaylist: Playlist | null;
    playlists: Playlist[];
    playerOpen: boolean;
    playbackTarget: PlaybackTarget | null;
    settings: Settings;
    setNextTarget: (target: PlaybackTarget | null) => void;
    onSelectVod: (media: SelectedMedia) => void;
    onSelectSeries: (media: SelectedMedia) => void;
    onClearActor: () => void;
}): void {
    const {
        route,
        routeParam,
        activePlaylist,
        playlists,
        playerOpen,
        playbackTarget,
        settings,
        setNextTarget,
        onSelectVod,
        onSelectSeries,
        onClearActor,
    } = params;

    useEffect(() => {
        if (route !== 'live') {
            void remoteUpdateStatus({
                portal: toRemotePortal(activePlaylist?.type),
                isLiveView: false,
            }).catch(() => {});
        }
    }, [route, activePlaylist?.type]);

    useEffect(() => {
        if (!routeParam || (route !== 'movies' && route !== 'series')) {
            return;
        }
        if (!activePlaylist) {
            return;
        }
        let cancelled = false;
        const kind = route === 'series' ? 'series' : 'movie';
        void resolveContentRowByParam(activePlaylist._id, kind, routeParam)
            .then((row) => {
                if (cancelled || !row) {
                    return;
                }
                onClearActor();
                if (kind === 'series') {
                    onSelectSeries({ item: row, playlist: activePlaylist });
                } else {
                    onSelectVod({ item: row, playlist: activePlaylist });
                }
            })
            .catch(() => {});
        return () => {
            cancelled = true;
        };
    }, [route, routeParam, activePlaylist, onClearActor, onSelectSeries, onSelectVod]);

    useEffect(() => {
        const upNextEnabled =
            settings.seriesAutoplay ||
            settings.playerUpNextRail ||
            settings.playerUpNextCard;
        if (
            !playerOpen ||
            !playbackTarget ||
            playbackTarget.contentType !== 'episode' ||
            !upNextEnabled ||
            !playbackTarget.playlistId ||
            !playbackTarget.seriesId
        ) {
            return;
        }
        const pl = playlists.find((p) => p._id === playbackTarget.playlistId);
        if (!pl) {
            return;
        }
        let cancelled = false;
        void resolveNextEpisodeTarget(playbackTarget, pl)
            .then((resolved) => {
                if (!cancelled) {
                    setNextTarget(resolved);
                }
            })
            .catch(() => {
                if (!cancelled) {
                    setNextTarget(null);
                }
            });
        return () => {
            cancelled = true;
        };
    }, [
        playerOpen,
        playbackTarget,
        playlists,
        settings.seriesAutoplay,
        settings.playerUpNextRail,
        settings.playerUpNextCard,
        setNextTarget,
    ]);
}
