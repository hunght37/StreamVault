import type { ChannelDrm } from './channel';

export type RecordingStatus =
    | 'scheduled'
    | 'recording'
    | 'completed'
    | 'interrupted'
    | 'failed';

export type DvrRecorderKind = 'mpv' | 'dvr-manual' | 'dvr-scheduled';

export type RecordingSourceType = 'm3u' | 'xtream' | 'stalker';

export type DvrStreamFormat = 'ts' | 'm3u8' | 'auto';

export type DvrSource =
    | {
          sourceType: 'm3u';
          playlistId: string;
          channelId?: string;
          streamUrl: string;
      }
    | {
          sourceType: 'xtream';
          playlistId: string;
          xtreamId: number;
          streamFormat: DvrStreamFormat;
      }
    | {
          sourceType: 'stalker';
          playlistId: string;
          channelId?: string;
          cmd: string;
          useHttpTmpLink?: unknown;
          useLoadBalancing?: unknown;
      };

export interface RecordingProgramSnapshot {
    title: string;
    description?: string;
    start: string;
    stop: string;
}

export interface RecordingItem {
    id: number;
    sessionId?: string;
    ownerPid?: number;
    status: RecordingStatus;
    recorderKind: DvrRecorderKind;
    filePath?: string;
    fileSizeBytes: number;
    channelName: string;
    channelLogoUrl?: string;
    playlistId?: string;
    playlistName?: string;
    sourceType?: RecordingSourceType;
    epgChannelId?: string;
    programTitle?: string;
    programDescription?: string;
    programStart?: string;
    programStop?: string;
    programsJson?: string;
    errorMessage?: string;
    startedAt?: string;
    endedAt?: string;
    streamUrl?: string;
    requestHeaders?: Record<string, string>;
    dvrSourceJson?: string;
    scheduledStart?: string;
    scheduledStop?: string;
    recordingDirectory?: string;
    sourceItemKey?: string;
    createdAt: string;
    updatedAt: string;
}

export interface DvrStatusEvent {
    id: number;
    status: RecordingStatus;
    filePath?: string;
    fileSizeBytes: number;
    errorMessage?: string;
}

export interface DvrStartManualParams {
    streamUrl: string;
    fallbackStreamUrl?: string;
    headers?: Record<string, string>;
    drm?: ChannelDrm;
    channelName: string;
    channelLogoUrl?: string;
    playlistId?: string;
    playlistName?: string;
    sourceType?: RecordingSourceType;
    epgChannelId?: string;
    programTitle?: string;
    programDescription?: string;
    programStart?: string;
    programStop?: string;
    recordingDirectory?: string;
    sourceItemKey?: string;
}

export interface DvrScheduleParams {
    source: DvrSource;
    scheduledStart: string;
    scheduledStop: string;
    channelName: string;
    channelLogoUrl?: string;
    playlistId?: string;
    playlistName?: string;
    sourceType?: RecordingSourceType;
    epgChannelId?: string;
    programTitle?: string;
    programDescription?: string;
    recordingDirectory?: string;
    sourceItemKey?: string;
    requestHeaders?: Record<string, string>;
}
