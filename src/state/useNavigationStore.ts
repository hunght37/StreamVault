import { create } from 'zustand';

export type WorkspaceRoute =
    | 'dashboard'
    | 'sources'
    | 'live'
    | 'movies'
    | 'series'
    | 'epg'
    | 'discover'
    | 'multiview'
    | 'favorites'
    | 'recent'
    | 'search'
    | 'downloads'
    | 'dvr'
    | 'settings';

export interface RouteEntry {
    route: WorkspaceRoute;
    param?: string;
}

interface NavigationState {
    current: RouteEntry;
    history: RouteEntry[];
    contextPanelOpen: boolean;
    commandPaletteOpen: boolean;
    shortcutsDialogOpen: boolean;
    searchQuery: string;
    navigate: (route: WorkspaceRoute, param?: string) => void;
    goBack: () => void;
    canGoBack: () => boolean;
    setContextPanelOpen: (open: boolean) => void;
    toggleContextPanel: () => void;
    setCommandPaletteOpen: (open: boolean) => void;
    setShortcutsDialogOpen: (open: boolean) => void;
    setSearchQuery: (query: string) => void;
}

export const useNavigationStore = create<NavigationState>((set, get) => ({
    current: { route: 'dashboard' },
    history: [],
    contextPanelOpen: true,
    commandPaletteOpen: false,
    shortcutsDialogOpen: false,
    searchQuery: '',

    navigate: (route: WorkspaceRoute, param?: string) => {
        const { current, history } = get();
        if (current.route === route && current.param === param) {
            return;
        }
        const nextHistory = [...history.slice(-49), current];
        set({ current: { route, param }, history: nextHistory });
    },

    goBack: () => {
        const { history } = get();
        if (history.length === 0) {
            return;
        }
        const previous = history[history.length - 1];
        set({
            current: previous,
            history: history.slice(0, -1),
        });
    },

    canGoBack: () => get().history.length > 0,

    setContextPanelOpen: (open: boolean) => set({ contextPanelOpen: open }),
    toggleContextPanel: () =>
        set((s) => ({ contextPanelOpen: !s.contextPanelOpen })),
    setCommandPaletteOpen: (open: boolean) => set({ commandPaletteOpen: open }),
    setShortcutsDialogOpen: (open: boolean) =>
        set({ shortcutsDialogOpen: open }),
    setSearchQuery: (searchQuery: string) => set({ searchQuery }),
}));
