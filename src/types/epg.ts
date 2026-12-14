export interface EpgDisplayName {
    lang: string;
    value: string;
}

export interface EpgIcon {
    src: string;
    width?: number;
    height?: number;
}

export interface EpgChannel {
    id: string;
    displayName: EpgDisplayName[];
    icon: EpgIcon[];
    url: string[];
    sourceUrl?: string;
}

export interface EpgProgram {
    id?: number;
    channel: string;
    start: string;
    stop: string;
    title: string;
    desc?: string;
    category?: string;
    startTimestamp?: number;
    stopTimestamp?: number;
    date?: string;
    episodeNum?: string;
    iconUrl?: string;
    rating?: string;
    sourceUrl?: string;
}

export interface EpgChannelMapping {
    id?: number;
    channelKey: string;
    epgChannelId: string;
    playlistId?: string;
}

export interface EpgNowPlayingEntry {
    channelId: string;
    current?: EpgProgram;
    next?: EpgProgram;
}

export interface XmltvParseStats {
    channels: number;
    programs: number;
}

export interface XmltvImportResult {
    totalChannels: number;
    totalPrograms: number;
}
