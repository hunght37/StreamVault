import type { UnlistenFn } from '@tauri-apps/api/event';
import type {
    CssBounds,
    DbOperationEvent,
    DownloadItem,
    DownloadProgressEvent,
    DvrScheduleParams,
    DvrStartManualParams,
    DvrStatusEvent,
    EnqueueDownloadParams,
    ExternalPlayerLaunchRequest,
    ExternalPlayerSessionInfo,
    LoadStreamRequest,
    MediaToolsStatus,
    MpvCommand,
    MpvSessionConfig,
    MpvSessionSnapshot,
    RecordingItem,
    RemoteCommand,
} from '../types';
import { tauriInvoke, tauriListen } from './core';

export interface WglFramePacket {
    width: number;
    height: number;
    generation: number;
    seq: number;
    bgra: Uint8Array;
}

export const mpvCreateHwndSession = (params: {
    cssBounds: CssBounds;
    zoomFactor: number;
    displayScaleFactor: number;
    config?: MpvSessionConfig;
}): Promise<MpvSessionSnapshot> =>
    tauriInvoke<MpvSessionSnapshot>('mpv_create_hwnd_session', params);

export const mpvCreateWglSession = (params: {
    cssBounds: CssBounds;
    zoomFactor: number;
    displayScaleFactor: number;
    config?: MpvSessionConfig;
    multiviewSlot?: number;
}): Promise<MpvSessionSnapshot> =>
    tauriInvoke<MpvSessionSnapshot>('mpv_create_wgl_session', params);

export const mpvLoadStream = (
    sessionId: string,
    request: LoadStreamRequest
): Promise<void> =>
    tauriInvoke<void>('mpv_load_stream', { sessionId, request });

export const mpvSetBounds = (params: {
    sessionId: string;
    cssBounds: CssBounds;
    zoomFactor: number;
    displayScaleFactor: number;
}): Promise<number | null> =>
    tauriInvoke<number | null>('mpv_set_bounds', params);

export const mpvSetHidden = (
    sessionId: string,
    hidden: boolean
): Promise<void> =>
    tauriInvoke<void>('mpv_set_hidden', { sessionId, hidden });

export const mpvCommand = (
    sessionId: string,
    command: MpvCommand
): Promise<MpvSessionSnapshot> =>
    tauriInvoke<MpvSessionSnapshot>('mpv_command', { sessionId, command });

export async function mpvGetFrame(
    sessionId: string,
    afterSeq?: number
): Promise<WglFramePacket | null> {
    const raw = await tauriInvoke<ArrayBuffer | Uint8Array | number[]>(
        'mpv_get_frame',
        { sessionId, afterSeq }
    );
    const bytes =
        raw instanceof Uint8Array
            ? raw
            : new Uint8Array(raw instanceof ArrayBuffer ? raw : raw);
    if (bytes.byteLength < 24) {
        return null;
    }
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    return {
        width: view.getUint32(0, true),
        height: view.getUint32(4, true),
        generation: Number(view.getBigUint64(8, true)),
        seq: Number(view.getBigUint64(16, true)),
        bgra: bytes.subarray(24),
    };
}

export const mpvDisposeSession = (sessionId: string): Promise<void> =>
    tauriInvoke<void>('mpv_dispose_session', { sessionId });

export const mpvMultiviewSetAudioSlot = (slot?: number): Promise<void> =>
    tauriInvoke<void>('mpv_multiview_set_audio_slot', { slot });

export const launchExternalPlayer = (
    request: ExternalPlayerLaunchRequest
): Promise<ExternalPlayerSessionInfo> =>
    tauriInvoke<ExternalPlayerSessionInfo>('launch_external_player', { request });

export const closeExternalPlayer = (sessionId?: string): Promise<void> =>
    tauriInvoke<void>('close_external_player', { sessionId });

export const getShakaProxyUrl = (
    streamUrl: string,
    headers?: Record<string, string>
): Promise<string> =>
    tauriInvoke<string>('get_shaka_proxy_url', { streamUrl, headers });

export const downloadEnqueue = (
    input: EnqueueDownloadParams
): Promise<DownloadItem> =>
    tauriInvoke<DownloadItem>('download_enqueue', { input });

export const downloadPause = (id: number): Promise<void> =>
    tauriInvoke<void>('download_pause', { id });

export const downloadResume = (id: number): Promise<void> =>
    tauriInvoke<void>('download_resume', { id });

export const downloadCancel = (id: number): Promise<void> =>
    tauriInvoke<void>('download_cancel', { id });

export const downloadRetry = (id: number): Promise<void> =>
    tauriInvoke<void>('download_retry', { id });

export const downloadRemove = (
    id: number,
    deleteFile?: boolean
): Promise<void> => tauriInvoke<void>('download_remove', { id, deleteFile });

export const downloadClearCompleted = (): Promise<number> =>
    tauriInvoke<number>('download_clear_completed');

export const downloadRedownloadMissing = (id: number): Promise<void> =>
    tauriInvoke<void>('download_redownload_missing', { id });

export const downloadList = (): Promise<DownloadItem[]> =>
    tauriInvoke<DownloadItem[]>('download_list');

export const downloadRevealFile = (filePath: string): Promise<void> =>
    tauriInvoke<void>('download_reveal_file', { filePath });

export const mediaToolsStatus = (): Promise<MediaToolsStatus> =>
    tauriInvoke<MediaToolsStatus>('media_tools_status');

export const artworkCacheUrl = (url: string): Promise<string> =>
    tauriInvoke<string>('artwork_cache_url', { url });

export const dvrStartManual = (
    input: DvrStartManualParams
): Promise<RecordingItem> =>
    tauriInvoke<RecordingItem>('dvr_start_manual', { input });

export const dvrStop = (recordingId: number): Promise<void> =>
    tauriInvoke<void>('dvr_stop', { recordingId });

export const dvrSchedule = (input: DvrScheduleParams): Promise<RecordingItem> =>
    tauriInvoke<RecordingItem>('dvr_schedule', { input });

export const dvrCancelSchedule = (id: number): Promise<boolean> =>
    tauriInvoke<boolean>('dvr_cancel_schedule', { id });

export const dvrList = (): Promise<RecordingItem[]> =>
    tauriInvoke<RecordingItem[]>('dvr_list');

export const dvrDeleteRecording = (
    id: number,
    deleteFile?: boolean
): Promise<void> =>
    tauriInvoke<void>('dvr_delete_recording', { id, deleteFile });

export const onMpvSnapshot = (
    handler: (snapshot: MpvSessionSnapshot) => void
): Promise<UnlistenFn> => tauriListen<MpvSessionSnapshot>('mpv://snapshot', handler);

export const onDbOperationProgress = (
    handler: (event: DbOperationEvent) => void
): Promise<UnlistenFn> =>
    tauriListen<DbOperationEvent>('db://operation-progress', handler);

export const onDownloadProgress = (
    handler: (event: DownloadProgressEvent) => void
): Promise<UnlistenFn> =>
    tauriListen<DownloadProgressEvent>('download://progress', handler);

export const onDvrStatus = (
    handler: (event: DvrStatusEvent) => void
): Promise<UnlistenFn> => tauriListen<DvrStatusEvent>('dvr://status', handler);

export const onRemoteCommand = (
    handler: (command: RemoteCommand) => void
): Promise<UnlistenFn> => tauriListen<RemoteCommand>('remote://command', handler);

export const onAppOpenFile = (
    handler: (filePath: string) => void
): Promise<UnlistenFn> => tauriListen<string>('app://open-file', handler);
