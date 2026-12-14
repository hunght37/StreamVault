import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import {
    useDownloadsStore,
    useDvrStore,
    useNavigationStore,
    useSourcesStore,
} from '../../state';
import type { DownloadItem, MediaToolsStatus, RecordingItem } from '../../types';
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
});
