import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DialogShell } from '../../components/ui';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import { DEFAULT_SETTINGS, usePlayerStore, useSettingsStore } from '../../state';
import type { MpvSessionSnapshot, PlaybackTarget } from '../../types';
import { PlayerStage } from './PlayerStage';
import { resolvePlaybackEngine } from './resolvePlaybackEngine';

class MockResizeObserver {
    observe() {}
    unobserve() {}
    disconnect() {}
}

function makeSnapshot(
    sessionId: string,
    overrides: Partial<MpvSessionSnapshot> = {}
): MpvSessionSnapshot {
    return {
        sessionId,
        title: 'Episode 1',
        streamUrl: 'http://127.0.0.1:4100/vod/ep1.mp4',
        status: 'playing',
        positionSeconds: 110,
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
        ...overrides,
    };
}

describe('Gate 2 Regression: NativeHwnd Z-order & Engine Routing', () => {
    beforeEach(() => {
        vi.stubGlobal('ResizeObserver', MockResizeObserver);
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

    afterEach(() => {
        setTauriInvokeDriver(null);
    });

    it('hides NativeHwnd when a DialogShell was already open before setActiveSession resolves', async () => {
        const invokeMock = vi.fn().mockResolvedValue(undefined);
        setTauriInvokeDriver({ invoke: invokeMock });

        // Modal opens before mpv_create_hwnd_session finishes (activeSessionId is still null)
        const { unmount } = render(
            <DialogShell open={true} onClose={() => {}} title="Already Open">
                <p>Modal content</p>
            </DialogShell>
        );

        // NativeHwnd session becomes active while the DialogShell is still mounted
        act(() => {
            usePlayerStore.getState().setActiveSession('native-hwnd', 'hwnd-late');
        });

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('mpv_set_hidden', {
                sessionId: 'hwnd-late',
                hidden: true,
            });
        });

        unmount();
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('mpv_set_hidden', {
                sessionId: 'hwnd-late',
                hidden: false,
            });
        });
    });

    it('calls mpv_set_hidden(true/false) when UpNextOverlay appears and is dismissed over NativeHwnd', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'mpv_create_hwnd_session') {
                return makeSnapshot('hwnd-upnext');
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        const currentTarget: PlaybackTarget = {
            streamUrl: 'http://127.0.0.1:4100/vod/ep1.mp4',
            title: 'Episode 1',
            isLive: false,
            contentType: 'episode',
        };
        const nextTarget: PlaybackTarget = {
            streamUrl: 'http://127.0.0.1:4100/vod/ep2.mp4',
            title: 'Episode 2',
            isLive: false,
            contentType: 'episode',
        };

        usePlayerStore.getState().requestPlayback(currentTarget);

        render(<PlayerStage nextTarget={nextTarget} />);

        await waitFor(() => {
            expect(usePlayerStore.getState().activeSessionId).toBe('hwnd-upnext');
        });

        // Emit snapshot within final 15s so UpNextOverlay mounts over NativeHwnd viewport
        act(() => {
            usePlayerStore
                .getState()
                .updateSnapshot(makeSnapshot('hwnd-upnext', { positionSeconds: 112, durationSeconds: 120 }));
        });

        expect(await screen.findByTestId('up-next-overlay')).toBeInTheDocument();

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('mpv_set_hidden', {
                sessionId: 'hwnd-upnext',
                hidden: true,
            });
        });

        fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('mpv_set_hidden', {
                sessionId: 'hwnd-upnext',
                hidden: false,
            });
        });
    });

    it('routes unsupported DRM streams (Widevine/PlayReady) to shaka-web diagnostic view instead of native-hwnd', () => {
        const widevineTarget: PlaybackTarget = {
            streamUrl: 'http://127.0.0.1:4100/dash/widevine.mpd',
            title: 'Widevine Stream',
            drm: {
                licenseType: 'com.widevine.alpha',
                supported: false,
            },
        };

        expect(resolvePlaybackEngine(widevineTarget, DEFAULT_SETTINGS, false)).toBe(
            'shaka-web'
        );
    });
});
