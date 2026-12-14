import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setI18nLanguage } from '../../i18n';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import {
    DEFAULT_SETTINGS,
    useParentalStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { Playlist } from '../../types';
import { GlobalSearchPage } from '../collections/GlobalSearchPage';
import { DashboardPage } from '../dashboard/DashboardPage';
import { LiveLayout } from '../live/LiveLayout';
import { ParentalSection } from '../settings/sections/ParentalSection';

const TEST_PLAYLIST: Playlist = {
    _id: 'pl-parental',
    title: 'Parental Test Source',
    type: 'xtream',
    importDate: '2026-01-01T00:00:00Z',
    lastUsage: '2026-01-01T00:00:00Z',
    count: 2,
    autoRefresh: false,
};

describe('Gate 2 Regression: Parental Lock Reactivity & i18n', () => {
    beforeEach(async () => {
        vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(800);
        vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(600);
        await setI18nLanguage('en');
        useSettingsStore.setState({ settings: { ...DEFAULT_SETTINGS }, loaded: true });
        useSourcesStore.setState({
            playlists: [TEST_PLAYLIST],
            activePlaylistId: TEST_PLAYLIST._id,
        });
        useParentalStore.setState({
            status: {
                enabled: true,
                unlocked: true,
                active: false,
                hasPin: true,
                relockMinutes: 15,
            },
            pinDialogOpen: false,
            lastActivityAt: Date.now(),
        });
        useToastStore.setState({ toasts: [] });
    });

    afterEach(() => {
        vi.restoreAllMocks();
        setTauriInvokeDriver(null);
    });

    it('refreshes LiveLayout channels when parental lock becomes active', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            const locked = useParentalStore.getState().status.active;
            if (cmd === 'get_categories') {
                return locked
                    ? [{ id: 1, playlistId: 'pl-parental', name: 'News', type: 'live', xtreamId: 1, hidden: false, locked: false }]
                    : [
                          { id: 1, playlistId: 'pl-parental', name: 'News', type: 'live', xtreamId: 1, hidden: false, locked: false },
                          { id: 2, playlistId: 'pl-parental', name: 'Adult', type: 'live', xtreamId: 2, hidden: false, locked: true },
                      ];
            }
            if (cmd === 'get_content_page') {
                return {
                    items: locked
                        ? [{ id: 10, categoryId: 1, title: 'World News', xtreamId: 10, type: 'live' }]
                        : [
                              { id: 10, categoryId: 1, title: 'World News', xtreamId: 10, type: 'live' },
                              { id: 20, categoryId: 2, title: 'Locked Late Night', xtreamId: 20, type: 'live' },
                          ],
                    total: locked ? 1 : 2,
                };
            }
            if (cmd === 'list_favorites' || cmd === 'get_now_playing_batch') {
                return [];
            }
            return [];
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<LiveLayout />);

        expect(await screen.findByText('Locked Late Night')).toBeInTheDocument();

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
            expect(screen.queryByText('Locked Late Night')).not.toBeInTheDocument();
        });
    });

    it('refreshes DashboardPage rails when parental lock becomes active', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            const locked = useParentalStore.getState().status.active;
            if (cmd === 'list_favorites') {
                return locked
                    ? []
                    : [
                          {
                              favoriteId: 1,
                              id: 20,
                              playlistId: 'pl-parental',
                              playlistName: 'Parental Test Source',
                              xtreamId: 20,
                              type: 'live',
                              title: 'Locked Favorite Channel',
                              identityConflict: false,
                              position: 0,
                          },
                      ];
            }
            return [];
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<DashboardPage />);

        expect(await screen.findByText('Locked Favorite Channel')).toBeInTheDocument();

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
            expect(screen.queryByText('Locked Favorite Channel')).not.toBeInTheDocument();
        });
    });

    it('refreshes GlobalSearchPage results when parental lock becomes active', async () => {
        const invokeMock = vi.fn(async (cmd: string) => {
            const locked = useParentalStore.getState().status.active;
            if (cmd === 'global_search') {
                return locked
                    ? []
                    : [
                          {
                              sourceType: 'xtream',
                              contentType: 'movie',
                              playlistId: 'pl-parental',
                              playlistName: 'Parental Test Source',
                              id: '20',
                              contentId: 20,
                              xtreamId: 20,
                              title: 'Restricted Film',
                          },
                      ];
            }
            return [];
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        render(<GlobalSearchPage />);

        fireEvent.change(screen.getByRole('searchbox'), {
            target: { value: 'Restricted' },
        });

        expect(await screen.findByText('Restricted Film')).toBeInTheDocument();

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
            expect(screen.queryByText('Restricted Film')).not.toBeInTheDocument();
        });
    });

    it('syncs useParentalStore status when update_settings enables parental lock', async () => {
        const invokeMock = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
            if (cmd === 'update_settings') {
                return args?.settings;
            }
            if (cmd === 'get_parental_status') {
                return {
                    enabled: true,
                    unlocked: true,
                    active: false,
                    hasPin: true,
                    relockMinutes: 5,
                };
            }
            return undefined;
        });
        setTauriInvokeDriver({ invoke: invokeMock as never });

        useParentalStore.setState({
            status: {
                enabled: false,
                unlocked: true,
                active: false,
                hasPin: true,
                relockMinutes: 15,
            },
        });

        await useSettingsStore.getState().saveSettings({
            ...DEFAULT_SETTINGS,
            parentalLockEnabled: true,
            parentalLockRelockMinutes: 5,
        });

        expect(useParentalStore.getState().status.enabled).toBe(true);
    });

    it('emits translated toast message (not raw PARENTAL_LOCK.STATUS_LOCKED key) when Lock now is clicked in ParentalSection', async () => {
        setTauriInvokeDriver({
            invoke: async <T,>(cmd: string) => {
                if (cmd === 'lock_parental' || cmd === 'get_parental_status') {
                    return {
                        enabled: true,
                        unlocked: false,
                        active: true,
                        hasPin: true,
                        relockMinutes: 5,
                    } as T;
                }
                return undefined as T;
            },
        });

        render(
            <ParentalSection
                draft={{ ...DEFAULT_SETTINGS, parentalLockEnabled: true }}
                onChange={() => {}}
            />
        );

        fireEvent.click(screen.getByRole('button', { name: 'Lock now' }));

        await waitFor(() => {
            const toasts = useToastStore.getState().toasts;
            expect(toasts.length).toBeGreaterThan(0);
            expect(toasts[toasts.length - 1]?.message).toBe(
                'Locked — locked categories are hidden.'
            );
        });
    });
});
