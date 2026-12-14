import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import {
    DEFAULT_SETTINGS,
    useParentalStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type {
    CategoryRow,
    ContentRow,
    Playlist,
    StalkerSeriesCatalog,
    VodAlternativeSource,
} from '../../types';
import { CatalogGrid } from './CatalogGrid';
import { MultiSourceMenu } from './MultiSourceMenu';
import { SeriesDetailPage } from './SeriesDetailPage';

const MOCK_PLAYLIST: Playlist = {
    _id: 'pl-xtream-1',
    title: 'Synthetic Xtream',
    type: 'xtream',
    importDate: '2026-01-01T00:00:00Z',
    lastUsage: '2026-01-01T00:00:00Z',
    count: 24,
    autoRefresh: false,
    serverUrl: 'http://127.0.0.1:4100',
    username: 'demo-user',
    password: 'demo-password',
};

const MOCK_STALKER_PLAYLIST: Playlist = {
    _id: 'pl-stalker-1',
    title: 'Synthetic Stalker',
    type: 'stalker',
    importDate: '2026-01-01T00:00:00Z',
    lastUsage: '2026-01-01T00:00:00Z',
    count: 10,
    autoRefresh: false,
    portalUrl: 'http://127.0.0.1:4200/portal.php',
    macAddress: '00:1A:79:11:22:33',
};

const MOCK_CATEGORIES: CategoryRow[] = [
    {
        id: 10,
        playlistId: 'pl-xtream-1',
        name: 'Sci-Fi',
        type: 'movies',
        xtreamId: 10,
        hidden: false,
        locked: false,
    },
    {
        id: 20,
        playlistId: 'pl-xtream-1',
        name: 'Drama',
        type: 'movies',
        xtreamId: 20,
        hidden: false,
        locked: false,
    },
];

const MOCK_MOVIES: ContentRow[] = Array.from({ length: 12 }, (_, idx) => ({
    id: idx + 1,
    categoryId: idx < 6 ? 10 : 20,
    title: `Synthetic Movie ${idx + 1}`,
    rating: '8.2',
    releaseYear: 2025,
    posterUrl: `http://127.0.0.1:4100/poster/${idx + 1}.jpg`,
    tmdbId: 1000 + idx,
    xtreamId: 500 + idx,
    type: 'movie',
}));

describe('VOD & Series UI', () => {
    beforeEach(() => {
        useSettingsStore.setState({
            settings: { ...DEFAULT_SETTINGS, coverSize: 'medium', showCoverTitles: true },
            loaded: true,
        });
        useSourcesStore.setState({
            playlists: [MOCK_PLAYLIST, MOCK_STALKER_PLAYLIST],
            activePlaylistId: MOCK_PLAYLIST._id,
        });
        usePlayerStore.setState({ playbackTarget: null, playerOpen: false });
        useToastStore.getState().clearToasts();
    });

    it('renders virtualized multi-column CatalogGrid and toggles showCoverTitles', async () => {
        const invokeCalls: Array<{ cmd: string; args?: Record<string, unknown> }> = [];
        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                invokeCalls.push({ cmd, args });
                if (cmd === 'get_categories') {
                    return MOCK_CATEGORIES as T;
                }
                if (cmd === 'get_content_page') {
                    const query = args?.query as { categoryId?: number };
                    const filtered = query?.categoryId
                        ? MOCK_MOVIES.filter((m) => m.categoryId === query.categoryId)
                        : MOCK_MOVIES;
                    return {
                        items: filtered,
                        total: filtered.length,
                        offset: 0,
                        limit: 120,
                    } as T;
                }
                if (cmd === 'update_settings') {
                    return args?.settings as T;
                }
                return null as T;
            },
        });

        render(<CatalogGrid catalogType="movie" />);

        await waitFor(() => {
            expect(screen.getByTestId('vod-virtual-grid')).toBeInTheDocument();
        });

        const grid = screen.getByTestId('vod-virtual-grid');
        expect(Number(grid.getAttribute('data-columns'))).toBeGreaterThanOrEqual(2);
        expect(screen.getByText('Synthetic Movie 1')).toBeInTheDocument();
        expect(screen.getByText('Synthetic Movie 8')).toBeInTheDocument();

        // Filter by category
        fireEvent.click(screen.getByRole('button', { name: 'Sci-Fi' }));
        await waitFor(() => {
            expect(screen.queryByText('Synthetic Movie 8')).not.toBeInTheDocument();
        });

        // Toggle showCoverTitles off via RefineMenu
        const titleToggle = screen.getByRole('button', {
            name: /show titles under covers/i,
        });
        fireEvent.click(titleToggle);

        await waitFor(() => {
            expect(useSettingsStore.getState().settings.showCoverTitles).toBe(false);
        });
        expect(document.querySelector('.cover-title-overlay')).toBeInTheDocument();
    });

    it('switches season tabs and preserves Stalker Season 0 Extras & seasonUnknown', async () => {
        const stalkerCatalog: StalkerSeriesCatalog = {
            mode: 'vod-lazy-series',
            seasons: [
                {
                    id: 'season-0',
                    videoId: '999',
                    name: 'Extras',
                    seasonNumber: 0,
                    seasonKey: '0',
                    episodes: [
                        {
                            id: 'ep-extra-1',
                            episodeNum: 1,
                            seasonNumber: 0,
                            seasonKey: '0',
                            title: 'Behind the Scenes',
                            customSid: 'vod-series',
                            seasonUnknown: false,
                        },
                    ],
                },
                {
                    id: 'season-1',
                    videoId: '999',
                    name: 'Season 1',
                    seasonNumber: 1,
                    seasonKey: '1',
                    episodes: [
                        {
                            id: 'ep-s1-1',
                            episodeNum: 1,
                            seasonNumber: 1,
                            seasonKey: '1',
                            title: 'Pilot',
                            customSid: 'vod-series',
                            seasonUnknown: true,
                        },
                    ],
                },
            ],
        };

        const resolveSpy = vi.fn(async () => ({
            streamUrl: 'http://127.0.0.1:4200/stream/ep1.ts',
            headers: { 'User-Agent': 'MAG250' },
        }));

        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                if (cmd === 'stalker_get_seasons') {
                    return stalkerCatalog as T;
                }
                if (cmd === 'list_favorites') {
                    return [] as T;
                }
                if (cmd === 'get_playback_position') {
                    if (args?.contentXtreamId === 1) {
                        return {
                            id: 1,
                            playlistId: MOCK_STALKER_PLAYLIST._id,
                            contentXtreamId: 1,
                            contentType: 'episode',
                            positionSeconds: 185,
                            durationSeconds: 1200,
                        } as T;
                    }
                    return null as T;
                }
                if (cmd === 'stalker_resolve_episode') {
                    return (await resolveSpy()) as T;
                }
                return null as T;
            },
        });

        const seriesRow: ContentRow = {
            id: 77,
            categoryId: 1,
            title: 'Synthetic Anthology',
            xtreamId: 999,
            type: 'series',
            directSource: '999',
        };

        render(
            <SeriesDetailPage item={seriesRow} playlist={MOCK_STALKER_PLAYLIST} />
        );

        const extrasTab = await screen.findByRole('tab', { name: /Extras/i });
        expect(extrasTab).toHaveAttribute('data-season-number', '0');
        expect(screen.getByText('Behind the Scenes')).toBeInTheDocument();

        const season1Tab = screen.getByRole('tab', { name: /Season 1/i });
        expect(season1Tab).toHaveAttribute('data-season-unknown', 'true');
        fireEvent.click(season1Tab);

        expect(await screen.findByText('Pilot')).toBeInTheDocument();
        expect(screen.getByTestId('resume-badge-ep-s1-1')).toBeInTheDocument();

        fireEvent.click(screen.getByRole('button', { name: 'Play' }));
        await waitFor(() => {
            expect(resolveSpy).toHaveBeenCalledTimes(1);
            expect(usePlayerStore.getState().playerOpen).toBe(true);
            expect(usePlayerStore.getState().playbackTarget?.streamUrl).toBe(
                'http://127.0.0.1:4200/stream/ep1.ts'
            );
        });
    });

    it('loads alternatives and pins/unpins VOD sources in MultiSourceMenu', async () => {
        const alternatives: VodAlternativeSource[] = [
            {
                playlistId: 'pl-xtream-2',
                playlistTitle: 'Backup Xtream',
                contentId: 88,
                xtreamId: 880,
                title: 'Synthetic Movie 1',
            },
        ];
        const pinCalls: Array<Record<string, unknown>> = [];
        const clearCalls: Array<Record<string, unknown>> = [];

        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                if (cmd === 'get_vod_alternatives') {
                    return alternatives as T;
                }
                if (cmd === 'pin_vod_source') {
                    pinCalls.push(args ?? {});
                    return ['tmdb:1001'] as T;
                }
                if (cmd === 'clear_vod_source_pin') {
                    clearCalls.push(args ?? {});
                    return undefined as T;
                }
                return null as T;
            },
        });

        render(
            <MultiSourceMenu
                title="Synthetic Movie 1"
                tmdbId={1001}
                year={2025}
                currentPlaylistId="pl-xtream-1"
                currentContentId={1}
                currentPlaylistTitle="Synthetic Xtream"
                currentPortalType="xtream"
            />
        );

        const trigger = await screen.findByRole('button', {
            name: /Alternative sources \(2\)/i,
        });
        fireEvent.click(trigger);

        const pinItem = await screen.findByRole('menuitem', {
            name: 'Pin as primary source (Backup Xtream)',
        });
        fireEvent.click(pinItem);

        await waitFor(() => {
            expect(pinCalls).toHaveLength(1);
            expect(pinCalls[0]).toMatchObject({
                tmdbId: 1001,
                playlistId: 'pl-xtream-2',
                contentId: 88,
            });
        });

        // Re-open menu to clear pin
        fireEvent.click(
            screen.getByRole('button', { name: /Alternative sources \(2\)/i })
        );
        const unpinItem = await screen.findByRole('menuitem', {
            name: 'Unpin source',
        });
        fireEvent.click(unpinItem);

        await waitFor(() => {
            expect(clearCalls).toHaveLength(1);
        });
    });

    it('refetches categories and content when parental lock status changes and resets locked selection', async () => {
        useParentalStore.setState({
            status: {
                enabled: true,
                unlocked: false,
                active: true,
                hasPin: true,
                relockMinutes: 15,
            },
        });

        const lockedCategory: CategoryRow = {
            id: 30,
            playlistId: 'pl-xtream-1',
            name: 'Locked Vault',
            type: 'movies',
            xtreamId: 30,
            hidden: false,
            locked: true,
        };
        const lockedMovie: ContentRow = {
            id: 99,
            categoryId: 30,
            title: 'Restricted Feature',
            xtreamId: 990,
            type: 'movie',
        };

        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => {
                const isLocked = useParentalStore.getState().status.active;
                if (cmd === 'get_categories') {
                    return (
                        isLocked
                            ? MOCK_CATEGORIES
                            : [...MOCK_CATEGORIES, lockedCategory]
                    ) as T;
                }
                if (cmd === 'get_content_page') {
                    const query = args?.query as { categoryId?: number };
                    const pool = isLocked
                        ? MOCK_MOVIES
                        : [...MOCK_MOVIES, lockedMovie];
                    const filtered = query?.categoryId
                        ? pool.filter((m) => m.categoryId === query.categoryId)
                        : pool;
                    return {
                        items: filtered,
                        total: filtered.length,
                        offset: 0,
                        limit: 120,
                    } as T;
                }
                return null as T;
            },
        });

        render(<CatalogGrid catalogType="movie" />);

        await waitFor(() => {
            expect(screen.getByText('Synthetic Movie 1')).toBeInTheDocument();
        });
        expect(screen.queryByRole('button', { name: 'Locked Vault' })).not.toBeInTheDocument();

        // Unlock parental lock -> Locked Vault appears and can be selected
        act(() => {
            useParentalStore.setState({
                status: {
                    enabled: true,
                    unlocked: true,
                    active: false,
                    hasPin: true,
                    relockMinutes: 15,
                },
            });
        });

        const lockedBtn = await screen.findByRole('button', { name: 'Locked Vault' });
        fireEvent.click(lockedBtn);
        expect(await screen.findByText('Restricted Feature')).toBeInTheDocument();

        // Re-lock parental lock -> Locked Vault disappears, selectedCategoryId resets to All
        act(() => {
            useParentalStore.setState({
                status: {
                    enabled: true,
                    unlocked: false,
                    active: true,
                    hasPin: true,
                    relockMinutes: 15,
                },
            });
        });

        await waitFor(() => {
            expect(
                screen.queryByRole('button', { name: 'Locked Vault' })
            ).not.toBeInTheDocument();
            expect(screen.queryByText('Restricted Feature')).not.toBeInTheDocument();
            expect(screen.getByText('Synthetic Movie 1')).toBeInTheDocument();
        });
    });
});
