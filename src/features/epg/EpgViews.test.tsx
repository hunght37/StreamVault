import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import { DEFAULT_SETTINGS, useSettingsStore } from '../../state';
import type { EpgProgram } from '../../types';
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
});
