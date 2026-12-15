import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import {
    DEFAULT_SETTINGS,
    useDownloadsStore,
    useDvrStore,
    useNavigationStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type {
    DownloadItem,
    MediaToolsStatus,
    PlaybackTarget,
    Playlist,
    RecordingItem,
} from '../../types';
import {
    mergeLiveChannelHeaders,
    toggleChannelRecording,
    togglePlaybackTargetRecording,
} from '../live/liveRecordingHelper';
import { contentRowToLiveItem, m3uChannelToLiveItem } from '../live/types';
import { DvrPage } from '../dvr/DvrPage';
import { DownloadsPage } from './DownloadsPage';

const TOOLS_MISSING: MediaToolsStatus = {
    nM3u8dlRe: { kind: 'n-m3u8dl-re', available: false },
    ffmpeg: { kind: 'ffmpeg', available: true, path: 'C:\\tools\\ffmpeg.exe', source: 'path' },
};

const MOCK_DOWNLOADS: DownloadItem[] = [
    {
        id: 1,
        playlistId: 'pl-1',
        xtreamId: 501,
        contentType: 'vod',
        programmeStart: 0,
        title: 'Active Movie',
        url: 'http://127.0.0.1:8080/vod/1.mp4',
        status: 'downloading',
        bytesDownloaded: 512,
        totalBytes: 1024,
        createdAt: '2026-01-01T00:00:00Z',
        updatedAt: '2026-01-01T00:01:00Z',
    },
    {
        id: 2,
        playlistId: 'pl-1',
        xtreamId: 502,
        contentType: 'vod',
        programmeStart: 0,
        title: 'Paused Movie',
        url: 'http://127.0.0.1:8080/vod/2.mp4',
        status: 'paused',
        bytesDownloaded: 256,
        totalBytes: 1024,
        createdAt: '2026-01-01T00:00:00Z',
        updatedAt: '2026-01-01T00:01:00Z',
    },
    {
        id: 3,
        playlistId: 'pl-1',
        xtreamId: 503,
        contentType: 'vod',
        programmeStart: 0,
        title: 'Offline Ready Film',
        url: 'http://127.0.0.1:8080/vod/3.mp4',
        filePath: 'C:\\Downloads\\offline-film.mp4',
        posterUrl: 'http://127.0.0.1:8080/art/3.jpg',
        metadataSnapshot: JSON.stringify({
            version: 1,
            language: 'en',
            mediaKind: 'movie',
            title: 'Offline Ready Film',
            year: 2025,
            durationMinutes: 112,
            genres: ['Documentary'],
            plot: 'Cached offline synopsis without network calls.',
        }),
        status: 'completed',
        bytesDownloaded: 4096,
        totalBytes: 4096,
        createdAt: '2026-01-01T00:00:00Z',
        updatedAt: '2026-01-01T00:01:00Z',
    },
];

describe('DownloadsAndDvr', () => {
    beforeEach(() => {
        useDownloadsStore.setState({ items: [], toolsStatus: null, loading: false, error: null });
        useDvrStore.setState({ recordings: [], loading: false, error: null });
        useSourcesStore.setState({ playlists: [], activePlaylistId: null });
        useNavigationStore.setState({ current: { route: 'downloads' }, history: [] });
        useToastStore.setState({ toasts: [] });
    });

    afterEach(() => {
        delete (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
        delete (window as unknown as { __TAURI_EVENT_PLUGIN_INTERNALS__?: unknown }).__TAURI_EVENT_PLUGIN_INTERNALS__;
        setTauriInvokeDriver(null);
    });

    it('renders download tabs (active, attention, offline library) and offline detail snapshot', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'download_list') {
                return MOCK_DOWNLOADS;
            }
            if (cmd === 'media_tools_status') {
                return TOOLS_MISSING;
            }
            if (cmd === 'artwork_cache_url') {
                return 'http://streamvault-artwork.localhost/image/deadbeef';
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<DownloadsPage />);

        expect(await screen.findByText('Active Movie')).toBeInTheDocument();
        expect(screen.getByText(/N_m3u8DL-RE\.exe/)).toBeInTheDocument();

        fireEvent.click(screen.getByRole('radio', { name: /Needs attention/ }));
        expect(await screen.findByText('Paused Movie')).toBeInTheDocument();

        fireEvent.click(screen.getByRole('radio', { name: /Offline library/ }));
        expect(await screen.findByText('Offline Ready Film')).toBeInTheDocument();

        fireEvent.click(screen.getByRole('button', { name: 'Offline Ready Film' }));
        expect(
            await screen.findByText('Cached offline synopsis without network calls.')
        ).toBeInTheDocument();
    });

    it('submits the DVR schedule form and invokes dvr_schedule', async () => {
        const createdRec: RecordingItem = {
            id: 99,
            status: 'scheduled',
            recorderKind: 'dvr-scheduled',
            fileSizeBytes: 0,
            channelName: 'News HD',
            programTitle: 'Evening Report',
            scheduledStart: '2030-01-01T18:00:00.000Z',
            scheduledStop: '2030-01-01T19:00:00.000Z',
            createdAt: '2026-01-01T00:00:00Z',
            updatedAt: '2026-01-01T00:00:00Z',
        };

        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'dvr_list') {
                return [];
            }
            if (cmd === 'media_tools_status') {
                return TOOLS_MISSING;
            }
            if (cmd === 'dvr_schedule') {
                return createdRec;
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<DvrPage />);

        fireEvent.click(await screen.findByRole('radio', { name: /Scheduled/ }));

        fireEvent.change(screen.getByLabelText('Channel name'), {
            target: { value: 'News HD' },
        });
        fireEvent.change(screen.getByLabelText('Stream URL'), {
            target: { value: 'http://127.0.0.1:8080/live/news.m3u8' },
        });
        fireEvent.change(screen.getByLabelText('Programme title (optional)'), {
            target: { value: 'Evening Report' },
        });

        const form = screen.getByRole('form', { name: 'Schedule recording' });
        fireEvent.submit(form);

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'dvr_schedule',
                expect.objectContaining({
                    input: expect.objectContaining({
                        channelName: 'News HD',
                        programTitle: 'Evening Report',
                        source: expect.objectContaining({
                            sourceType: 'm3u',
                            streamUrl: 'http://127.0.0.1:8080/live/news.m3u8',
                        }),
                    }),
                })
            );
        });
    });

    it('shows info fallback notice when ffmpeg is available and error banner only when ffmpeg is missing', async () => {
        let currentTools: MediaToolsStatus = TOOLS_MISSING;
        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string) => {
                if (cmd === 'dvr_list') return [] as T;
                if (cmd === 'media_tools_status') return currentTools as T;
                return undefined as T;
            },
        });

        const { unmount } = render(<DvrPage />);
        expect(
            await screen.findByText(/N_m3u8DL-RE\.exe not found/i)
        ).toBeInTheDocument();
        expect(screen.queryByText(/Missing required media tool/i)).toBeNull();
        unmount();

        currentTools = {
            nM3u8dlRe: { kind: 'n-m3u8dl-re', available: true, path: 'C:\\tools\\N_m3u8DL-RE.exe' },
            ffmpeg: { kind: 'ffmpeg', available: false },
        };
        useDownloadsStore.setState({ toolsStatus: null });
        render(<DvrPage />);
        expect(
            await screen.findByText(/Missing required media tool: ffmpeg\.exe/i)
        ).toBeInTheDocument();
    });

    it('hydrates M3U playlist channels in DvrChannelBrowser, inherits headers, records, and prefills Schedule & Manual dialogs', async () => {
        const m3uSummary: Playlist = {
            _id: 'pl-m3u-1',
            title: 'Synthetic M3U',
            type: 'm3u-url',
            importDate: '2026-01-01T00:00:00Z',
            lastUsage: '2026-01-01T00:00:00Z',
            count: 2,
            autoRefresh: false,
            userAgent: 'PlaylistUA/1.0',
            referrer: 'https://ref.invalid/',
            origin: 'https://origin.invalid',
        };
        const hydratedPlaylist: Playlist = {
            ...m3uSummary,
            items: [
                {
                    id: 'ch-sp1',
                    url: 'http://127.0.0.1:8080/live/sports1.m3u8',
                    name: 'Sports 1 HD',
                    group: { title: 'Sports' },
                    tvg: { id: 'sp1', name: 'Sports 1 HD', url: '', logo: '', rec: '' },
                    http: { referrer: '', 'user-agent': '', origin: '' },
                    radio: 'false',
                },
                {
                    id: 'ch-news',
                    url: 'http://127.0.0.1:8080/live/news24.m3u8',
                    name: 'News 24',
                    group: { title: 'News' },
                    tvg: { id: 'n24', name: 'News 24', url: '', logo: '', rec: '' },
                    http: { referrer: '', 'user-agent': 'ChannelUA/2.0', origin: '' },
                    radio: 'false',
                },
            ],
        };
        useSourcesStore.setState({
            playlists: [m3uSummary],
            activePlaylistId: null,
        });

        const activeRec: RecordingItem = {
            id: 301,
            status: 'recording',
            recorderKind: 'dvr-manual',
            fileSizeBytes: 0,
            channelName: 'Sports 1 HD',
            streamUrl: 'http://127.0.0.1:8080/live/sports1.m3u8',
            sourceItemKey: 'ch-sp1',
            createdAt: '2026-01-01T00:00:00Z',
            updatedAt: '2026-01-01T00:00:00Z',
        };

        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'dvr_list') return [];
            if (cmd === 'media_tools_status') return TOOLS_MISSING;
            if (cmd === 'get_playlist') return hydratedPlaylist;
            if (cmd === 'dvr_start_manual') return activeRec;
            if (cmd === 'dvr_stop') return undefined;
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<DvrPage />);

        expect(await screen.findByText('Sports 1 HD')).toBeInTheDocument();
        expect(screen.getByText('News 24')).toBeInTheDocument();

        // Search filter
        fireEvent.change(screen.getByLabelText('Filter channels…'), {
            target: { value: 'Sports' },
        });
        expect(screen.queryByText('News 24')).toBeNull();
        fireEvent.change(screen.getByLabelText('Filter channels…'), {
            target: { value: '' },
        });
        expect(screen.getByText('News 24')).toBeInTheDocument();

        // 1-click Record with inherited playlist headers
        fireEvent.click(screen.getByRole('button', { name: 'Record Sports 1 HD' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'dvr_start_manual',
                expect.objectContaining({
                    input: expect.objectContaining({
                        channelName: 'Sports 1 HD',
                        streamUrl: 'http://127.0.0.1:8080/live/sports1.m3u8',
                        headers: expect.objectContaining({
                            'User-Agent': 'PlaylistUA/1.0',
                            Referer: 'https://ref.invalid/',
                            Origin: 'https://origin.invalid',
                        }),
                    }),
                })
            );
        });

        // Stop button is shown for active recording
        fireEvent.click(await screen.findByRole('button', { name: 'Stop Sports 1 HD' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('dvr_stop', { recordingId: 301 });
        });

        // Quick-select inside Start manual modal
        fireEvent.click(screen.getByRole('button', { name: 'Record channel' }));
        const dialog = screen.getByRole('dialog');
        const quickSelect = within(dialog).getByLabelText('Quick-select channel');
        fireEvent.change(quickSelect, { target: { value: 'ch-sp1' } });
        expect(within(dialog).getByLabelText('Channel name')).toHaveValue('Sports 1 HD');
        expect(within(dialog).getByLabelText('Stream URL')).toHaveValue(
            'http://127.0.0.1:8080/live/sports1.m3u8'
        );
        fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));

        // Schedule button switches to Scheduled tab and prefills ScheduleDvrForm
        fireEvent.click(screen.getByRole('button', { name: 'Schedule News 24' }));
        const form = await screen.findByRole('form', { name: 'Schedule recording' });
        expect(within(form).getByLabelText('Channel name')).toHaveValue('News 24');
        expect(within(form).getByLabelText('Stream URL')).toHaveValue(
            'http://127.0.0.1:8080/live/news24.m3u8'
        );
    });

    it('supports playlist header inheritance, Stalker create_link resolution, PlaybackTarget recording, and upsertPlaylistLocal auto-select', async () => {
        const playlist: Playlist = {
            _id: 'pl-stalker',
            title: 'Mock Stalker',
            type: 'stalker',
            importDate: '2026-01-01T00:00:00Z',
            lastUsage: '2026-01-01T00:00:00Z',
            count: 2,
            autoRefresh: false,
            userAgent: 'PortalUA/3.0',
            referrer: 'https://portal.invalid/',
            origin: 'https://portal.invalid',
        };

        const m3uItem = m3uChannelToLiveItem(
            {
                id: 'm3u-1',
                url: 'http://mock.invalid/1.ts',
                name: 'Chan 1',
                group: { title: 'Gen' },
                tvg: { id: 'c1', name: 'Chan 1', url: '', logo: '', rec: '' },
                http: { referrer: '', 'user-agent': 'OwnUA/1.0', origin: '' },
                radio: 'false',
            },
            playlist,
            0
        );
        expect(m3uItem.headers).toEqual({
            'User-Agent': 'OwnUA/1.0',
            Referer: 'https://portal.invalid/',
            Origin: 'https://portal.invalid',
        });

        const xtreamItem = contentRowToLiveItem(
            {
                id: 55,
                categoryId: 1,
                title: 'Xtream Live',
                xtreamId: 55,
                type: 'live',
                directSource: 'http://mock.invalid/live/55.ts',
            },
            { ...playlist, type: 'xtream' },
            'Sports',
            0
        );
        expect(xtreamItem.headers).toEqual({
            'User-Agent': 'PortalUA/3.0',
            Referer: 'https://portal.invalid/',
            Origin: 'https://portal.invalid',
        });

        expect(
            mergeLiveChannelHeaders(playlist, { 'user-agent': 'CustomUA/9.0' })
        ).toEqual({
            'user-agent': 'CustomUA/9.0',
            Referer: 'https://portal.invalid/',
            Origin: 'https://portal.invalid',
        });

        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'stalker_create_link') {
                return {
                    streamUrl: 'http://127.0.0.1:8080/stalker/resolved.ts',
                    headers: { 'X-Token': 'abc' },
                };
            }
            if (cmd === 'dvr_start_manual') {
                return {
                    id: 777,
                    status: 'recording',
                    recorderKind: 'dvr-manual',
                    fileSizeBytes: 0,
                    channelName: 'Stalker One',
                    createdAt: '2026-01-01T00:00:00Z',
                    updatedAt: '2026-01-01T00:00:00Z',
                } satisfies RecordingItem;
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        const upsertMock = vi.fn();
        const toastMock = vi.fn();
        await toggleChannelRecording({
            channel: {
                id: 'stalker:pl-stalker:1',
                channelNumber: 1,
                xtreamId: 10,
                playlistId: 'pl-stalker',
                playlistName: 'Mock Stalker',
                sourceType: 'stalker',
                groupTitle: 'Live',
                name: 'Stalker One',
                streamUrl: 'ffmpeg http://portal.invalid/ch/10',
                isRadio: false,
                catchupDays: 0,
            },
            playlist,
            recordings: [],
            upsertRecordingLocal: upsertMock,
            pushToast: toastMock,
            t: (k) => k,
        });

        expect(invokeMock).toHaveBeenCalledWith('stalker_create_link', {
            playlistId: 'pl-stalker',
            mediaType: 'itv',
            cmd: 'ffmpeg http://portal.invalid/ch/10',
        });
        expect(invokeMock).toHaveBeenCalledWith(
            'dvr_start_manual',
            expect.objectContaining({
                input: expect.objectContaining({
                    streamUrl: 'http://127.0.0.1:8080/stalker/resolved.ts',
                    headers: expect.objectContaining({
                        'X-Token': 'abc',
                        'User-Agent': 'PortalUA/3.0',
                    }),
                }),
            })
        );
        expect(upsertMock).toHaveBeenCalledTimes(1);

        // Guard empty/invalid streamUrl
        invokeMock.mockClear();
        await toggleChannelRecording({
            channel: { ...m3uItem, streamUrl: '' },
            playlist,
            recordings: [],
            upsertRecordingLocal: upsertMock,
            pushToast: toastMock,
            t: (k) => k,
        });
        expect(invokeMock).not.toHaveBeenCalled();

        // togglePlaybackTargetRecording
        const target: PlaybackTarget = {
            streamUrl: 'http://127.0.0.1:8080/live/player.ts',
            title: 'Player Chan',
            playlistId: 'pl-stalker',
        };
        await togglePlaybackTargetRecording({
            target,
            playlist,
            recordings: [],
            upsertRecordingLocal: upsertMock,
            pushToast: toastMock,
            t: (k) => k,
        });
        expect(invokeMock).toHaveBeenCalledWith(
            'dvr_start_manual',
            expect.objectContaining({
                input: expect.objectContaining({
                    channelName: 'Player Chan',
                    streamUrl: 'http://127.0.0.1:8080/live/player.ts',
                }),
            })
        );

        // upsertPlaylistLocal auto-selects newly added playlists
        useSourcesStore.getState().upsertPlaylistLocal(playlist);
        expect(useSourcesStore.getState().activePlaylistId).toBe('pl-stalker');
        useSourcesStore.getState().upsertPlaylistLocal({
            ...playlist,
            _id: 'pl-second',
            title: 'Second',
        });
        expect(useSourcesStore.getState().activePlaylistId).toBe('pl-second');
        useSourcesStore.getState().upsertPlaylistLocal({
            ...playlist,
            title: 'Updated First',
        });
        expect(useSourcesStore.getState().activePlaylistId).toBe('pl-second');
    });

    it('surfaces background dvr://status failures as danger toasts in App', async () => {
        const callbacks = new Map<number, (ev: unknown) => void>();
        const listeners = new Map<string, number>();
        let seq = 1;
        (window as unknown as { __TAURI_EVENT_PLUGIN_INTERNALS__: unknown }).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
            unregisterListener: vi.fn(),
        };
        (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
            transformCallback(cb: (ev: unknown) => void) {
                const id = seq++;
                callbacks.set(id, cb);
                return id;
            },
            invoke: vi.fn(async (cmd: string, args: Record<string, unknown> = {}) => {
                if (cmd === 'plugin:event|listen') {
                    listeners.set(String(args.event), Number(args.handler));
                    return seq++;
                }
                return null;
            }),
        };
        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string) => {
                if (cmd === 'get_settings') return DEFAULT_SETTINGS as T;
                if (cmd === 'get_parental_status') {
                    return {
                        enabled: false,
                        unlocked: true,
                        active: false,
                        hasPin: false,
                        relockMinutes: 15,
                    } as T;
                }
                if (cmd === 'consume_pending_open_file') return null as T;
                return [] as T;
            },
        });

        const { unmount } = render(<App renderRouteView={() => <div>Route</div>} />);

        await waitFor(() => {
            expect(listeners.has('dvr://status')).toBe(true);
        });

        act(() => {
            const cbId = listeners.get('dvr://status');
            if (cbId !== undefined) {
                callbacks.get(cbId)?.({
                    payload: {
                        id: 88,
                        status: 'failed',
                        fileSizeBytes: 0,
                        errorMessage: 'Upstream HTTP 503',
                    },
                });
            }
        });

        expect(useToastStore.getState().toasts).toEqual(
            expect.arrayContaining([
                expect.objectContaining({
                    message: 'Upstream HTTP 503',
                    variant: 'danger',
                }),
            ])
        );
        unmount();
        await new Promise((resolve) => setTimeout(resolve, 0));
    });

    it('preserves early dvr://status failures before upsert and avoids cross-playlist name collisions', async () => {
        const { findActiveRecording } = await import('../live/liveRecordingHelper');
        useDvrStore.getState().applyStatusEvent({
            id: 404,
            status: 'failed',
            fileSizeBytes: 0,
            errorMessage: 'Immediate capture error',
        });
        useDvrStore.getState().upsertRecordingLocal({
            id: 404,
            status: 'recording',
            recorderKind: 'dvr-manual',
            fileSizeBytes: 0,
            channelName: 'News One',
            streamUrl: 'http://127.0.0.1:8080/live/pl-a/1.ts',
            sourceItemKey: 'm3u:pl-a:0',
            createdAt: '2026-01-01T00:00:00Z',
            updatedAt: '2026-01-01T00:00:00Z',
        });
        const stored = useDvrStore.getState().recordings.find((r) => r.id === 404);
        expect(stored?.status).toBe('failed');
        expect(stored?.errorMessage).toBe('Immediate capture error');

        const activeRec: RecordingItem = {
            id: 500,
            status: 'recording',
            recorderKind: 'dvr-manual',
            fileSizeBytes: 128,
            channelName: 'Channel One',
            streamUrl: 'http://127.0.0.1:8080/live/pl-a/ch1.ts',
            sourceItemKey: 'm3u:pl-a:0',
            createdAt: '2026-01-01T00:00:00Z',
            updatedAt: '2026-01-01T00:00:00Z',
        };
        expect(
            findActiveRecording([activeRec], {
                sourceItemKey: 'm3u:pl-b:0',
                streamUrl: 'http://127.0.0.1:8080/live/pl-b/ch1.ts',
                channelName: 'Channel One',
            })
        ).toBeUndefined();
        expect(
            findActiveRecording([activeRec], {
                sourceItemKey: 'm3u:pl-a:0',
                streamUrl: 'http://127.0.0.1:8080/live/pl-a/ch1.ts',
                channelName: 'Channel One',
            })?.id
        ).toBe(500);
    });
});
