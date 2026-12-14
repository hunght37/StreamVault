import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useSourcesStore } from '../../state';
import { LiveLayout } from './LiveLayout';
import type { LiveChannelItem } from './types';
import { VirtualizedChannelList } from './VirtualizedChannelList';

function buildChannels(count: number): LiveChannelItem[] {
    const items: LiveChannelItem[] = new Array(count);
    for (let i = 0; i < count; i++) {
        items[i] = {
            id: `ch-${i + 1}`,
            channelNumber: i + 1,
            playlistId: 'pl-1',
            playlistName: 'Mock Playlist',
            sourceType: 'm3u',
            groupTitle: i % 2 === 0 ? 'News' : 'Music',
            name: i % 5 === 0 ? `Radio Station ${i + 1}` : `TV Channel ${i + 1}`,
            streamUrl: `http://mock-stream.local/ch/${i + 1}.ts`,
            isRadio: i % 5 === 0,
            catchupDays: 0,
        };
    }
    return items;
}

describe('VirtualizedChannelList & LiveLayout', () => {
    beforeEach(() => {
        vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(800);
        vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(600);
    });

    afterEach(() => {
        vi.restoreAllMocks();
    });

    it('virtualizes 100,000+ channels into a small DOM window and supports arrow/Enter navigation', () => {
        const channels = buildChannels(100_000);
        const onSelect = vi.fn();
        const onPlay = vi.fn();

        render(
            <VirtualizedChannelList
                channels={channels}
                activeChannelId="ch-1"
                onSelectChannel={onSelect}
                onPlayChannel={onPlay}
            />
        );

        const list = screen.getByTestId('virtualized-channel-list');
        const renderedRows = list.querySelectorAll('[data-index]');
        expect(renderedRows.length).toBeGreaterThan(0);
        expect(renderedRows.length).toBeLessThan(60);
        expect(screen.getByText('Radio Station 1')).toBeInTheDocument();

        fireEvent.keyDown(list, { key: 'ArrowDown' });
        expect(onSelect).toHaveBeenCalledWith(channels[1]);

        fireEvent.keyDown(list, { key: 'Enter' });
        expect(onPlay).toHaveBeenCalledWith(channels[0]);
    });

    it('jumps to direct channel number via 0-9 buffer on timeout or Enter', () => {
        vi.useFakeTimers();
        const channels = buildChannels(200);
        const onSelect = vi.fn();
        const onPlay = vi.fn();

        render(
            <VirtualizedChannelList
                channels={channels}
                activeChannelId="ch-1"
                numberCommitDelayMs={400}
                onSelectChannel={onSelect}
                onPlayChannel={onPlay}
            />
        );

        const list = screen.getByTestId('virtualized-channel-list');
        fireEvent.keyDown(list, { key: '4' });
        fireEvent.keyDown(list, { key: '2' });

        expect(screen.getByTestId('channel-number-buffer')).toHaveTextContent('#42');

        act(() => {
            vi.advanceTimersByTime(450);
        });

        expect(onSelect).toHaveBeenCalledWith(channels[41]);
        expect(onPlay).toHaveBeenCalledWith(channels[41]);
        expect(screen.queryByTestId('channel-number-buffer')).toBeNull();
        vi.useRealTimers();
    });

    it('filters channels when Radio mode toggle is activated in LiveLayout', () => {
        useSourcesStore.setState({ playlists: [], activePlaylistId: null });
        const channels = buildChannels(10);

        render(<LiveLayout channelsOverride={channels} />);

        expect(screen.getByText('TV Channel 2')).toBeInTheDocument();
        expect(screen.getByText('Radio Station 1')).toBeInTheDocument();

        const radioToggle = screen.getByRole('button', { name: 'Radio' });
        fireEvent.click(radioToggle);

        expect(radioToggle).toHaveAttribute('aria-pressed', 'true');
        expect(screen.queryByText('TV Channel 2')).toBeNull();
        expect(screen.getByText('Radio Station 1')).toBeInTheDocument();
    });
});
