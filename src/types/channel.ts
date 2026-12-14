export interface ChannelGroup {
    title: string;
}

export interface ChannelTvg {
    id: string;
    name: string;
    url: string;
    logo: string;
    rec: string;
}

export interface ChannelCatchup {
    type?: string;
    source?: string;
    days?: string;
}

export interface ChannelHttp {
    referrer: string;
    'user-agent': string;
    origin: string;
}

export interface ChannelDrm {
    licenseType: string;
    supported: boolean;
    clearKeys?: Record<string, string>;
}

export type PlaybackStreamSourceKind = 'hls' | 'dash' | 'mpegts' | 'native';

export interface Channel {
    id: string;
    url: string;
    name: string;
    group: ChannelGroup;
    tvg: ChannelTvg;
    epgParams?: string;
    timeshift?: string;
    catchup?: ChannelCatchup;
    http: ChannelHttp;
    radio: string;
    drm?: ChannelDrm;
    sourceKind?: PlaybackStreamSourceKind;
    raw?: string;
}
