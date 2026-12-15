import { create } from 'zustand';
import { setI18nLanguage } from '../i18n';
import { getSettings, updateSettings } from '../ipc/tauriBridge';
import type { CoverSize, Settings, ThemePreset } from '../types';
import { useParentalStore } from './useParentalStore';

export const DEFAULT_SETTINGS: Settings = {
    player: 'embedded-mpv',
    embeddedMpvFrameCopy: false,
    embeddedMpvScreenResolution: false,
    embeddedMpvAutoReconnect: true,
    mpvPlayerPath: '',
    mpvPlayerArguments: '',
    mpvReuseInstance: false,
    vlcPlayerPath: '',
    vlcPlayerArguments: '',
    vlcReuseInstance: false,
    theme: 'dark',
    systemLightTheme: 'light',
    systemDarkTheme: 'dark',
    language: 'en',
    dashboardRails: {
        hero: true,
        continueWatching: true,
        liveFavorites: true,
        recentlyWatchedLive: true,
        favoriteMoviesAndSeries: true,
        recentSources: true,
        xtreamRecentlyAdded: true,
        tmdbTrending: true,
        tmdbRecommendations: true,
    },
    epgEnabled: true,
    epgUrl: [],
    epgViewMode: 'timeline',
    epgOffsetMinutes: 0,
    preferUploadedEpgOverXtream: false,
    trustedPrivateNetworkEpgUrls: [],
    trustedInsecureTlsHosts: [],
    portalConnectivityGuard: true,
    allowPrivateNetworkDvr: false,
    parentalLockEnabled: false,
    parentalLockRelockMinutes: 15,
    tmdb: { enabled: false },
    remoteControl: false,
    remoteControlPort: 8765,
    coverSize: 'medium',
    showCoverTitles: true,
    collectionScope: 'all',
    stripCountryPrefix: false,
    showCaptions: false,
    showDashboard: true,
    startupBehavior: 'first-view',
    startupWindowMode: 'normal',
    streamFormat: 'auto',
    openStreamOnDoubleClick: false,
    seriesAutoplay: true,
    playerUpNextRail: true,
    playerUpNextCard: true,
    fullscreenChannelPanel: true,
    vodAutoFailover: false,
    m3uVodDetails: true,
    detailTrailerBackdrop: false,
    playerAmbientMode: false,
    showExternalPlaybackBar: true,
};

export function applyDocumentTheme(theme: ThemePreset, coverSize: CoverSize): void {
    if (typeof document === 'undefined') {
        return;
    }
    const root = document.documentElement;
    root.setAttribute('data-theme', theme);
    root.setAttribute('data-cover-size', coverSize);
}

interface SettingsState {
    settings: Settings;
    loaded: boolean;
    loading: boolean;
    error: string | null;
    loadSettings: () => Promise<Settings>;
    saveSettings: (next: Settings) => Promise<Settings>;
    patchSettings: (partial: Partial<Settings>) => void;
}

export const useSettingsStore = create<SettingsState>((set, get) => ({
    settings: DEFAULT_SETTINGS,
    loaded: false,
    loading: false,
    error: null,

    loadSettings: async () => {
        set({ loading: true, error: null });
        try {
            const loaded = await getSettings();
            applyDocumentTheme(loaded.theme, loaded.coverSize);
            void setI18nLanguage(loaded.language);
            set({ settings: loaded, loaded: true, loading: false });
            return loaded;
        } catch (err) {
            const message = err instanceof Error ? err.message : String(err);
            applyDocumentTheme(get().settings.theme, get().settings.coverSize);
            set({ loading: false, error: message });
            return get().settings;
        }
    },

    saveSettings: async (next: Settings) => {
        const saved = await updateSettings(next);
        applyDocumentTheme(saved.theme, saved.coverSize);
        void setI18nLanguage(saved.language);
        set({ settings: saved, loaded: true, error: null });
        await useParentalStore.getState().refreshStatus();
        return saved;
    },

    patchSettings: (partial: Partial<Settings>) => {
        const merged = { ...get().settings, ...partial };
        applyDocumentTheme(merged.theme, merged.coverSize);
        if (partial.language) {
            void setI18nLanguage(partial.language);
        }
        set({ settings: merged });
    },
}));
