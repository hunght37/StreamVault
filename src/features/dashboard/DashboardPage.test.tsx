import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import {
    DEFAULT_SETTINGS,
    useSettingsStore,
    useSourcesStore,
} from '../../state';
import type { Playlist, Settings } from '../../types';
import { DashboardPage } from './DashboardPage';

const MOCK_PLAYLIST: Playlist = {
    _id: 'pl-1',
    title: 'Synthetic Source',
    type: 'xtream',
    importDate: '2026-01-01T00:00:00Z',
    lastUsage: '2026-01-02T00:00:00Z',
    count: 25,
    autoRefresh: false,
};

function setupIpcMock(savedSettingsRef: { current: Settings | null }) {
    setTauriInvokeDriver({
        invoke: vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
            switch (cmd) {
                case 'list_continue_watching':
                    return [
                        {
                            id: 1,
                            playlistId: 'pl-1',
                            playlistName: 'Synthetic Source',
                            contentXtreamId: 101,
                            contentType: 'vod',
                            positionSeconds: 600,
                            durationSeconds: 3600,
                            title: 'Synthetic Movie',
                        },
                    ];
                case 'list_favorites':
                    return [
                        {
                            favoriteId: 1,
                            playlistId: 'pl-1',
                            playlistName: 'Synthetic Source',
                            xtreamId: 201,
                            type: 'live',
                            title: 'Live News HD',
                            identityConflict: false,
                            position: 0,
                        },
                        {
                            favoriteId: 2,
                            playlistId: 'pl-1',
                            playlistName: 'Synthetic Source',
                            xtreamId: 202,
                            type: 'movie',
                            title: 'Fav Feature Film',
                            identityConflict: false,
                            position: 1,
                        },
                    ];
                case 'list_recently_viewed':
                    return [
                        {
                            id: 301,
                            categoryId: 1,
                            playlistId: 'pl-1',
                            playlistName: 'Synthetic Source',
                            xtreamId: 301,
                            type: 'live',
                            title: 'Recent Live Channel',
                        },
                    ];
                case 'get_xtream_recently_added':
                    return [
                        {
                            id: 401,
                            categoryId: 2,
                            playlistId: 'pl-1',
                            playlistName: 'Synthetic Source',
                            xtreamId: 401,
                            type: 'movie',
                            title: 'New Xtream Release',
                            tmdbId: 999,
                        },
                    ];
                case 'tmdb_trending':
                    return [{ id: 501, title: 'Trending Sci-Fi', release_date: '2026-02-01' }];
                case 'tmdb_recommendations':
                    return [{ id: 601, title: 'Recommended Drama', release_date: '2026-03-01' }];
                case 'update_settings': {
                    const next = (args?.settings ?? DEFAULT_SETTINGS) as Settings;
                    savedSettingsRef.current = next;
                    return next;
                }
                default:
                    return null;
            }
        }) as <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>,
    });
}

describe('DashboardPage', () => {
    beforeEach(() => {
        useSourcesStore.setState({
            playlists: [MOCK_PLAYLIST],
            activePlaylistId: 'pl-1',
        });
        useSettingsStore.setState({
            settings: {
                ...DEFAULT_SETTINGS,
                tmdb: { enabled: true, apiKey: 'synthetic-key' },
            },
            loaded: true,
        });
    });

    it('renders all 9 dashboard rails when enabled in settings.dashboardRails', async () => {
        const savedRef = { current: null as Settings | null };
        setupIpcMock(savedRef);

        const { container } = render(<DashboardPage />);

        await waitFor(() => {
            expect(screen.getByText('Fav Feature Film')).toBeInTheDocument();
            expect(screen.getByText('Trending Sci-Fi')).toBeInTheDocument();
            expect(screen.getByText('Recommended Drama')).toBeInTheDocument();
        });

        const expectedRails = [
            'hero',
            'continueWatching',
            'liveFavorites',
            'recentlyWatchedLive',
            'favoriteMoviesAndSeries',
            'recentSources',
            'xtreamRecentlyAdded',
            'tmdbTrending',
            'tmdbRecommendations',
        ];

        for (const rail of expectedRails) {
            expect(container.querySelector(`[data-rail="${rail}"]`)).not.toBeNull();
        }
    });

    it('hides disabled rails and persists rail toggles via customize dialog', async () => {
        const savedRef = { current: null as Settings | null };
        setupIpcMock(savedRef);

        useSettingsStore.setState({
            settings: {
                ...DEFAULT_SETTINGS,
                tmdb: { enabled: true, apiKey: 'synthetic-key' },
                dashboardRails: {
                    ...DEFAULT_SETTINGS.dashboardRails,
                    hero: false,
                    tmdbTrending: false,
                    recentSources: false,
                },
            },
            loaded: true,
        });

        const { container } = render(<DashboardPage />);

        await waitFor(() => {
            expect(screen.getByText('Fav Feature Film')).toBeInTheDocument();
        });

        expect(container.querySelector('[data-rail="hero"]')).toBeNull();
        expect(container.querySelector('[data-rail="tmdbTrending"]')).toBeNull();
        expect(container.querySelector('[data-rail="recentSources"]')).toBeNull();
        expect(container.querySelector('[data-rail="continueWatching"]')).not.toBeNull();

        fireEvent.click(screen.getByRole('button', { name: 'Dashboard' }));
        const heroCheckbox = screen.getByLabelText('Hero banner') as HTMLInputElement;
        expect(heroCheckbox.checked).toBe(false);

        fireEvent.click(heroCheckbox);
        fireEvent.click(screen.getByRole('button', { name: 'Save changes' }));

        await waitFor(() => {
            expect(savedRef.current?.dashboardRails.hero).toBe(true);
        });
    });
});
