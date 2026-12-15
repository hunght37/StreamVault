import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { initI18n } from '../../i18n';
import { setTauriInvokeDriver, setUpdaterDriver } from '../../ipc/tauriBridge';
import {
    DEFAULT_SETTINGS,
    useNavigationStore,
    useSettingsStore,
    useUpdaterStore,
} from '../../state';
import type { Settings } from '../../types';
import { WorkspaceShell } from '../shell/WorkspaceShell';
import { SettingsPage } from './SettingsPage';

describe('SettingsPage', () => {
    beforeEach(() => {
        initI18n('en');
        useSettingsStore.setState({ settings: { ...DEFAULT_SETTINGS }, loaded: true });
        useNavigationStore.setState({ current: { route: 'settings' }, history: [] });
        useUpdaterStore.getState().resetUpdaterState();
        setUpdaterDriver(null);
    });

    afterEach(() => {
        setUpdaterDriver(null);
        useUpdaterStore.getState().resetUpdaterState();
    });

    it('renders all 10 sections and navigates between them when clean', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'get_settings') {
                return DEFAULT_SETTINGS;
            }
            if (cmd === 'media_tools_status') {
                return {
                    nM3u8dlRe: { kind: 'n-m3u8dl-re', available: true, source: 'path' },
                    ffmpeg: { kind: 'ffmpeg', available: true, source: 'path' },
                };
            }
            if (cmd === 'remote_get_status') {
                return {
                    running: false,
                    status: { portal: 'unknown', isLiveView: false, supportsVolume: false },
                };
            }
            if (cmd === 'get_parental_status') {
                return {
                    enabled: false,
                    unlocked: true,
                    active: false,
                    hasPin: false,
                    relockMinutes: 15,
                };
            }
            if (cmd === 'get_storage_usage') {
                return {
                    measuredAt: 0,
                    databaseBytes: 1024,
                    dataDirectory: 'C:\\StreamVault',
                    parts: [],
                };
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<SettingsPage />);

        const navLabels = [
            'General',
            'Playback',
            'EPG',
            'Dashboard',
            'Remote control',
            'TMDB',
            'Parental lock',
            'Backup & storage',
            'Reset',
            'About',
        ];
        for (const label of navLabels) {
            expect(screen.getByRole('button', { name: label })).toBeInTheDocument();
        }

        fireEvent.click(screen.getByRole('button', { name: 'About' }));
        expect(
            await screen.findByText(/StreamVault for Windows 10\/11/i)
        ).toBeInTheDocument();
    });

    it('prompts unsaved-changes guard before discarding dirty theme/language edits', async () => {
        let persisted: Settings = { ...DEFAULT_SETTINGS };
        const invokeMock = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
            if (cmd === 'get_settings') {
                return persisted;
            }
            if (cmd === 'update_settings') {
                persisted = args?.settings as Settings;
                return persisted;
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<SettingsPage />);

        // Change theme and language in General section
        fireEvent.click(screen.getByRole('radio', { name: 'High contrast' }));
        expect(document.documentElement.getAttribute('data-theme')).toBe(
            'high-contrast'
        );

        fireEvent.click(screen.getByRole('radio', { name: 'Tiếng Việt' }));
        expect(screen.getByText('Bạn có thay đổi chưa lưu')).toBeInTheDocument();

        // Attempt to switch section while dirty -> opens unsaved dialog
        fireEvent.click(screen.getByRole('button', { name: 'Giới thiệu' }));
        const dialog = screen.getByRole('dialog');
        expect(dialog).toBeInTheDocument();

        // Discard -> reverts live preview back to saved 'dark' + 'en' and switches to About
        fireEvent.click(within(dialog).getByRole('button', { name: 'Bỏ qua' }));
        await waitFor(() => {
            expect(document.documentElement.getAttribute('data-theme')).toBe('dark');
        });
        expect(
            await screen.findByText(/StreamVault for Windows 10\/11/i)
        ).toBeInTheDocument();
    });

    it('saves updated settings via update_settings IPC', async () => {
        const invokeMock = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
            if (cmd === 'get_settings') {
                return DEFAULT_SETTINGS;
            }
            if (cmd === 'update_settings') {
                return args?.settings as Settings;
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<SettingsPage />);

        fireEvent.click(screen.getByRole('radio', { name: 'Night Owl' }));
        fireEvent.click(screen.getByRole('button', { name: 'Save changes' }));

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'update_settings',
                expect.objectContaining({
                    settings: expect.objectContaining({ theme: 'night-owl' }),
                })
            );
        });
    });

    it('renders allowPrivateNetworkDvr toggle in Playback and EpgImportControls in EPG section', async () => {
        const invokeMock = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
            if (cmd === 'get_settings') {
                return DEFAULT_SETTINGS;
            }
            if (cmd === 'media_tools_status') {
                return {
                    nM3u8dlRe: { kind: 'n-m3u8dl-re', available: true, source: 'path' },
                    ffmpeg: { kind: 'ffmpeg', available: true, source: 'path' },
                };
            }
            if (cmd === 'update_settings') {
                return args?.settings as Settings;
            }
            if (cmd === 'import_xmltv_text') {
                return { totalChannels: 1, totalPrograms: 2 };
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<SettingsPage />);

        // Playback -> allowPrivateNetworkDvr toggle
        fireEvent.click(screen.getByRole('button', { name: 'Playback' }));
        const dvrSwitch = await screen.findByRole('switch', {
            name: 'Allow DVR on local/private network streams',
        });
        expect(dvrSwitch).toHaveAttribute('aria-checked', 'false');
        fireEvent.click(dvrSwitch);
        expect(dvrSwitch).toHaveAttribute('aria-checked', 'true');

        fireEvent.click(screen.getByRole('button', { name: 'Save changes' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'update_settings',
                expect.objectContaining({
                    settings: expect.objectContaining({ allowPrivateNetworkDvr: true }),
                })
            );
        });

        // EPG -> EpgImportControls compact Paste XML
        fireEvent.click(screen.getByRole('button', { name: 'EPG' }));
        fireEvent.click(await screen.findByRole('radio', { name: 'Paste XML' }));
        const xmlArea = screen.getByLabelText('XMLTV content');
        fireEvent.change(xmlArea, { target: { value: '<tv><channel id="1"/></tv>' } });
        fireEvent.click(screen.getByRole('button', { name: 'EPG import' }));

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'import_xmltv_text',
                expect.objectContaining({
                    text: '<tv><channel id="1"/></tv>',
                })
            );
        });
    });

    it('checks for updates dynamically, surfaces header badge + dialog, and prepares shutdown before install', async () => {
        const events: string[] = [];
        const downloadMock = vi.fn(async (onEvent) => {
            events.push('download');
            onEvent?.({ event: 'Started', data: { contentLength: 100 } });
            onEvent?.({ event: 'Progress', data: { chunkLength: 100 } });
            onEvent?.({ event: 'Finished' });
        });
        const installMock = vi.fn(async () => {
            events.push('install');
        });
        const relaunchMock = vi.fn(async () => {
            events.push('relaunch');
        });

        setUpdaterDriver({
            getVersion: async () => '0.1.1',
            check: async () => ({
                info: {
                    version: '0.1.2',
                    currentVersion: '0.1.1',
                    body: 'Adds automated release pipeline and updater.',
                },
                download: downloadMock,
                install: installMock,
            }),
            relaunch: relaunchMock,
        });

        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'get_settings') {
                return DEFAULT_SETTINGS;
            }
            if (cmd === 'prepare_for_update_restart') {
                events.push('prepare_restart');
                return undefined;
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });
        (
            window as unknown as {
                __TAURI_INTERNALS__?: { invoke?: unknown };
            }
        ).__TAURI_INTERNALS__ = { invoke: invokeMock };

        try {
            render(
                <WorkspaceShell>
                    <SettingsPage />
                </WorkspaceShell>
            );

            fireEvent.click(screen.getByRole('button', { name: 'About' }));
            expect(
                await screen.findByText(/Version: 0\.1\.1 · com\.streamvault\.app/i)
            ).toBeInTheDocument();

            fireEvent.click(
                screen.getByRole('button', { name: 'Check for updates' })
            );

            expect(
                await screen.findByText('New version v0.1.2 is available')
            ).toBeInTheDocument();
            expect(
                screen.getByRole('button', { name: 'New version v0.1.2' })
            ).toBeInTheDocument();

            fireEvent.click(
                screen.getByRole('button', { name: 'Update to v0.1.2' })
            );
            const dialog = await screen.findByRole('dialog');
            expect(
                within(dialog).getByText(
                    'Adds automated release pipeline and updater.'
                )
            ).toBeInTheDocument();

            fireEvent.click(
                within(dialog).getByRole('button', { name: 'Download & Install' })
            );

            await waitFor(() => {
                expect(relaunchMock).toHaveBeenCalled();
            });
            expect(events).toEqual([
                'download',
                'prepare_restart',
                'install',
                'relaunch',
            ]);
        } finally {
            delete (
                window as unknown as {
                    __TAURI_INTERNALS__?: unknown;
                }
            ).__TAURI_INTERNALS__;
        }
    });
});
