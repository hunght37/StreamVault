export type PlaylistType =
    | 'xtream'
    | 'stalker'
    | 'm3u-file'
    | 'm3u-text'
    | 'm3u-url';

export type XtreamContentType = 'live' | 'movies' | 'series';

export type XtreamCatalogItemType = 'live' | 'movie' | 'series';

export interface StalkerAccountInfo {
    login?: string;
    expireDate?: number;
    tariffPlanName?: string;
    status?: number;
}

export interface HiddenStalkerCategories {
    itv?: string[];
    radio?: string[];
    vod?: string[];
    series?: string[];
}

export interface Playlist {
    _id: string;
    title: string;
    type?: PlaylistType;
    filename?: string;
    sourceRawM3u?: string;
    importDate: string;
    lastUsage: string;
    favorites?: unknown[];
    items?: unknown[];
    header?: unknown;
    count: number;
    url?: string;
    userAgent?: string;
    referrer?: string;
    origin?: string;
    filePath?: string;
    epgUrls?: string[];
    detectedEpgUrls?: string[];
    manualEpgUrls?: string[];
    disabledEpgUrls?: string[];
    autoImportEpg?: boolean;
    autoRefresh: boolean;
    updateDate?: number;
    updateState?: number;
    position?: number;
    isTemporary?: boolean;
    serverUrl?: string;
    username?: string;
    password?: string;
    macAddress?: string;
    portalUrl?: string;
    recentlyViewed?: unknown[];
    isFullStalkerPortal?: boolean;
    serverTimezone?: string;
    xtreamContentTypes?: XtreamContentType[];
    stalkerToken?: string;
    stalkerSessionIdentity?: string;
    stalkerWatchdogTimeout?: number;
    stalkerTimeslot?: number;
    stalkerSerialNumber?: string;
    stalkerDeviceId1?: string;
    stalkerDeviceId2?: string;
    stalkerSignature1?: string;
    stalkerSignature2?: string;
    stalkerAccountInfo?: StalkerAccountInfo;
    hiddenStalkerCategories?: HiddenStalkerCategories;
    hiddenGroupTitles?: string[];
}

export interface BackupSettings {
    epgUrls: string[];
}

export interface M3uBackupSource {
    kind: string;
    rawM3u: string;
    url?: string;
    userAgent?: string;
    referrer?: string;
    origin?: string;
    filePathHint?: string;
}

export interface M3uBackupUserState {
    favorites: string[];
    recentlyViewed: unknown[];
    hiddenGroupTitles: string[];
    lockedGroupTitles?: string[];
}

export interface XtreamBackupConnection {
    serverUrl: string;
    username: string;
    password?: string;
    userAgent?: string;
    referrer?: string;
    origin?: string;
}

export interface XtreamBackupUserState {
    hiddenCategories: unknown[];
    favorites: unknown[];
    recentlyViewed: unknown[];
    playbackPositions: unknown[];
    sourcePins?: unknown[];
    lockedCategories?: unknown[];
}

export interface StalkerBackupConnection {
    portalUrl: string;
    macAddress: string;
    isFullStalkerPortal?: boolean;
    username?: string;
    password?: string;
    userAgent?: string;
    referrer?: string;
    origin?: string;
    stalkerSerialNumber?: string;
    stalkerDeviceId1?: string;
    stalkerDeviceId2?: string;
    stalkerSignature1?: string;
    stalkerSignature2?: string;
}

export interface StalkerBackupUserState {
    favorites: unknown[];
    recentlyViewed: unknown[];
    playbackPositions?: unknown[];
    hiddenCategories?: HiddenStalkerCategories;
    lockedCategories?: unknown[];
}

export type BackupPlaylistEntry =
    | {
          portalType: 'm3u';
          exportedId: string;
          title: string;
          autoRefresh: boolean;
          position?: number;
          autoImportEpg?: boolean;
          epgUrls?: string[];
          manualEpgUrls?: string[];
          disabledEpgUrls?: string[];
          source: M3uBackupSource;
          userState: M3uBackupUserState;
      }
    | {
          portalType: 'xtream';
          exportedId: string;
          title: string;
          autoRefresh: boolean;
          position?: number;
          xtreamContentTypes?: XtreamContentType[];
          connection: XtreamBackupConnection;
          userState: XtreamBackupUserState;
      }
    | {
          portalType: 'stalker';
          exportedId: string;
          title: string;
          autoRefresh: boolean;
          position?: number;
          connection: StalkerBackupConnection;
          userState: StalkerBackupUserState;
      };

export interface BackupManifest {
    kind: string;
    version: number;
    exportedAt: string;
    includeSecrets: boolean;
    settings?: BackupSettings;
    playlists: BackupPlaylistEntry[];
}

export interface BackupImportSummary {
    importedPlaylists: number;
    skippedPlaylists: number;
    restoredEpgUrls: number;
}
