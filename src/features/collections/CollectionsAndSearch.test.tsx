import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import {
    DEFAULT_SETTINGS,
    useNavigationStore,
    usePlayerStore,
    useSettingsStore,
} from '../../state';
import type { FavoriteRow, GlobalSearchResult } from '../../types';
import { GlobalFavoritesPage } from './GlobalFavoritesPage';
import { GlobalSearchPage } from './GlobalSearchPage';

const MOCK_FAVORITES: FavoriteRow[] = [
    {
        favoriteId: 10,
        id: 101,
        playlistId: 'pl-1',
        playlistName: 'Synthetic IPTV',
        xtreamId: 1001,
        type: 'live',
        title: 'Alpha News HD',
        identityConflict: false,
        position: 0,
    },
    {
        favoriteId: 11,
        id: 102,
        playlistId: 'pl-1',
        playlistName: 'Synthetic IPTV',
        xtreamId: 1002,
        type: 'movie',
        title: 'Beta Cinema',
        identityConflict: false,
        position: 1,
    },
];

describe('CollectionsAndSearch', () => {
    beforeEach(() => {
        localStorage.clear();
        useSettingsStore.setState({ settings: DEFAULT_SETTINGS, loaded: true });
        useNavigationStore.setState({ searchQuery: '' });
        usePlayerStore.setState({ playbackTarget: null, playerOpen: false });
    });

    it('filters and reorders favorites via reorder_favorites IPC', async () => {
        const invokeMock = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
            if (cmd === 'list_favorites') {
                const contentType = args?.contentType as string | undefined;
                return contentType
                    ? MOCK_FAVORITES.filter((f) => f.type === contentType)
                    : MOCK_FAVORITES;
            }
            if (cmd === 'reorder_favorites') {
                return undefined;
            }
            return [];
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<GlobalFavoritesPage />);

        expect(await screen.findByText('Alpha News HD')).toBeInTheDocument();
        expect(screen.getByText('Beta Cinema')).toBeInTheDocument();

        fireEvent.click(screen.getByLabelText('Move Beta Cinema up'));

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'reorder_favorites',
                expect.objectContaining({
                    updates: expect.arrayContaining([
                        expect.objectContaining({ favoriteId: 11, position: 0 }),
                        expect.objectContaining({ favoriteId: 10, position: 1 }),
                    ]),
                })
            );
        });

        fireEvent.click(screen.getByRole('radio', { name: 'Movies' }));
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith(
                'list_favorites',
                expect.objectContaining({ contentType: 'movie' })
            );
        });
    });

    it('runs global_search with pagination and plays selected result', async () => {
        const pageZero: GlobalSearchResult[] = Array.from({ length: 24 }, (_, idx) => ({
            sourceType: 'xtream',
            contentType: 'movie',
            playlistId: 'pl-1',
            playlistName: 'Synthetic IPTV',
            id: `item-${idx}`,
            contentId: 200 + idx,
            xtreamId: 300 + idx,
            title: idx === 0 ? 'İnşaat Belgeseli' : `Sample Film ${idx}`,
        }));
        const pageOne: GlobalSearchResult[] = [
            {
                sourceType: 'm3u',
                contentType: 'live',
                playlistId: 'pl-2',
                playlistName: 'Local M3U',
                id: 'item-25',
                title: 'Page Two Channel',
                streamUrl: 'http://127.0.0.1:8080/live/page2.m3u8',
            },
        ];

        const invokeMock = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
            if (cmd === 'global_search') {
                const options = args?.options as { offset?: number };
                return options?.offset === 24 ? pageOne : pageZero;
            }
            return [];
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<GlobalSearchPage />);

        const input = screen.getByRole('searchbox');
        fireEvent.change(input, { target: { value: 'İnşaat' } });

        expect(await screen.findByText('İnşaat Belgeseli')).toBeInTheDocument();

        fireEvent.click(screen.getByRole('button', { name: 'Next' }));
        expect(await screen.findByText('Page Two Channel')).toBeInTheDocument();
        expect(invokeMock).toHaveBeenCalledWith(
            'global_search',
            expect.objectContaining({
                options: expect.objectContaining({
                    searchTerm: 'İnşaat',
                    limit: 24,
                    offset: 24,
                }),
            })
        );

        fireEvent.click(screen.getByLabelText('Play Page Two Channel'));
        expect(usePlayerStore.getState().playbackTarget?.title).toBe('Page Two Channel');
    });
});
