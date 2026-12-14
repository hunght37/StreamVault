import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import { useSourcesStore } from '../../state';
import type { BackupManifest, Playlist } from '../../types';
import { BackupRestorePanel } from '../backup/BackupRestorePanel';
import { M3uImportForm } from './M3uImportForm';
import { SourcesPage } from './SourcesPage';
import { StalkerImportForm } from './StalkerImportForm';
import { XtreamImportForm } from './XtreamImportForm';

const SYNTHETIC_PLAYLIST: Playlist = {
    _id: 'pl-xtream-1',
    title: 'Demo Xtream',
    type: 'xtream',
    serverUrl: 'http://mock-xtream.local:8080',
    username: 'demo_user',
    importDate: '2026-01-01T00:00:00Z',
    lastUsage: '2026-01-02T00:00:00Z',
    count: 150,
    autoRefresh: true,
};

describe('Sources and Backup', () => {
    beforeEach(() => {
        useSourcesStore.setState({
            playlists: [SYNTHETIC_PLAYLIST],
            activePlaylistId: 'pl-xtream-1',
            loading: false,
            error: null,
            operationProgress: {},
        });
    });

    it('normalizes Stalker MAC addresses and displays non-Infomir 00:1A:79 OUI hint', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'stalker_discover') {
                return {
                    portalUrl: 'http://mock-stalker.local/portal.php',
                    isFullPortal: true,
                };
            }
            if (cmd === 'add_stalker_source') {
                return {
                    _id: 'pl-stalker-1',
                    title: 'Demo Stalker',
                    type: 'stalker',
                    portalUrl: 'http://mock-stalker.local/portal.php',
                    macAddress: '00:1A:79:11:22:33',
                    importDate: '2026-01-01T00:00:00Z',
                    lastUsage: '2026-01-01T00:00:00Z',
                    count: 0,
                    autoRefresh: false,
                } satisfies Playlist;
            }
            return null;
        });

        setTauriInvokeDriver({
            invoke: invokeMock as <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>,
        });

        const onImported = vi.fn();
        render(<StalkerImportForm onImported={onImported} onCancel={() => {}} />);

        const urlInput = screen.getByLabelText('Server URL');
        const macInput = screen.getByLabelText('MAC address') as HTMLInputElement;

        fireEvent.change(urlInput, {
            target: { value: 'http://mock-stalker.local/c' },
        });
        fireEvent.change(macInput, { target: { value: 'aa-bb-cc-11-22-33' } });

        // Non-Infomir OUI triggers hint
        expect(screen.getByRole('note')).toHaveTextContent('00:1A:79');

        fireEvent.blur(macInput);
        expect(macInput.value).toBe('AA:BB:CC:11:22:33');

        // Infomir 00:1A:79 OUI hides the warning hint
        fireEvent.change(macInput, { target: { value: '00.1a.79.11.22.33' } });
        expect(screen.queryByRole('note')).toBeNull();

        fireEvent.click(screen.getByRole('button', { name: 'Test credentials' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('stalker_discover', {
                portalUrl: 'http://mock-stalker.local/c',
                macAddress: '00:1A:79:11:22:33',
                username: undefined,
                password: undefined,
                userAgent: undefined,
            });
        });

        fireEvent.click(screen.getByRole('button', { name: 'Add Stalker' }));
        await waitFor(() => {
            expect(onImported).toHaveBeenCalledTimes(1);
        });
    });

    it('validates M3U URL and Xtream credentials before invoking IPC', async () => {
        const invokeMock = vi.fn(async (cmd: string) => ({
            _id: `new-${cmd}`,
            title: 'Synthetic',
            importDate: '2026-01-01T00:00:00Z',
            lastUsage: '2026-01-01T00:00:00Z',
            count: 5,
            autoRefresh: false,
        }));
        setTauriInvokeDriver({
            invoke: invokeMock as <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>,
        });

        const onM3u = vi.fn();
        render(<M3uImportForm onImported={onM3u} onCancel={() => {}} />);

        fireEvent.change(screen.getByLabelText('Playlist URL (.m3u, .m3u8)'), {
            target: { value: 'file:///C:/invalid.m3u' },
        });
        fireEvent.click(screen.getByRole('button', { name: 'Add M3U' }));
        expect(screen.getByRole('alert')).toHaveTextContent('http:// or https://');
        expect(invokeMock).not.toHaveBeenCalled();

        fireEvent.change(screen.getByLabelText('Playlist URL (.m3u, .m3u8)'), {
            target: { value: 'https://synthetic.example.invalid/live.m3u8' },
        });
        fireEvent.click(screen.getByRole('button', { name: 'Add M3U' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'import_m3u_url',
                expect.objectContaining({
                    url: 'https://synthetic.example.invalid/live.m3u8',
                })
            );
        });

        const onXtream = vi.fn();
        render(<XtreamImportForm onImported={onXtream} onCancel={() => {}} />);
        fireEvent.change(screen.getByLabelText('Server URL'), {
            target: { value: 'http://mock-xtream.local:8080' },
        });
        fireEvent.click(screen.getByRole('button', { name: 'Add Xtream' }));
        expect(screen.getByText('Enter a username.')).toBeInTheDocument();

        fireEvent.change(screen.getByLabelText('Username'), {
            target: { value: 'demo_user' },
        });
        fireEvent.change(screen.getByLabelText('Password'), {
            target: { value: 'demo_pass' },
        });
        fireEvent.click(screen.getByRole('button', { name: 'Add Xtream' }));

        await waitFor(() => {
            expect(onXtream).toHaveBeenCalledTimes(1);
        });
    });

    it('exports and imports JSON backup manifest roundtrip', async () => {
        const manifest: BackupManifest = {
            kind: 'streamvault-playlist-backup',
            version: 1,
            exportedAt: '2026-01-01T00:00:00Z',
            includeSecrets: false,
            settings: { epgUrls: ['https://synthetic.example.invalid/epg.xml'] },
            playlists: [
                {
                    portalType: 'm3u',
                    exportedId: 'pl-backup-1',
                    title: 'Restored M3U',
                    autoRefresh: false,
                    source: {
                        kind: 'm3u-text',
                        rawM3u: '#EXTM3U\n#EXTINF:-1,Channel 1\nhttp://mock.local/1.ts',
                    },
                    userState: {
                        favorites: [],
                        recentlyViewed: [],
                        hiddenGroupTitles: [],
                    },
                },
            ],
        };

        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'export_backup_json') {
                return manifest;
            }
            if (cmd === 'import_backup_json') {
                return {
                    importedPlaylists: 1,
                    skippedPlaylists: 0,
                    restoredEpgUrls: 1,
                };
            }
            if (cmd === 'list_playlists') {
                return [SYNTHETIC_PLAYLIST];
            }
            return null;
        });

        setTauriInvokeDriver({
            invoke: invokeMock as <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>,
        });

        const onExported = vi.fn();
        const onImported = vi.fn();
        render(
            <BackupRestorePanel onExported={onExported} onImported={onImported} />
        );

        fireEvent.click(screen.getByRole('button', { name: 'Export backup' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('export_backup_json', {
                includeSecrets: false,
            });
            expect(onExported).toHaveBeenCalledWith(manifest);
        });

        const fileInput = screen.getByLabelText('Import backup') as HTMLInputElement;
        const jsonFile = new File([JSON.stringify(manifest)], 'backup.json', {
            type: 'application/json',
        });
        Object.defineProperty(jsonFile, 'text', {
            value: async () => JSON.stringify(manifest),
        });
        fireEvent.change(fileInput, { target: { files: [jsonFile] } });

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('import_backup_json', {
                manifest,
            });
            expect(onImported).toHaveBeenCalledWith({
                importedPlaylists: 1,
                skippedPlaylists: 0,
                restoredEpgUrls: 1,
            });
        });
    });

    it('renders SourcesPage and opens CategoryManagementDialog & SourceInfoModal', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'get_categories') {
                return [
                    {
                        id: 11,
                        playlistId: 'pl-xtream-1',
                        name: 'Sports',
                        type: 'live',
                        xtreamId: 101,
                        hidden: false,
                        locked: false,
                    },
                ];
            }
            if (cmd === 'xtream_get_account_info') {
                return {
                    user_info: { status: 'Active', active_cons: 1, max_connections: 2 },
                    server_info: { timezone: 'UTC' },
                };
            }
            return true;
        });
        setTauriInvokeDriver({
            invoke: invokeMock as <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>,
        });

        render(<SourcesPage />);
        expect(screen.getByText('Demo Xtream')).toBeInTheDocument();

        fireEvent.click(screen.getByRole('button', { name: 'Manage groups' }));
        await waitFor(() => {
            expect(screen.getByText('Sports')).toBeInTheDocument();
        });

        fireEvent.click(screen.getByRole('button', { name: 'Hide Sports' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('set_category_visibility', {
                categoryIds: [11],
                hidden: true,
            });
        });

        fireEvent.click(screen.getByRole('button', { name: 'Close' }));
        fireEvent.click(screen.getByRole('button', { name: 'Show source details' }));
        await waitFor(() => {
            expect(screen.getByText(/Portal status: Active/)).toBeInTheDocument();
        });
    });
});
