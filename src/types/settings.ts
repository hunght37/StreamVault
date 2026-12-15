export type ThemePreset =
    | 'light'
    | 'dark'
    | 'cream'
    | 'mocha'
    | 'night-owl'
    | 'black-oled'
    | 'high-contrast';

export type Language = 'en' | 'vi';

export type PlayerBackend = 'embedded-mpv' | 'shaka-web' | 'mpv' | 'vlc';

export type EpgViewMode = 'timeline' | 'list';

export type CoverSize = 'small' | 'medium' | 'large';

export type CollectionScopeSetting = 'all' | 'switch';

export type StartupBehavior = 'first-view' | 'restore-last-view';

export type StartupWindowMode = 'normal' | 'maximized' | 'fullscreen';

export type StreamFormat = 'auto' | 'ts' | 'm3u8' | 'rtmp';

export interface DashboardRailsSettings {
    hero: boolean;
    continueWatching: boolean;
    liveFavorites: boolean;
    recentlyWatchedLive: boolean;
    favoriteMoviesAndSeries: boolean;
    recentSources: boolean;
    xtreamRecentlyAdded: boolean;
    tmdbTrending: boolean;
    tmdbRecommendations: boolean;
}

export interface TmdbSettings {
    enabled: boolean;
    apiKey?: string;
}

export interface Settings {
    player: PlayerBackend;
    embeddedMpvFrameCopy: boolean;
    embeddedMpvScreenResolution: boolean;
    embeddedMpvAutoReconnect: boolean;
    embeddedMpvExtraOptions?: string;
    nM3u8dlRePath?: string;
    ffmpegPath?: string;
    mpvPlayerPath: string;
    mpvPlayerArguments: string;
    mpvReuseInstance: boolean;
    vlcPlayerPath: string;
    vlcPlayerArguments: string;
    vlcReuseInstance: boolean;
    downloadFolder?: string;
    recordingFolder?: string;
    theme: ThemePreset;
    themeAccent?: string;
    systemLightTheme?: ThemePreset;
    systemDarkTheme?: ThemePreset;
    language: Language;
    dashboardRails: DashboardRailsSettings;
    epgEnabled: boolean;
    epgUrl: string[];
    epgViewMode: EpgViewMode;
    epgOffsetMinutes: number;
    preferUploadedEpgOverXtream: boolean;
    trustedPrivateNetworkEpgUrls: string[];
    trustedInsecureTlsHosts: string[];
    portalConnectivityGuard: boolean;
    allowPrivateNetworkDvr: boolean;
    parentalLockEnabled: boolean;
    parentalLockRelockMinutes: number;
    ageRatingCountry?: string;
    tmdb: TmdbSettings;
    remoteControl: boolean;
    remoteControlPort: number;
    coverSize: CoverSize;
    showCoverTitles: boolean;
    collectionScope: CollectionScopeSetting;
    stripCountryPrefix: boolean;
    showCaptions: boolean;
    showDashboard: boolean;
    startupBehavior: StartupBehavior;
    startupWindowMode: StartupWindowMode;
    streamFormat: StreamFormat;
    openStreamOnDoubleClick: boolean;
    seriesAutoplay: boolean;
    playerUpNextRail: boolean;
    playerUpNextCard: boolean;
    fullscreenChannelPanel: boolean;
    vodAutoFailover: boolean;
    m3uVodDetails: boolean;
    detailTrailerBackdrop: boolean;
    playerAmbientMode: boolean;
    showExternalPlaybackBar: boolean;
}

export interface ParentalStatus {
    enabled: boolean;
    unlocked: boolean;
    active: boolean;
    hasPin: boolean;
    relockMinutes: number;
}
