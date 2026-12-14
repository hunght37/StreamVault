export type RemotePortal = 'm3u' | 'xtream' | 'stalker' | 'unknown';

export interface RemoteControlStatus {
    portal: RemotePortal;
    isLiveView: boolean;
    channelName?: string;
    channelNumber?: number;
    epgTitle?: string;
    epgTimeRange?: string;
    epgStart?: string;
    epgEnd?: string;
    supportsVolume: boolean;
    volume?: number;
    muted?: boolean;
    updatedAt?: string;
}

export interface RemoteControlStatusUpdate {
    portal?: RemotePortal;
    isLiveView?: boolean;
    channelName?: string;
    channelNumber?: number;
    epgTitle?: string;
    epgTimeRange?: string;
    epgStart?: string;
    epgEnd?: string;
    supportsVolume?: boolean;
    volume?: number;
    muted?: boolean;
}

export type RemoteCommand =
    | { type: 'channel-up' }
    | { type: 'channel-down' }
    | { type: 'channel-select-number'; number: number }
    | { type: 'volume-up' }
    | { type: 'volume-down' }
    | { type: 'volume-toggle-mute' };

export interface RemoteServerState {
    running: boolean;
    port?: number;
    status: RemoteControlStatus;
}
