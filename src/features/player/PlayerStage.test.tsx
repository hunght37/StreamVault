import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setI18nLanguage } from '../../i18n';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import {
    DEFAULT_SETTINGS,
    useDvrStore,
    useNavigationStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { MpvSessionSnapshot, PlaybackTarget, Playlist, RecordingItem } from '../../types';
import { AppRouteView } from '../shell/AppRouteView';
import { FullscreenChannelDrawer } from './FullscreenChannelDrawer';
import { MultiviewManager } from './MultiviewManager';
import { NativeHwndDock } from './NativeHwndDock';
import { PlayerStage } from './PlayerStage';
import { resolvePlaybackEngine } from './resolvePlaybackEngine';

class MockResizeObserver {
    static instances: MockResizeObserver[] = [];
    private callback: ResizeObserverCallback;
    constructor(cb: ResizeObserverCallback) {
        this.callback = cb;
        MockResizeObserver.instances.push(this);
    }
    observe() {}
    unobserve() {}
    disconnect() {}
    trigger() {
        this.callback([], this as unknown as ResizeObserver);
    }
}

function makeSnapshot(sessionId: string): MpvSessionSnapshot {
    return {
        sessionId,
        title: 'Synthetic Stream',
        streamUrl: 'http://127.0.0.1:4100/live/test.ts',
        status: 'playing',
        positionSeconds: 12,
        durationSeconds: 120,
        volume: 100,
        muted: false,
        audioTracks: [],
        subtitleTracks: [],
        chapters: [],
        playbackSpeed: 1,
        aspectOverride: 'no',
        deinterlace: false,
        pictureAdjustments: {
            brightness: 0,
            contrast: 0,
            saturation: 0,
            gamma: 0,
            hue: 0,
        },
    };
}

describe('PlayerStage & Hybrid Routing', () => {
    beforeEach(async () => {
        MockResizeObserver.instances = [];
        vi.stubGlobal('ResizeObserver', MockResizeObserver);
        vi.stubGlobal('requestAnimationFrame', () => 1);
        vi.stubGlobal('cancelAnimationFrame', () => {});
        vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
        await setI18nLanguage('en');

        useSettingsStore.setState({
            settings: { ...DEFAULT_SETTINGS },
            loaded: true,
        });
        useNavigationStore.setState({
            current: { route: 'dashboard' },
            history: [],
            contextPanelOpen: true,
            commandPaletteOpen: false,
            shortcutsDialogOpen: false,
            searchQuery: '',
        });
        useSourcesStore.setState({
            playlists: [],
            activePlaylistId: null,
            loading: false,
            error: null,
            operationProgress: {},
        });
        useDvrStore.setState({
            recordings: [],
            loading: false,
            error: null,
        });
        useToastStore.setState({ toasts: [] });
        usePlayerStore.setState({
            activeEngine: null,
            activeSessionId: null,
            snapshot: null,
            externalSession: null,
            hwndHiddenCount: 0,
            multiviewSlots: [],
            activeAudioSlot: null,
            playbackTarget: null,
            nextTarget: null,
            playerOpen: false,
            isFullscreen: false,
        } as never);
    });

    afterEach(() => {
        vi.restoreAllMocks();
        setTauriInvokeDriver(null);
    });

    it('routes ClearKey -> shaka-web, Multiview/frameCopy -> wgl-offscreen, and default -> native-hwnd', () => {
        const baseTarget: PlaybackTarget = {
            streamUrl: 'http://127.0.0.1:4100/movie/demo.mp4',
            title: 'Demo Movie',
        };
        const clearKeyTarget: PlaybackTarget = {
            streamUrl: 'http://127.0.0.1:4100/dash/manifest.mpd',
            title: 'Encrypted Demo',
            drm: {
                licenseType: 'clearkey',
                supported: true,
                clearKeys: {
                    '00112233445566778899aabbccddeeff':
                        'ffeeddccbbaa99887766554433221100',
                },
            },
        };

        expect(resolvePlaybackEngine(baseTarget, DEFAULT_SETTINGS, false)).toBe(
            'native-hwnd'
        );
        expect(resolvePlaybackEngine(clearKeyTarget, DEFAULT_SETTINGS, false)).toBe(
            'shaka-web'
        );
        expect(resolvePlaybackEngine(baseTarget, DEFAULT_SETTINGS, true)).toBe(
            'wgl-offscreen'
        );
        expect(
            resolvePlaybackEngine(
                baseTarget,
                { ...DEFAULT_SETTINGS, embeddedMpvFrameCopy: true },
                false
            )
        ).toBe('wgl-offscreen');
        expect(
            resolvePlaybackEngine(
                baseTarget,
                {
                    ...DEFAULT_SETTINGS,
                    player: 'mpv',
                    mpvPlayerPath: 'C:\\Tools\\mpv.exe',
                },
                false
            )
        ).toBe('external');
        expect(
            resolvePlaybackEngine(
                baseTarget,
                { ...DEFAULT_SETTINGS, player: 'mpv', mpvPlayerPath: '' },
                false
            )
        ).toBe('native-hwnd');
    });

    it('manages NativeHwndDock session create, ResizeObserver bounds sync, and dispose', async () => {
        const createSpy = vi.fn();
        const loadSpy = vi.fn();
        const boundsSpy = vi.fn();
        const disposeSpy = vi.fn();

        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                if (cmd === 'mpv_create_hwnd_session') {
                    createSpy(args);
                    return makeSnapshot('hwnd-1') as T;
                }
                if (cmd === 'mpv_load_stream') {
                    loadSpy(args);
                    return undefined as T;
                }
                if (cmd === 'mpv_set_bounds') {
                    boundsSpy(args);
                    return null as T;
                }
                if (cmd === 'mpv_dispose_session') {
                    disposeSpy(args);
                    return undefined as T;
                }
                return null as T;
            },
        });

        const target: PlaybackTarget = {
            streamUrl: 'http://127.0.0.1:4100/live/ch1.ts',
            title: 'Channel One',
            isLive: true,
        };

        const { unmount } = render(
            <NativeHwndDock
                target={target}
                snapshot={makeSnapshot('hwnd-1')}
                isFullscreen={false}
                onToggleFullscreen={() => {}}
                onClose={() => {}}
            />
        );

        await waitFor(() => {
            expect(createSpy).toHaveBeenCalledTimes(1);
            expect(loadSpy).toHaveBeenCalledTimes(1);
            expect(boundsSpy).toHaveBeenCalled();
        });

        // Fixed bottom control bar must sit outside the NativeHwnd viewport
        const viewport = screen.getByTestId('native-hwnd-viewport');
        const controls = screen.getByTestId('native-hwnd-controls');
        expect(viewport.contains(controls)).toBe(false);

        const initialBoundsCount = boundsSpy.mock.calls.length;
        act(() => {
            for (const inst of MockResizeObserver.instances) {
                inst.trigger();
            }
        });

        await waitFor(() => {
            expect(boundsSpy.mock.calls.length).toBeGreaterThan(initialBoundsCount);
        });

        unmount();
        await waitFor(() => {
            expect(disposeSpy).toHaveBeenCalledWith({ sessionId: 'hwnd-1' });
        });
    });

    it('enforces single unmuted audio slot across 4-slot MultiviewManager', async () => {
        let wglSeq = 0;
        const audioSlotCalls: Array<number | undefined> = [];

        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                if (cmd === 'mpv_create_wgl_session') {
                    wglSeq += 1;
                    return makeSnapshot(`wgl-${wglSeq}`) as T;
                }
                if (cmd === 'mpv_load_stream' || cmd === 'mpv_set_bounds' || cmd === 'mpv_command' || cmd === 'mpv_dispose_session') {
                    return makeSnapshot('wgl-1') as T;
                }
                if (cmd === 'mpv_get_frame') {
                    return new Uint8Array(0) as T;
                }
                if (cmd === 'mpv_multiview_set_audio_slot') {
                    audioSlotCalls.push(args?.slot as number | undefined);
                    return undefined as T;
                }
                return null as T;
            },
        });

        const initialSlots = [1, 2, 3, 4].map((slot) => ({
            slot,
            target: {
                streamUrl: `http://127.0.0.1:4100/live/slot-${slot}.ts`,
                title: `Feed ${slot}`,
                isLive: true,
            },
        }));

        render(<MultiviewManager initialSlots={initialSlots} initialLayout="grid-2x2" />);

        await waitFor(() => {
            expect(screen.getByTestId('multiview-slot-1')).toHaveAttribute(
                'data-audio-active',
                'true'
            );
        });

        const activeSlots = () =>
            [1, 2, 3, 4].filter(
                (n) =>
                    screen
                        .getByTestId(`multiview-slot-${n}`)
                        .getAttribute('data-audio-active') === 'true'
            );

        expect(activeSlots()).toEqual([1]);

        // Unmute slot 3 -> must mute slot 1 and make slot 3 the sole audio owner
        const slot3 = screen.getByTestId('multiview-slot-3');
        const unmuteBtn = slot3.querySelector('button[aria-label="Unmute"]');
        expect(unmuteBtn).not.toBeNull();
        fireEvent.click(unmuteBtn!);

        await waitFor(() => {
            expect(activeSlots()).toEqual([3]);
            expect(audioSlotCalls).toContain(3);
        });
    });

    it('renders docked PlayerStage inline inside LiveLayout until Fullscreen, and wires Back / Overview navigation', async () => {
        vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(900);
        vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(600);

        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string) => {
                if (cmd === 'mpv_create_hwnd_session') {
                    return makeSnapshot('hwnd-dock') as T;
                }
                if (cmd === 'get_now_playing_batch') {
                    return [] as T;
                }
                return undefined as T;
            },
        });

        const m3uPlaylist: Playlist = {
            _id: 'pl-m3u',
            title: 'Live Pack',
            type: 'm3u-url',
            importDate: '2026-01-01T00:00:00Z',
            lastUsage: '2026-01-01T00:00:00Z',
            count: 2,
            autoRefresh: false,
            items: [
                {
                    id: 'ch-1',
                    name: 'Channel One',
                    url: 'http://127.0.0.1:4100/live/ch1.m3u8',
                    group: { title: 'News' },
                    tvg: { id: 'ch1', name: 'Channel One', logo: '' },
                },
                {
                    id: 'ch-2',
                    name: 'Channel Two',
                    url: 'http://127.0.0.1:4100/live/ch2.m3u8',
                    group: { title: 'Sports' },
                    tvg: { id: 'ch2', name: 'Channel Two', logo: '' },
                },
            ],
        };

        useSourcesStore.setState({
            playlists: [m3uPlaylist],
            activePlaylistId: 'pl-m3u',
        });
        useNavigationStore.getState().navigate('live');

        render(<AppRouteView route="live" />);

        const chButton = await screen.findByText('Channel One');
        fireEvent.click(chButton);

        const stage = await screen.findByTestId('player-stage');
        expect(stage.className).not.toContain('fixed');
        expect(stage).toHaveAttribute('data-fullscreen', 'false');

        // Enter fullscreen -> switches to fixed inset-0 overlay
        fireEvent.click(screen.getByRole('button', { name: 'Enter fullscreen' }));
        expect(stage.className).toContain('fixed');
        expect(stage).toHaveAttribute('data-fullscreen', 'true');

        // Back button exits fullscreen back to docked mode first
        fireEvent.click(screen.getByRole('button', { name: 'Back' }));
        expect(stage.className).not.toContain('fixed');
        expect(stage).toHaveAttribute('data-fullscreen', 'false');

        // Back to overview closes playback and navigates to dashboard
        fireEvent.click(screen.getByRole('button', { name: 'Back to overview' }));
        expect(useNavigationStore.getState().current.route).toBe('dashboard');
        expect(usePlayerStore.getState().playerOpen).toBe(false);
    });

    it('closes non-Live overlay PlayerStage and goes back when Back is clicked on movies route', async () => {
        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string) => {
                if (cmd === 'mpv_create_hwnd_session') {
                    return makeSnapshot('hwnd-vod') as T;
                }
                return undefined as T;
            },
        });

        useNavigationStore.getState().navigate('movies');
        usePlayerStore.getState().requestPlayback({
            streamUrl: 'http://127.0.0.1:4100/vod/movie.mp4',
            title: 'Movie One',
            isLive: false,
            contentType: 'vod',
        });

        render(<AppRouteView route="movies" />);

        const stage = await screen.findByTestId('player-stage');
        expect(stage.className).toContain('fixed');

        fireEvent.click(screen.getByRole('button', { name: 'Back' }));
        expect(usePlayerStore.getState().playerOpen).toBe(false);
        expect(useNavigationStore.getState().current.route).toBe('dashboard');
    });

    it('triggers dvr_start_manual and dvr_stop from PlayerStage Record button (NativeHwnd & ShakaClearKeyPlayer)', async () => {
        const calls: Array<{ cmd: string; args?: Record<string, unknown> }> = [];
        const startedRecording: RecordingItem = {
            id: 77,
            status: 'recording',
            recorderKind: 'dvr-manual',
            fileSizeBytes: 0,
            channelName: 'Channel Record',
            streamUrl: 'http://127.0.0.1:4100/live/rec.ts',
            createdAt: '2026-01-01T00:00:00Z',
            updatedAt: '2026-01-01T00:00:00Z',
        };

        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                calls.push({ cmd, args });
                if (cmd === 'mpv_create_hwnd_session') {
                    return makeSnapshot('hwnd-rec') as T;
                }
                if (cmd === 'dvr_start_manual') {
                    return startedRecording as T;
                }
                return undefined as T;
            },
        });

        usePlayerStore.getState().requestPlayback({
            streamUrl: 'http://127.0.0.1:4100/live/rec.ts',
            title: 'Channel Record',
            isLive: true,
            contentType: 'live',
        });

        const { unmount } = render(<PlayerStage />);

        const recBtn = await screen.findByRole('button', { name: 'Record' });
        fireEvent.click(recBtn);

        await waitFor(() => {
            expect(calls.some((c) => c.cmd === 'dvr_start_manual')).toBe(true);
        });

        const stopBtn = await screen.findByRole('button', {
            name: 'Stop recording',
        });
        expect(stopBtn).toHaveAttribute('aria-pressed', 'true');
        fireEvent.click(stopBtn);

        await waitFor(() => {
            expect(calls).toContainEqual({
                cmd: 'dvr_stop',
                args: { recordingId: 77 },
            });
        });
        unmount();

        // Now verify ShakaClearKeyPlayer header has Fullscreen, Back, Back to overview, and Record
        useDvrStore.setState({ recordings: [] });
        usePlayerStore.getState().requestPlayback({
            streamUrl: 'http://127.0.0.1:4100/dash/live.mpd',
            title: 'ClearKey Live',
            isLive: true,
            drm: {
                licenseType: 'clearkey',
                supported: true,
                clearKeys: { '001122': 'ffeedd' },
            },
        });

        render(<PlayerStage />);

        const shakaStage = await screen.findByTestId('player-stage');
        fireEvent.click(screen.getByRole('button', { name: 'Enter fullscreen' }));
        expect(shakaStage).toHaveAttribute('data-fullscreen', 'true');
        fireEvent.click(screen.getByRole('button', { name: 'Back' }));
        expect(shakaStage).toHaveAttribute('data-fullscreen', 'false');

        fireEvent.click(screen.getByRole('button', { name: 'Record' }));
        await waitFor(() => {
            expect(
                calls.filter((c) => c.cmd === 'dvr_start_manual').length
            ).toBe(2);
        });
    });

    it('FullscreenChannelDrawer loads M3U channels, hides NativeHwnd, and selects channel', async () => {
        const calls: Array<{ cmd: string; args?: Record<string, unknown> }> = [];
        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                calls.push({ cmd, args });
                return undefined as T;
            },
        });

        const m3uPlaylist: Playlist = {
            _id: 'pl-drawer-m3u',
            title: 'Drawer M3U',
            type: 'm3u-url',
            importDate: '2026-01-01T00:00:00Z',
            lastUsage: '2026-01-01T00:00:00Z',
            count: 2,
            autoRefresh: false,
            items: [
                {
                    id: 'm3u-1',
                    name: 'Aurora News',
                    url: 'http://127.0.0.1:4100/live/aurora.m3u8',
                    group: { title: 'News' },
                    tvg: { id: 'aurora', name: 'Aurora News', logo: '' },
                },
                {
                    id: 'm3u-2',
                    name: 'Bosphorus TV',
                    url: 'http://127.0.0.1:4100/live/bosphorus.m3u8',
                    group: { title: 'Docs' },
                    tvg: { id: 'bosp', name: 'Bosphorus TV', logo: '' },
                },
            ],
        };

        useSourcesStore.setState({
            playlists: [m3uPlaylist],
            activePlaylistId: 'pl-drawer-m3u',
        });
        usePlayerStore.getState().setActiveSession('native-hwnd', 'hwnd-drawer');

        const onClose = vi.fn();
        const onSelectChannel = vi.fn();

        const { unmount } = render(
            <FullscreenChannelDrawer
                open={true}
                playlistId="pl-drawer-m3u"
                onClose={onClose}
                onSelectChannel={onSelectChannel}
            />
        );

        await waitFor(() => {
            expect(calls).toContainEqual({
                cmd: 'mpv_set_hidden',
                args: { sessionId: 'hwnd-drawer', hidden: true },
            });
        });

        expect(await screen.findByText('Aurora News')).toBeInTheDocument();
        expect(screen.getByText('Bosphorus TV')).toBeInTheDocument();

        fireEvent.click(screen.getByText('Bosphorus TV'));
        expect(onSelectChannel).toHaveBeenCalledWith(
            expect.objectContaining({
                name: 'Bosphorus TV',
                streamUrl: 'http://127.0.0.1:4100/live/bosphorus.m3u8',
                sourceType: 'm3u',
            })
        );
        expect(onClose).toHaveBeenCalled();

        unmount();
        await waitFor(() => {
            expect(calls).toContainEqual({
                cmd: 'mpv_set_hidden',
                args: { sessionId: 'hwnd-drawer', hidden: false },
            });
        });
    });

    it('offsets overlay PlayerStage and FullscreenChannelDrawer below titlebar when windowed and goes full inset when fullscreen', () => {
        usePlayerStore.setState({
            playerOpen: true,
            isFullscreen: false,
            playbackTarget: {
                streamUrl: 'http://127.0.0.1:4100/live/ch1.ts',
                title: 'Overlay Channel',
                isLive: true,
            },
        });
        setTauriInvokeDriver({ invoke: (async () => makeSnapshot('hwnd-z')) as never });

        const { rerender } = render(<PlayerStage docked={false} />);
        expect(screen.getByTestId('player-stage').className).toContain('top-9');

        const { rerender: rerenderDrawer } = render(
            <FullscreenChannelDrawer
                open={true}
                onClose={() => {}}
                onSelectChannel={() => {}}
            />
        );
        expect(screen.getByRole('dialog').className).toContain('top-9');

        act(() => {
            usePlayerStore.getState().setFullscreen(true);
        });
        rerender(<PlayerStage docked={false} />);
        expect(screen.getByTestId('player-stage').className).toContain('inset-0');
        rerenderDrawer(
            <FullscreenChannelDrawer
                open={true}
                onClose={() => {}}
                onSelectChannel={() => {}}
            />
        );
        expect(screen.getByRole('dialog').className).toContain('top-0');
    });
});
