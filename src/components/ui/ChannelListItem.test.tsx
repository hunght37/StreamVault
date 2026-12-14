import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { ChannelListItem } from './ChannelListItem';

describe('ChannelListItem', () => {
    it('renders regular 68px row with EPG progress and badges', () => {
        const onToggleFavorite = vi.fn();
        const { container } = render(
            <ChannelListItem
                name="News One HD"
                channelNumber={12}
                programTitle="Evening Bulletin"
                startTime="20:00"
                endTime="21:00"
                progressPercent={45}
                isFavorite={true}
                catchupDays={7}
                isRecording={true}
                active={true}
                onToggleFavorite={onToggleFavorite}
            />
        );

        const row = container.firstElementChild as HTMLElement;
        expect(row).toHaveAttribute('data-compact', 'false');
        expect(row).toHaveAttribute('data-active', 'true');
        expect(row.className).toContain('h-[68px]');
        expect(row.className).toContain('sv-selected-surface');

        expect(screen.getByText('12')).toBeInTheDocument();
        expect(screen.getByText('News One HD')).toBeInTheDocument();
        expect(screen.getByText('Evening Bulletin')).toBeInTheDocument();
        expect(screen.getByText('20:00')).toBeInTheDocument();
        expect(screen.getByText('21:00')).toBeInTheDocument();
        expect(screen.getByText('REC')).toBeInTheDocument();
        expect(screen.getByText('7d')).toBeInTheDocument();

        const favBtn = screen.getByRole('button', { name: /favorites/i });
        fireEvent.click(favBtn);
        expect(onToggleFavorite).toHaveBeenCalledTimes(1);
    });

    it('renders compact 52px row hiding EPG program timeline', () => {
        const { container } = render(
            <ChannelListItem
                name="Ambient FM"
                isRadio={true}
                compact={true}
                programTitle="Should stay hidden in compact"
                progressPercent={60}
            />
        );

        const row = container.firstElementChild as HTMLElement;
        expect(row).toHaveAttribute('data-compact', 'true');
        expect(row.className).toContain('h-[52px]');
        expect(screen.getByText('Ambient FM')).toBeInTheDocument();
        expect(
            screen.queryByText('Should stay hidden in compact')
        ).not.toBeInTheDocument();
    });
});
