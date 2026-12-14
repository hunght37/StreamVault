import type {
    ContentRow,
    Playlist,
    StalkerResolvedEpisode,
    StalkerSeriesCatalog,
} from '../../types';

export interface VodCatalogSelection {
    playlist: Playlist;
    item: ContentRow;
    contentType: 'movie' | 'series';
}

export interface NormalizedSeriesEpisode {
    id: string;
    episodeNumber: number;
    seasonNumber: number;
    seasonKey: string;
    title: string;
    plot?: string;
    stillUrl?: string;
    duration?: string;
    streamUrl?: string;
    containerExtension?: string;
    xtreamEpisodeId?: number;
    stalkerEpisode?: StalkerResolvedEpisode;
    seasonUnknown?: boolean;
}

export interface NormalizedSeriesSeason {
    seasonNumber: number;
    seasonKey: string;
    name: string;
    isExtras: boolean;
    seasonUnknown: boolean;
    episodes: NormalizedSeriesEpisode[];
}

export interface NormalizedSeriesData {
    source: 'xtream' | 'stalker';
    stalkerMode?: StalkerSeriesCatalog['mode'];
    title: string;
    plot?: string;
    posterUrl?: string;
    backdropUrl?: string;
    releaseYear?: number;
    rating?: string;
    genres: string[];
    tmdbId?: number;
    castNames: string[];
    seasons: NormalizedSeriesSeason[];
}
