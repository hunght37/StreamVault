import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import { DEFAULT_SETTINGS, useSettingsStore, useSourcesStore } from '../../state';
import type { EpgProgram, Playlist } from '../../types';
import type { LiveChannelItem } from '../live/types';
import { EpgPage } from './EpgPage';
import { clampEpgOffsetMinutes, formatEpgClock, resolveProgramRangeSecs } from './epgUtils';
import { ProgramDetailDialog } from './ProgramDetailDialog';

const SAMPLE_CHANNEL: LiveChannelItem = {
    id: 'ch-epg-1',
    channelNumber: 1,
    xtreamId: 10,
    playlistId: 'pl-1',
    playlistName: 'Demo Playlist',
    sourceType: 'm3u',
    groupTitle: 'News',
    name: 'Global News HD',
    streamUrl: 'http://mock-stream.local/news.ts',
    epgChannelId: 'news.hd',
    isRadio: false,
    catchupDays: 3,
    rawChannel: {
        id: 'ch-epg-1',
        url: 'http://mock-stream.local/news.ts',
        name: 'Global News HD',
        group: { title: 'News' },
        tvg: { id: 'news.hd', name: 'Global News HD', url: '', logo: '', rec: '3' },
        catchup: { type: 'shift', days: '3' },
        http: { referrer: '', 'user-agent': '', origin: '' },
        radio: 'false',
    },
};

describe('EPG views & ProgramDetailDialog', () => {
    const nowSecs = Math.floor(Date.now() / 1000);
    const samplePrograms: EpgProgram[] = [
        {
            channel: 'news.hd',
            start: new Date((nowSecs - 1800) * 1000).toISOString(),
            stop: new Date((nowSecs + 1800) * 1000).toISOString(),
            startTimestamp: nowSecs - 1800,
            stopTimestamp: nowSecs + 1800,
            title: 'Evening Headlines',
            desc: 'Live synthetic news broadcast',
        },
        {
            channel: 'news.hd',
            start: new Date((nowSecs + 1800) * 1000).toISOString(),
            stop: new Date((nowSecs + 5400) * 1000).toISOString(),
            startTimestamp: nowSecs + 1800,
            stopTimestamp: nowSecs + 5400,
            title: 'Late Documentary',
            desc: 'Future synthetic documentary',
        },
    ];

    beforeEach(() => {
        vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(960);
        vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(600);
        useSettingsStore.setState({
            settings: {
                ...DEFAULT_SETTINGS,
                epgEnabled: true,
                epgViewMode: 'timeline',
                epgOffsetMinutes: 0,
                epgUrl: ['https://synthetic.example.invalid/guide.xml'],
            },
            loaded: true,
        });
    });

    afterEach(() => {
        vi.restoreAllMocks();
    });

    it('clamps epgOffsetMinutes to -720..=720 and shifts program display times', () => {
        expect(clampEpgOffsetMinutes(-1000)).toBe(-720);
        expect(clampEpgOffsetMinutes(1000)).toBe(720);
        expect(clampEpgOffsetMinutes(90)).toBe(90);

        const base = resolveProgramRangeSecs(samplePrograms[0], 0);
        const shifted = resolveProgramRangeSecs(samplePrograms[0], 60);
        expect(base).not.toBeNull();
        expect(shifted).not.toBeNull();
        expect(shifted!.startSecs - base!.startSecs).toBe(3600);
        expect(formatEpgClock(shifted!.startSecs)).not.toBe(
            formatEpgClock(base!.startSecs)
        );
    });

    it('renders EPG timeline and switches to list view with offset & XMLTV import', async () => {
        const invokeMock = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
            if (cmd === 'get_epg_programs') {
                return samplePrograms;
            }
            if (cmd === 'import_xmltv') {
                return { totalChannels: 12, totalPrograms: 240 };
            }
            if (cmd === 'update_settings') {
                return args?.settings ?? DEFAULT_SETTINGS;
            }
            if (cmd === 'get_epg_channels') {
                return [
                    {
                        id: 'news.hd',
                        displayName: [{ lang: 'en', value: 'News HD XMLTV' }],
                        icon: [],
                        url: [],
                    },
                ];
            }
            return null;
        });

        setTauriInvokeDriver({
            invoke: invokeMock as <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>,
        });

        render(<EpgPage channels={[SAMPLE_CHANNEL]} />);

        await waitFor(() => {
            expect(screen.getByText('Evening Headlines')).toBeInTheDocument();
        });

        // Switch to List view
        fireEvent.click(screen.getByRole('radio', { name: 'List' }));
        expect(screen.getByTestId('epg-list-scroll')).toBeInTheDocument();

        // Update EPG offset
        const offsetInput = screen.getByLabelText('EPG time offset');
        fireEvent.change(offsetInput, { target: { value: '60' } });
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'update_settings',
                expect.objectContaining({
                    settings: expect.objectContaining({ epgOffsetMinutes: 60 }),
                })
            );
        });

        // Trigger XMLTV import
        fireEvent.click(screen.getByRole('button', { name: 'EPG import' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'import_xmltv',
                expect.objectContaining({
                    url: 'https://synthetic.example.invalid/guide.xml',
                })
            );
        });
    });

    it('triggers catch-up .ts download and DVR scheduling from ProgramDetailDialog', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'download_enqueue') {
                return { id: 1, status: 'queued' };
            }
            if (cmd === 'dvr_schedule') {
                return {
                    id: 7,
                    status: 'scheduled',
                    recorderKind: 'dvr-scheduled',
                    fileSizeBytes: 0,
                    channelName: 'Global News HD',
                    createdAt: '2026-01-01T00:00:00Z',
                    updatedAt: '2026-01-01T00:00:00Z',
                };
            }
            return null;
        });
        setTauriInvokeDriver({
            invoke: invokeMock as <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>,
        });

        render(
            <ProgramDetailDialog
                open={true}
                channel={SAMPLE_CHANNEL}
                program={samplePrograms[0]}
                offsetMinutes={0}
                onClose={() => {}}
                onPlayCatchup={() => {}}
            />
        );

        fireEvent.click(
            screen.getByRole('button', { name: 'Download programme (.ts)' })
        );
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'download_enqueue',
                expect.objectContaining({
                    input: expect.objectContaining({
                        contentType: 'catchup',
                    }),
                })
            );
        });

        fireEvent.click(
            screen.getByRole('button', { name: 'Schedule recording' })
        );
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'dvr_schedule',
                expect.objectContaining({
                    input: expect.objectContaining({
                        channelName: 'Global News HD',
                        programTitle: 'Evening Headlines',
                    }),
                })
            );
        });
    });

    it('stabilizes get_epg_programs fetches with active playlist channels without infinite re-renders and refreshes after XMLTV import', async () => {
        const activePlaylist: Playlist = {
            _id: 'pl-epg-active',
            title: 'Active EPG Source',
            type: 'm3u-text',
            importDate: '2026-01-01T00:00:00Z',
            lastUsage: '2026-01-01T00:00:00Z',
            count: 2,
            autoRefresh: false,
            items: [
                {
                    id: 'ch-1',
                    url: 'http://mock-stream.local/1.ts',
                    name: 'Channel One',
                    group: { title: 'News' },
                    tvg: { id: 'ch1.epg', name: 'Channel One', url: '', logo: '', rec: '' },
                    http: { referrer: '', 'user-agent': '', origin: '' },
                    radio: 'false',
                },
                {
                    id: 'ch-2',
                    url: 'http://mock-stream.local/2.ts',
                    name: 'Channel Two',
                    group: { title: 'Sports' },
                    tvg: { id: 'ch2.epg', name: 'Channel Two', url: '', logo: '', rec: '' },
                    http: { referrer: '', 'user-agent': '', origin: '' },
                    radio: 'false',
                },
            ],
        };
        useSourcesStore.setState({
            playlists: [activePlaylist],
            activePlaylistId: activePlaylist._id,
        });

        let programFetchCount = 0;
        const invokeMock = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
            if (cmd === 'get_epg_programs') {
                programFetchCount += 1;
                if (args?.channelId === 'ch1.epg') {
                    return samplePrograms;
                }
                return [];
            }
            if (cmd === 'import_xmltv') {
                return { totalChannels: 2, totalPrograms: 4 };
            }
            return null;
        });

        setTauriInvokeDriver({
            invoke: invokeMock as <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>,
        });

        render(<EpgPage />);

        await waitFor(() => {
            expect(screen.getByText('Evening Headlines')).toBeInTheDocument();
        });

        // Give React a couple ticks to prove no infinite loop is spinning
        await new Promise((resolve) => setTimeout(resolve, 60));
        expect(programFetchCount).toBe(2);

        // Toggling "Only with EPG" must not re-fetch programs
        fireEvent.click(screen.getByLabelText('Only with EPG'));
        await new Promise((resolve) => setTimeout(resolve, 30));
        expect(programFetchCount).toBe(2);

        // XMLTV import increments reload token and triggers one clean refresh
        fireEvent.click(screen.getByRole('button', { name: 'EPG import' }));
        await waitFor(() => {
            expect(programFetchCount).toBe(4);
        });
    });

    it('imports XMLTV from local file path and pasted XML text via EpgImportControls', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            if (cmd === 'get_epg_programs') {
                return samplePrograms;
            }
            if (cmd === 'import_xmltv_file' || cmd === 'import_xmltv_text') {
                return { totalChannels: 3, totalPrograms: 12 };
            }
            return null;
        });
        setTauriInvokeDriver({
            invoke: invokeMock as <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>,
        });

        render(<EpgPage channels={[SAMPLE_CHANNEL]} />);

        await waitFor(() => {
            expect(screen.getByText('Evening Headlines')).toBeInTheDocument();
        });

        // Switch to Local file mode
        fireEvent.click(screen.getByRole('radio', { name: 'Local file' }));
        // Browse button is guarded safely when __TAURI_INTERNALS__ is absent
        fireEvent.click(screen.getByRole('button', { name: 'Browse files' }));

        fireEvent.change(screen.getByLabelText('XMLTV file path'), {
            target: { value: 'C:\\Guides\\guide.xml' },
        });
        fireEvent.click(screen.getByRole('button', { name: 'EPG import' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'import_xmltv_file',
                expect.objectContaining({
                    filePath: 'C:\\Guides\\guide.xml',
                    operationId: expect.any(String),
                })
            );
        });

        // Switch to Paste XML mode
        fireEvent.click(screen.getByRole('radio', { name: 'Paste XML' }));
        const xmlArea = screen.getByLabelText('XMLTV content');
        expect(xmlArea).toHaveAttribute('data-selectable', 'true');
        fireEvent.change(screen.getByLabelText('Source label (optional)'), {
            target: { value: 'Custom Guide' },
        });
        fireEvent.change(xmlArea, { target: { value: '<tv></tv>' } });
        fireEvent.click(screen.getByRole('button', { name: 'EPG import' }));

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'import_xmltv_text',
                expect.objectContaining({
                    text: '<tv></tv>',
                    sourceLabel: 'Custom Guide',
                    operationId: expect.any(String),
                })
            );
        });
    });
});
