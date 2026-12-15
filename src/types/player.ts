export interface CssBounds {
    x: number;
    y: number;
    width: number;
    height: number;
}

export interface PhysicalBounds {
    x: number;
    y: number;
    width: number;
    height: number;
}

export type MpvSessionStatus =
    | 'idle'
    | 'loading'
    | 'playing'
    | 'paused'
    | 'ended'
    | 'error'
    | 'closed';

export type MpvErrorOrigin = 'playback' | 'engine';

export interface MpvTrackInfo {
    id: number;
    title?: string;
    language?: string;
    selected: boolean;
    defaultTrack?: boolean;
    forced?: boolean;
}

export interface MpvChapter {
    timeSeconds: number;
    title?: string;
}

export interface MpvStreamStats {
    fps?: number;
    videoBitrateBps?: number;
    audioBitrateBps?: number;
    videoCodec?: string;
    audioCodec?: string;
    audioChannels?: string;
    audioSampleRateHz?: number;
    container?: string;
    bufferedAheadSeconds?: number;
    droppedFrames?: number;
}

export interface MpvPictureAdjustments {
    brightness: number;
    contrast: number;
    saturation: number;
    gamma: number;
    hue: number;
}

export interface MpvReconnectInfo {
    attempt: number;
    maxAttempts: number;
    nextAttemptAtMs: number;
}

export interface MpvSessionSnapshot {
    sessionId: string;
    title: string;
    streamUrl: string;
    status: MpvSessionStatus;
    positionSeconds: number;
    durationSeconds?: number;
    volume: number;
    muted: boolean;
    audioTracks: MpvTrackInfo[];
    selectedAudioTrackId?: number;
    subtitleTracks: MpvTrackInfo[];
    selectedSubtitleTrackId?: number;
    chapters: MpvChapter[];
    playbackSpeed: number;
    aspectOverride: string;
    deinterlace: boolean;
    pictureAdjustments: MpvPictureAdjustments;
    videoWidth?: number;
    videoHeight?: number;
    stats?: MpvStreamStats;
    error?: string;
    errorOrigin?: MpvErrorOrigin;
    rejectedOptionKeys?: string[];
    reconnect?: MpvReconnectInfo;
}

export type MpvCommand =
    | { type: 'play' }
    | { type: 'pause' }
    | { type: 'set-paused'; paused: boolean }
    | { type: 'seek'; seconds: number }
    | { type: 'seek-by'; deltaSeconds: number }
    | { type: 'set-volume'; volume: number }
    | { type: 'set-muted'; muted: boolean }
    | { type: 'set-audio-track'; trackId: number }
    | { type: 'set-subtitle-track'; trackId: number }
    | { type: 'add-subtitle'; path: string }
    | { type: 'set-subtitle-delay'; seconds: number }
    | { type: 'set-speed'; speed: number }
    | { type: 'set-aspect'; aspect: string }
    | { type: 'set-video-fit'; mode: string }
    | { type: 'set-deinterlace'; enabled: boolean }
    | { type: 'set-picture-adjustments'; values: MpvPictureAdjustments };

export interface MpvSessionConfig {
    title?: string;
    initialVolume?: number;
    autoReconnect?: boolean;
    extraOptions?: string;
    trustedInsecureTlsHosts?: string[];
    cacertOverride?: string;
    hwdec?: string;
}

export interface LoadStreamRequest {
    streamUrl: string;
    title?: string;
    headers?: Record<string, string>;
    userAgent?: string;
    referer?: string;
    origin?: string;
    isLive?: boolean;
    startTimeSeconds?: number;
    trustedInsecureTlsHosts?: string[];
}

export type ExternalPlayerKind = 'mpv' | 'vlc';

export interface ExternalPlayerLaunchRequest {
    player?: ExternalPlayerKind;
    executablePath: string;
    streamUrl: string;
    title?: string;
    headers?: Record<string, string>;
    userAgent?: string;
    referer?: string;
    origin?: string;
    extraArguments?: string;
    reuseInstance?: boolean;
    startSeconds?: number;
    hwdec?: string;
}

export interface ExternalPlayerSessionInfo {
    sessionId: string;
    player: ExternalPlayerKind;
    pid?: number;
    pipeName?: string;
    reused: boolean;
    streamUrl: string;
    title: string;
}

export type ActiveVideoEngine = 'native-hwnd' | 'wgl-offscreen' | 'shaka-web';

export interface PlaybackTarget {
    streamUrl: string;
    title: string;
    headers?: Record<string, string>;
    userAgent?: string;
    referer?: string;
    origin?: string;
    drm?: import('./channel').ChannelDrm;
    isLive?: boolean;
    startTimeSeconds?: number;
    playlistId?: string;
    sourceItemKey?: string;
    contentId?: number;
    xtreamId?: number;
    contentType?: 'live' | 'vod' | 'episode' | 'catchup' | 'recording' | 'download';
    posterUrl?: string;
    epgChannelId?: string;
    seriesId?: number;
    seasonNumber?: number;
    episodeNumber?: number;
}
