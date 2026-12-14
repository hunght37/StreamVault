export type SearchSource = 'xtream' | 'm3u' | 'stalker';

export interface GlobalSearchOptions {
    searchTerm: string;
    types: string[];
    excludeHidden?: boolean;
    sources?: SearchSource[];
    limit?: number;
    offset?: number;
}

export interface GlobalSearchResult {
    sourceType: SearchSource;
    contentType: string;
    playlistId: string;
    playlistName: string;
    id: string;
    contentId?: number;
    categoryId?: number;
    xtreamId?: number;
    title: string;
    rating?: string;
    added?: string;
    posterUrl?: string;
    epgChannelId?: string;
    tvArchive?: number;
    tvArchiveDuration?: number;
    directSource?: string;
    streamUrl?: string;
    groupTitle?: string;
    channelId?: string;
    radio?: string;
    channel?: unknown;
}
