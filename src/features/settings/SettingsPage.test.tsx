import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { initI18n } from '../../i18n';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import { DEFAULT_SETTINGS, useNavigationStore, useSettingsStore } from '../../state';
import type { Settings } from '../../types';
import { SettingsPage } from './SettingsPage';

describe('SettingsPage', () => {
    beforeEach(() => {
        initI18n('en');
        useSettingsStore.setState({ settings: { ...DEFAULT_SETTINGS }, loaded: true });
        useNavigationStore.setState({ current: { route: 'settings' }, history: [] });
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
});
