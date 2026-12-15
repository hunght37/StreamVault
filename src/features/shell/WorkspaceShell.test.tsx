import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App';
import { useParentalRelock } from '../../hooks';
import { setI18nLanguage } from '../../i18n';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import {
    DEFAULT_SETTINGS,
    useDownloadsStore,
    useDvrStore,
    useNavigationStore,
    useParentalStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { Playlist, Settings } from '../../types';
import { TitleBarControls } from './TitleBarControls';
import { toggleMaximizeAppWindow } from './windowControls';
import { WorkspaceShell } from './WorkspaceShell';

function makePlaylist(id: string, title: string, count = 12): Playlist {
    return {
        _id: id,
        title,
        type: 'm3u-url',
        importDate: '2026-01-01T00:00:00Z',
        lastUsage: '2026-01-01T00:00:00Z',
        count,
        autoRefresh: false,
    };
}

function resetStores() {
    useNavigationStore.setState({
        current: { route: 'dashboard' },
        history: [],
        contextPanelOpen: true,
        commandPaletteOpen: false,
        shortcutsDialogOpen: false,
        searchQuery: '',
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
        nextTarget: null,
        playerOpen: false,
        isFullscreen: false,
    });
    useParentalStore.setState({
        status: {
            enabled: false,
            unlocked: true,
            active: false,
            hasPin: false,
            relockMinutes: 15,
        },
        pinDialogOpen: false,
        lastActivityAt: Date.now(),
    });
    useSettingsStore.setState({
        settings: { ...DEFAULT_SETTINGS },
        loaded: false,
        loading: false,
        error: null,
    });
    useSourcesStore.setState({
        playlists: [],
        activePlaylistId: null,
        loading: false,
        error: null,
        operationProgress: {},
    });
    useDownloadsStore.setState({
        items: [],
        toolsStatus: null,
        loading: false,
        error: null,
    });
    useDvrStore.setState({
        recordings: [],
        loading: false,
        error: null,
    });
    useToastStore.setState({ toasts: [] });
}

function ParentalRelockHarness() {
    useParentalRelock();
    return null;
}

describe('WorkspaceShell & Hooks', () => {
    const originalResizeObserver = globalThis.ResizeObserver;

    beforeEach(async () => {
        resetStores();
        window.localStorage.clear();
        await setI18nLanguage('en');
    });

    afterEach(async () => {
        vi.useRealTimers();
        globalThis.ResizeObserver = originalResizeObserver;
        setTauriInvokeDriver(null);
        await setI18nLanguage('en');
    });

    it('renders TopHeader Back button, Source Switcher, and collapses actions on ResizeObserver shrink', async () => {
        const calls: Array<{ cmd: string; args?: Record<string, unknown> }> = [];
        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                calls.push({ cmd, args });
                return undefined as T;
            },
        });

        let resizeCallback: ResizeObserverCallback | null = null;
        class MockResizeObserver implements ResizeObserver {
            constructor(cb: ResizeObserverCallback) {
                resizeCallback = cb;
            }
            observe() {}
            unobserve() {}
            disconnect() {}
        }
        globalThis.ResizeObserver = MockResizeObserver;

        useSourcesStore.setState({
            playlists: [
                makePlaylist('pl-1', 'Alpha Channels', 50),
                makePlaylist('pl-2', 'Beta Sports', 25),
            ],
            activePlaylistId: 'pl-1',
        });
        usePlayerStore.getState().setActiveSession('native-hwnd', 'mpv-1');

        render(
            <WorkspaceShell>
                <div>Main Stage</div>
            </WorkspaceShell>
        );

        const backButton = screen.getByRole('button', { name: 'Back' });
        expect(backButton).toBeDisabled();

        act(() => {
            useNavigationStore.getState().navigate('live');
        });
        expect(backButton).toBeEnabled();
        fireEvent.click(backButton);
        expect(useNavigationStore.getState().current.route).toBe('dashboard');

        // Wide layout shows inline Settings button and no overflow menu button
        expect(
            screen.getByRole('button', { name: 'Open settings' })
        ).toBeInTheDocument();
        expect(
            screen.queryByRole('button', { name: 'Open menu' })
        ).not.toBeInTheDocument();

        // Trigger ResizeObserver to narrow width (< 560px)
        act(() => {
            resizeCallback?.(
                [{ contentRect: { width: 480 } } as ResizeObserverEntry],
                {} as ResizeObserver
            );
        });

        expect(
            screen.queryByRole('button', { name: 'Open settings' })
        ).not.toBeInTheDocument();
        const overflowBtn = screen.getByRole('button', { name: 'Open menu' });
        fireEvent.click(overflowBtn);

        await waitFor(() => {
            expect(calls).toContainEqual({
                cmd: 'mpv_set_hidden',
                args: { sessionId: 'mpv-1', hidden: true },
            });
        });

        const settingsMenuItem = screen.getByRole('menuitem', {
            name: 'Settings',
        });
        fireEvent.click(settingsMenuItem);
        expect(useNavigationStore.getState().current.route).toBe('settings');

        await waitFor(() => {
            expect(calls).toContainEqual({
                cmd: 'mpv_set_hidden',
                args: { sessionId: 'mpv-1', hidden: false },
            });
        });
    });

    it('opens CommandPalette on Ctrl+K, hides NativeHwnd, switches theme and navigates', async () => {
        const calls: Array<{ cmd: string; args?: Record<string, unknown> }> = [];
        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                calls.push({ cmd, args });
                if (cmd === 'update_settings') {
                    return (args?.settings ?? DEFAULT_SETTINGS) as T;
                }
                return undefined as T;
            },
        });

        usePlayerStore.getState().setActiveSession('native-hwnd', 'mpv-cmd');
        useSourcesStore.setState({
            playlists: [makePlaylist('pl-a', 'Studio Feed', 10)],
            activePlaylistId: 'pl-a',
        });

        render(
            <WorkspaceShell>
                <div>Content</div>
            </WorkspaceShell>
        );

        fireEvent.keyDown(window, { key: 'k', ctrlKey: true });

        expect(
            screen.getByRole('dialog', { name: 'Command palette' })
        ).toBeInTheDocument();

        await waitFor(() => {
            expect(calls).toContainEqual({
                cmd: 'mpv_set_hidden',
                args: { sessionId: 'mpv-cmd', hidden: true },
            });
        });

        const searchInput = screen.getByPlaceholderText(
            'Type a command or setting…'
        );
        fireEvent.change(searchInput, { target: { value: 'High contrast' } });
        const themeOption = screen.getByRole('option', {
            name: /High contrast/i,
        });
        fireEvent.click(themeOption);

        expect(useSettingsStore.getState().settings.theme).toBe('high-contrast');
        expect(document.documentElement.getAttribute('data-theme')).toBe(
            'high-contrast'
        );

        await waitFor(() => {
            expect(calls).toContainEqual({
                cmd: 'mpv_set_hidden',
                args: { sessionId: 'mpv-cmd', hidden: false },
            });
        });

        // Reopen with Ctrl+K and switch language to Vietnamese
        fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
        const langInput = screen.getByPlaceholderText(
            'Type a command or setting…'
        );
        fireEvent.change(langInput, { target: { value: 'Tiếng Việt' } });
        fireEvent.click(screen.getByRole('option', { name: /Tiếng Việt/i }));
        await waitFor(() => {
            expect(useSettingsStore.getState().settings.language).toBe('vi');
        });
    });

    it('handles ParentalLockModal PIN unlock, wrong PIN error, quick lock, and mpv_set_hidden', async () => {
        const calls: Array<{ cmd: string; args?: Record<string, unknown> }> = [];
        let unlocked = false;

        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                calls.push({ cmd, args });
                if (cmd === 'verify_parental_pin') {
                    const ok = args?.pin === '2468';
                    if (ok) {
                        unlocked = true;
                    }
                    return ok as T;
                }
                if (cmd === 'get_parental_status') {
                    return {
                        enabled: true,
                        unlocked,
                        active: !unlocked,
                        hasPin: true,
                        relockMinutes: 15,
                    } as T;
                }
                if (cmd === 'lock_parental') {
                    unlocked = false;
                    return {
                        enabled: true,
                        unlocked: false,
                        active: true,
                        hasPin: true,
                        relockMinutes: 15,
                    } as T;
                }
                return undefined as T;
            },
        });

        useParentalStore.setState({
            status: {
                enabled: true,
                unlocked: false,
                active: true,
                hasPin: true,
                relockMinutes: 15,
            },
        });
        usePlayerStore.getState().setActiveSession('native-hwnd', 'mpv-pin');

        render(
            <WorkspaceShell>
                <div>Protected Content</div>
            </WorkspaceShell>
        );

        // Click Unlock in TopHeader (and ContextPanel)
        const unlockButtons = screen.getAllByRole('button', { name: 'Unlock' });
        fireEvent.click(unlockButtons[0]);

        expect(
            screen.getByRole('dialog', { name: 'Enter parental PIN' })
        ).toBeInTheDocument();

        await waitFor(() => {
            expect(calls).toContainEqual({
                cmd: 'mpv_set_hidden',
                args: { sessionId: 'mpv-pin', hidden: true },
            });
        });

        const pinInput = screen.getByLabelText('PIN');
        fireEvent.change(pinInput, { target: { value: '9999' } });
        fireEvent.submit(pinInput.closest('form')!);

        expect(await screen.findByRole('alert')).toHaveTextContent(
            'Wrong PIN. Try again.'
        );
        expect(useParentalStore.getState().status.unlocked).toBe(false);

        fireEvent.change(pinInput, { target: { value: '2468' } });
        fireEvent.submit(pinInput.closest('form')!);

        await waitFor(() => {
            expect(useParentalStore.getState().status.unlocked).toBe(true);
            expect(
                screen.queryByRole('dialog', { name: 'Enter parental PIN' })
            ).not.toBeInTheDocument();
        });

        await waitFor(() => {
            expect(calls).toContainEqual({
                cmd: 'mpv_set_hidden',
                args: { sessionId: 'mpv-pin', hidden: false },
            });
        });

        // Quick-lock button now locks immediately
        const lockButtons = screen.getAllByRole('button', { name: 'Lock now' });
        fireEvent.click(lockButtons[0]);

        await waitFor(() => {
            expect(useParentalStore.getState().status.unlocked).toBe(false);
            expect(useParentalStore.getState().status.active).toBe(true);
        });
    });

    it('auto-relocks via useParentalRelock after idle minutes and resets timer on activity', async () => {
        vi.useFakeTimers();
        try {
            vi.setSystemTime(new Date('2026-06-01T12:00:00Z'));

            let lockCalls = 0;
            setTauriInvokeDriver({
                invoke: async <T,>(cmd: string) => {
                    if (cmd === 'lock_parental') {
                        lockCalls += 1;
                        return {
                            enabled: true,
                            unlocked: false,
                            active: true,
                            hasPin: true,
                            relockMinutes: 5,
                        } as T;
                    }
                    return undefined as T;
                },
            });

            useSettingsStore.setState({
                settings: {
                    ...DEFAULT_SETTINGS,
                    parentalLockEnabled: true,
                    parentalLockRelockMinutes: 5,
                },
                loaded: true,
            });
            useParentalStore.setState({
                status: {
                    enabled: true,
                    unlocked: true,
                    active: false,
                    hasPin: true,
                    relockMinutes: 5,
                },
                lastActivityAt: Date.now(),
            });

            render(<ParentalRelockHarness />);

            // Advance 4 minutes — still unlocked
            await act(async () => {
                await vi.advanceTimersByTimeAsync(4 * 60_000);
            });
            expect(lockCalls).toBe(0);

            // User activity resets the 5-minute countdown
            act(() => {
                fireEvent.pointerDown(window);
            });

            // Advance another 4 minutes (8 total, 4 since pointerdown) — still unlocked
            await act(async () => {
                await vi.advanceTimersByTimeAsync(4 * 60_000);
            });
            expect(lockCalls).toBe(0);

            // Advance final 1 minute (5 since pointerdown) — triggers lockNow()
            await act(async () => {
                await vi.advanceTimersByTimeAsync(60_000);
            });
            expect(lockCalls).toBe(1);
            expect(useParentalStore.getState().status.unlocked).toBe(false);
        } finally {
            vi.useRealTimers();
        }
    });

    it('supports mouse back button (button === 3), Alt+Left, and ? shortcuts dialog', () => {
        render(
            <WorkspaceShell>
                <div>Nav Stage</div>
            </WorkspaceShell>
        );

        act(() => {
            useNavigationStore.getState().navigate('live');
            useNavigationStore.getState().navigate('movies');
        });
        expect(useNavigationStore.getState().current.route).toBe('movies');

        fireEvent.mouseUp(window, { button: 3 });
        expect(useNavigationStore.getState().current.route).toBe('live');

        fireEvent.keyDown(window, { key: 'ArrowLeft', altKey: true });
        expect(useNavigationStore.getState().current.route).toBe('dashboard');

        fireEvent.keyDown(window, { key: '?' });
        expect(
            screen.getByRole('dialog', { name: 'Keyboard shortcuts' })
        ).toBeInTheDocument();
    });

    it('restores last view on App startup when startupBehavior is restore-last-view', async () => {
        window.localStorage.setItem('streamvault:last-route', 'dvr');
        const customSettings: Settings = {
            ...DEFAULT_SETTINGS,
            startupBehavior: 'restore-last-view',
        };

        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string) => {
                if (cmd === 'get_settings') return customSettings as T;
                if (cmd === 'list_playlists') return [] as T;
                if (cmd === 'get_parental_status') {
                    return {
                        enabled: false,
                        unlocked: true,
                        active: false,
                        hasPin: false,
                        relockMinutes: 15,
                    } as T;
                }
                if (cmd === 'download_list') return [] as T;
                if (cmd === 'dvr_list') return [] as T;
                if (cmd === 'consume_pending_open_file') return null as T;
                return undefined as T;
            },
        });

        render(
            <App
                renderRouteView={(route) => (
                    <div data-testid="active-route">{route}</div>
                )}
            />
        );

        await waitFor(() => {
            expect(screen.getByTestId('active-route')).toHaveTextContent('dvr');
        });
    });

    it('TitleBarControls maximizes via toggleMaximize (with fallback), switches to Restore icon, and removes drag double-click handler', async () => {
        const originalInternals = (
            window as unknown as { __TAURI_INTERNALS__?: unknown }
        ).__TAURI_INTERNALS__;
        const originalEventInternals = (
            window as unknown as {
                __TAURI_EVENT_PLUGIN_INTERNALS__?: unknown;
            }
        ).__TAURI_EVENT_PLUGIN_INTERNALS__;

        let isMax = false;
        let failToggle = false;
        const winCalls: string[] = [];

        (
            window as unknown as {
                __TAURI_EVENT_PLUGIN_INTERNALS__?: unknown;
            }
        ).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
            unregisterListener: () => {},
        };
        (
            window as unknown as { __TAURI_INTERNALS__?: unknown }
        ).__TAURI_INTERNALS__ = {
            metadata: {
                currentWindow: { label: 'main' },
                currentWebview: { label: 'main', windowLabel: 'main' },
            },
            transformCallback: () => 1,
            unregisterCallback: () => {},
            invoke: async (cmd: string) => {
                winCalls.push(cmd);
                if (cmd === 'plugin:window|is_maximized') return isMax;
                if (cmd === 'plugin:window|is_fullscreen') return false;
                if (cmd === 'plugin:window|toggle_maximize') {
                    if (failToggle) {
                        throw new Error('toggle_maximize unsupported');
                    }
                    isMax = !isMax;
                    return null;
                }
                if (cmd === 'plugin:window|maximize') {
                    isMax = true;
                    return null;
                }
                if (cmd === 'plugin:window|unmaximize') {
                    isMax = false;
                    return null;
                }
                return null;
            },
        };

        try {
            const { unmount } = render(<TitleBarControls />);

            const maxBtn = screen.getByRole('button', { name: 'Maximize' });
            const minBtn = screen.getByRole('button', { name: 'Minimize' });
            const fsBtn = screen.getByRole('button', { name: 'Enter fullscreen' });
            const closeBtn = screen.getByRole('button', { name: 'Close' });

            for (const btn of [fsBtn, minBtn, maxBtn, closeBtn]) {
                expect(btn).toHaveAttribute('data-tauri-drag-region', 'false');
                expect(btn.className).toContain('sv-no-drag');
            }

            // Header drag region must not attach a conflicting React double-click maximize handler
            const header = maxBtn.closest('header');
            expect(header).not.toBeNull();
            fireEvent.doubleClick(header!);
            expect(winCalls).not.toContain('plugin:window|toggle_maximize');

            const initialSvg = maxBtn.innerHTML;
            fireEvent.click(maxBtn);

            const restoreBtn = await screen.findByRole('button', {
                name: 'Restore',
            });
            expect(winCalls).toContain('plugin:window|toggle_maximize');
            expect(restoreBtn.innerHTML).not.toBe(initialSvg);

            // Fallback path when toggleMaximize throws
            failToggle = true;
            isMax = false;
            expect(await toggleMaximizeAppWindow()).toBe(true);
            expect(winCalls).toContain('plugin:window|maximize');

            unmount();
        } finally {
            (
                window as unknown as { __TAURI_INTERNALS__?: unknown }
            ).__TAURI_INTERNALS__ = originalInternals;
            (
                window as unknown as {
                    __TAURI_EVENT_PLUGIN_INTERNALS__?: unknown;
                }
            ).__TAURI_EVENT_PLUGIN_INTERNALS__ = originalEventInternals;
        }
    });

    it('synchronizes fullscreen via TitleBarControls button, F11, and Escape (respecting inputs and dialogs)', () => {
        usePlayerStore.getState().requestPlayback({
            streamUrl: 'http://127.0.0.1:4100/live/ch1.ts',
            title: 'Live One',
            isLive: true,
        });

        render(
            <WorkspaceShell>
                <input aria-label="Test input" />
            </WorkspaceShell>
        );

        const fsBtn = screen.getByRole('button', { name: 'Enter fullscreen' });
        fireEvent.click(fsBtn);

        expect(
            (usePlayerStore.getState() as unknown as { isFullscreen: boolean })
                .isFullscreen
        ).toBe(true);
        expect(
            screen.getByRole('button', { name: 'Exit fullscreen' })
        ).toBeInTheDocument();

        // Escape inside an editable input must NOT exit fullscreen
        const input = screen.getByLabelText('Test input');
        fireEvent.keyDown(input, { key: 'Escape' });
        expect(
            (usePlayerStore.getState() as unknown as { isFullscreen: boolean })
                .isFullscreen
        ).toBe(true);

        // Escape while CommandPalette dialog is open must NOT exit fullscreen
        fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
        expect(
            screen.getByRole('dialog', { name: 'Command palette' })
        ).toBeInTheDocument();
        fireEvent.keyDown(window, { key: 'Escape' });
        expect(
            (usePlayerStore.getState() as unknown as { isFullscreen: boolean })
                .isFullscreen
        ).toBe(true);

        // Close CommandPalette cleanly, then Escape exits fullscreen when playerOpen && isFullscreen
        act(() => {
            useNavigationStore.getState().setCommandPaletteOpen(false);
        });
        fireEvent.keyDown(window, { key: 'Escape' });
        expect(
            (usePlayerStore.getState() as unknown as { isFullscreen: boolean })
                .isFullscreen
        ).toBe(false);
        expect(
            screen.getByRole('button', { name: 'Enter fullscreen' })
        ).toBeInTheDocument();

        // F11 toggles fullscreen cleanly
        fireEvent.keyDown(window, { key: 'F11' });
        expect(
            (usePlayerStore.getState() as unknown as { isFullscreen: boolean })
                .isFullscreen
        ).toBe(true);
        fireEvent.keyDown(window, { key: 'F11' });
        expect(
            (usePlayerStore.getState() as unknown as { isFullscreen: boolean })
                .isFullscreen
        ).toBe(false);
    });

    it('TopHeader Overview button navigates to dashboard (or sources when dashboard hidden)', () => {
        render(
            <WorkspaceShell>
                <div>Main Stage</div>
            </WorkspaceShell>
        );

        expect(
            screen.queryByRole('button', { name: 'Overview' })
        ).not.toBeInTheDocument();

        act(() => {
            useNavigationStore.getState().navigate('live');
        });

        const overviewBtn = screen.getByRole('button', { name: 'Overview' });
        fireEvent.click(overviewBtn);
        expect(useNavigationStore.getState().current.route).toBe('dashboard');

        act(() => {
            useSettingsStore.setState({
                settings: { ...DEFAULT_SETTINGS, showDashboard: false },
            });
            useNavigationStore.getState().navigate('live');
        });

        fireEvent.click(screen.getByRole('button', { name: 'Overview' }));
        expect(useNavigationStore.getState().current.route).toBe('sources');
    });
});
