import type { ChannelDrm } from './channel';

export type DownloadContentType = 'vod' | 'episode' | 'catchup';

export type DownloadStatus =
    | 'queued'
    | 'downloading'
    | 'paused'
    | 'completed'
    | 'failed'
    | 'canceled';

export interface DownloadMetadataPerson {
    tmdbPersonId?: number;
    name: string;
    role?: string;
    profileUrl?: string;
}

export interface DownloadEpisodeMetadata {
    seasonUnknown?: boolean;
    title?: string;
    plot?: string;
    stillUrl?: string;
    seasonNumber: number;
    episodeNumber: number;
}

export interface DownloadMetadataSnapshot {
    version: number;
    language: string;
    mediaKind: string;
    title: string;
    originalTitle?: string;
    plot?: string;
    releaseDate?: string;
    year?: number;
    durationMinutes?: number;
    genres?: string[];
    rating?: number;
    status?: string;
    posterUrl?: string;
    backdropUrl?: string;
    tmdbId?: number;
    providerCategoryId?: string;
    cast?: DownloadMetadataPerson[];
    creators?: DownloadMetadataPerson[];
    episode?: DownloadEpisodeMetadata;
    enrichedAt?: string;
}

export interface DownloadItem {
    id: number;
    playlistId: string;
    xtreamId: number;
    contentType: DownloadContentType;
    programmeStart: number;
    catchup?: string;
    seriesXtreamId?: number;
    seasonNumber?: number;
    episodeNumber?: number;
    episodeIdentityScope?: string;
    title: string;
    url: string;
    fileName?: string;
    filePath?: string;
    posterUrl?: string;
    requestHeaders?: Record<string, string>;
    resumeValidator?: string;
    metadataSnapshot?: string;
    status: DownloadStatus;
    bytesDownloaded: number;
    totalBytes?: number;
    errorMessage?: string;
    createdAt: string;
    updatedAt: string;
    drm?: ChannelDrm;
}

export interface DownloadProgressEvent {
    id: number;
    status: DownloadStatus;
    bytesDownloaded: number;
    totalBytes?: number;
    filePath?: string;
    errorMessage?: string;
}

export interface EnqueueDownloadParams {
    playlistId: string;
    xtreamId: number;
    contentType: DownloadContentType;
    programmeStart?: number;
    catchup?: string;
    seriesXtreamId?: number;
    seasonNumber?: number;
    episodeNumber?: number;
    episodeIdentityScope?: string;
    title: string;
    url: string;
    fileName?: string;
    posterUrl?: string;
    requestHeaders?: Record<string, string>;
    metadataSnapshot?: string;
    drm?: ChannelDrm;
}

export type MediaToolKind = 'n-m3u8dl-re' | 'ffmpeg';

export type ToolSource = 'settings' | 'sidecar' | 'path';

export interface MediaToolReport {
    kind: MediaToolKind;
    available: boolean;
    path?: string;
    source?: ToolSource;
    guidance?: string;
}

export interface MediaToolsStatus {
    nM3u8dlRe: MediaToolReport;
    ffmpeg: MediaToolReport;
}
