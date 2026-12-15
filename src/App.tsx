import { useEffect, useRef, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
    AppRouteView,
    WorkspaceShell,
    applyStartupWindowMode,
} from './features/shell';
import {
    consumePendingOpenFile,
    importM3uFile,
    mpvCommand,
    onAppOpenFile,
    onDbOperationProgress,
    onDownloadProgress,
    onDvrStatus,
    onMpvSnapshot,
    onRemoteCommand,
} from './ipc/tauriBridge';
import {
    useDownloadsStore,
    useDvrStore,
    useNavigationStore,
    useParentalStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
    useUpdaterStore,
    type WorkspaceRoute,
} from './state';
import type { RemoteCommand } from './types';

const LAST_ROUTE_STORAGE_KEY = 'streamvault:last-route';

const VALID_ROUTES = new Set<WorkspaceRoute>([
    'dashboard',
    'sources',
    'live',
    'movies',
    'series',
    'epg',
    'discover',
    'multiview',
    'favorites',
    'recent',
    'search',
    'downloads',
    'dvr',
    'settings',
]);

function isWorkspaceRoute(value: string | null): value is WorkspaceRoute {
    return value !== null && VALID_ROUTES.has(value as WorkspaceRoute);
}

function handleRemoteCommand(command: RemoteCommand): void {
    const player = usePlayerStore.getState();
    if (player.activeSessionId && player.snapshot) {
        if (command.type === 'volume-up') {
            const nextVol = Math.min(100, player.snapshot.volume + 5);
            void mpvCommand(player.activeSessionId, {
                type: 'set-volume',
                volume: nextVol,
            }).catch(() => {});
        } else if (command.type === 'volume-down') {
            const nextVol = Math.max(0, player.snapshot.volume - 5);
            void mpvCommand(player.activeSessionId, {
                type: 'set-volume',
                volume: nextVol,
            }).catch(() => {});
        } else if (command.type === 'volume-toggle-mute') {
            void mpvCommand(player.activeSessionId, {
                type: 'set-muted',
                muted: !player.snapshot.muted,
            }).catch(() => {});
        }
    }
    if (typeof window !== 'undefined') {
        window.dispatchEvent(
            new CustomEvent<RemoteCommand>('sv:remote-command', {
                detail: command,
            })
        );
    }
}

export interface AppProps {
    renderRouteView?: (route: WorkspaceRoute) => ReactNode;
}

export function App({ renderRouteView }: AppProps) {
    const { t } = useTranslation();
    const tRef = useRef(t);
    tRef.current = t;
    const currentRoute = useNavigationStore((s) => s.current.route);
    const startupHydratedRef = useRef(false);

    useEffect(() => {
        if (!startupHydratedRef.current) {
            return;
        }
        try {
            window.localStorage.setItem(LAST_ROUTE_STORAGE_KEY, currentRoute);
        } catch {
            // Ignore storage failures
        }
    }, [currentRoute]);

    useEffect(() => {
        let disposed = false;

        const openM3uPath = async (filePath: string) => {
            if (!filePath || disposed) {
                return;
            }
            try {
                const playlist = await importM3uFile({ filePath });
                if (disposed) {
                    return;
                }
                const sources = useSourcesStore.getState();
                sources.upsertPlaylistLocal(playlist);
                sources.setActivePlaylist(playlist._id);
                useNavigationStore.getState().navigate('live');
                useToastStore.getState().pushToast({
                    message:
                        playlist.title ||
                        tRef.current('HOME.PLAYLISTS.UNTITLED_PLAYLIST'),
                    variant: 'success',
                });
            } catch (err) {
                if (!disposed) {
                    useToastStore.getState().pushToast({
                        message:
                            err instanceof Error ? err.message : String(err),
                        variant: 'danger',
                    });
                }
            }
        };

        const bootstrap = async () => {
            const [loadedSettings] = await Promise.all([
                useSettingsStore.getState().loadSettings(),
                useSourcesStore.getState().loadPlaylists(),
                useParentalStore.getState().refreshStatus(),
                useDownloadsStore.getState().loadDownloads(),
                useDvrStore.getState().loadRecordings(),
            ]);

            if (disposed) {
                return;
            }

            void applyStartupWindowMode(loadedSettings.startupWindowMode);

            if (loadedSettings.startupBehavior === 'restore-last-view') {
                try {
                    const savedRoute = window.localStorage.getItem(
                        LAST_ROUTE_STORAGE_KEY
                    );
                    if (isWorkspaceRoute(savedRoute)) {
                        const target =
                            !loadedSettings.showDashboard &&
                            savedRoute === 'dashboard'
                                ? 'sources'
                                : savedRoute;
                        useNavigationStore.getState().navigate(target);
                    }
                } catch {
                    // Ignore storage failures
                }
            } else if (!loadedSettings.showDashboard) {
                const activeRoute = useNavigationStore.getState().current.route;
                if (activeRoute === 'dashboard') {
                    useNavigationStore.getState().navigate('sources');
                }
            }

            startupHydratedRef.current = true;

            void useUpdaterStore.getState().initAppVersion();
            void useUpdaterStore.getState().checkForUpdates({
                silent: true,
                notifyAvailable: (version) => {
                    useToastStore.getState().pushToast({
                        message: tRef.current('ABOUT.UPDATE_AVAILABLE', {
                            version,
                        }),
                        variant: 'info',
                    });
                },
            });

            try {
                const pendingPath = await consumePendingOpenFile();
                if (pendingPath) {
                    await openM3uPath(pendingPath);
                }
            } catch {
                // Ignore if running without Tauri backend
            }
        };

        void bootstrap();

        const unlisteners: Array<() => void> = [];
        const registerListeners = async () => {
            const fns = await Promise.all([
                onMpvSnapshot((snapshot) => {
                    usePlayerStore.getState().updateSnapshot(snapshot);
                }),
                onDbOperationProgress((evt) => {
                    const sources = useSourcesStore.getState();
                    if (
                        evt.phase === 'completed' ||
                        evt.phase === 'canceled' ||
                        evt.phase === 'failed'
                    ) {
                        sources.clearOperationProgress(evt.operationId);
                    } else {
                        sources.setOperationProgress(evt);
                    }
                }),
                onDownloadProgress((evt) => {
                    useDownloadsStore.getState().applyProgressEvent(evt);
                }),
                onDvrStatus((evt) => {
                    useDvrStore.getState().applyStatusEvent(evt);
                    if (evt.status === 'failed') {
                        useToastStore.getState().pushToast({
                            message:
                                evt.errorMessage ||
                                tRef.current('RECORDINGS.STATUS.FAILED'),
                            variant: 'danger',
                        });
                    }
                }),
                onRemoteCommand((cmd) => {
                    handleRemoteCommand(cmd);
                }),
                onAppOpenFile((filePath) => {
                    void openM3uPath(filePath);
                }),
            ]);
            if (disposed) {
                for (const unlisten of fns) {
                    unlisten();
                }
            } else {
                unlisteners.push(...fns);
            }
        };

        void registerListeners();

        return () => {
            disposed = true;
            for (const unlisten of unlisteners) {
                unlisten();
            }
        };
    }, []);

    return (
        <WorkspaceShell>
            {renderRouteView ? (
                renderRouteView(currentRoute)
            ) : (
                <AppRouteView route={currentRoute} />
            )}
        </WorkspaceShell>
    );
}

export default App;
