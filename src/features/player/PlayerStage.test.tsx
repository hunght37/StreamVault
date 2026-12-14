import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import { DEFAULT_SETTINGS, usePlayerStore, useSettingsStore } from '../../state';
import type { MpvSessionSnapshot, PlaybackTarget } from '../../types';
import { MultiviewManager } from './MultiviewManager';
import { NativeHwndDock } from './NativeHwndDock';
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
    beforeEach(() => {
        MockResizeObserver.instances = [];
        vi.stubGlobal('ResizeObserver', MockResizeObserver);
        vi.stubGlobal('requestAnimationFrame', () => 1);
        vi.stubGlobal('cancelAnimationFrame', () => {});
        vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);

        useSettingsStore.setState({
            settings: { ...DEFAULT_SETTINGS },
            loaded: true,
        });
        usePlayerStore.setState({
            activeEngine: null,
            activeSessionId: null,
            snapshot: null,
            externalSession: null,
            hwndHiddenCount: 0,
            multiviewSlots: [],
            activeAudioSlot: null,
            playbackTarget: null,
            playerOpen: false,
        });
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
});
