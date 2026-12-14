import type {
    CoverSize,
    DownloadMetadataSnapshot,
    Playlist,
    StalkerSeriesCatalog,
} from '../../types';
import type { NormalizedSeriesData, NormalizedSeriesSeason } from './types';

export const COVER_MIN_WIDTH_PX: Record<CoverSize, number> = {
    small: 128,
    medium: 156,
    large: 192,
};

export const COVER_GAP_PX: Record<CoverSize, number> = {
    small: 12,
    medium: 14,
    large: 16,
};

export function computeGridColumns(
    containerWidth: number,
    coverSize: CoverSize
): number {
    if (!Number.isFinite(containerWidth) || containerWidth <= 0) {
        return 4;
    }
    const minW = COVER_MIN_WIDTH_PX[coverSize];
    const gap = COVER_GAP_PX[coverSize];
    return Math.max(1, Math.floor((containerWidth + gap) / (minW + gap)));
}

export function normalizeXtreamBaseUrl(rawUrl?: string): string {
    const trimmed = (rawUrl ?? '').trim().replace(/\/+$/u, '');
    return trimmed
        .replace(/\/(get\.php|player_api\.php|panel_api\.php)$/iu, '')
        .replace(/\/+$/u, '');
}

export function buildXtreamVodUrl(
    playlist: Playlist,
    streamId: number,
    extension?: string
): string {
    const base = normalizeXtreamBaseUrl(playlist.serverUrl ?? playlist.url);
    const user = encodeURIComponent((playlist.username ?? '').trim());
    const pass = encodeURIComponent((playlist.password ?? '').trim());
    const ext = (extension ?? 'mp4').replace(/^\./u, '') || 'mp4';
    return `${base}/movie/${user}/${pass}/${streamId}.${ext}`;
}

export function buildXtreamEpisodeUrl(
    playlist: Playlist,
    episodeId: number,
    extension?: string
): string {
    const base = normalizeXtreamBaseUrl(playlist.serverUrl ?? playlist.url);
    const user = encodeURIComponent((playlist.username ?? '').trim());
    const pass = encodeURIComponent((playlist.password ?? '').trim());
    const ext = (extension ?? 'mp4').replace(/^\./u, '') || 'mp4';
    return `${base}/series/${user}/${pass}/${episodeId}.${ext}`;
}

export function buildPlaylistHeaders(
    playlist?: Playlist | null
): Record<string, string> | undefined {
    if (!playlist) {
        return undefined;
    }
    const headers: Record<string, string> = {};
    if (playlist.userAgent?.trim()) {
        headers['User-Agent'] = playlist.userAgent.trim();
    }
    if (playlist.referrer?.trim()) {
        headers.Referer = playlist.referrer.trim();
    }
    if (playlist.origin?.trim()) {
        headers.Origin = playlist.origin.trim();
    }
    return Object.keys(headers).length > 0 ? headers : undefined;
}

export function tmdbImageUrl(
    path?: string | null,
    size: 'w185' | 'w342' | 'w500' | 'w780' | 'original' = 'w500'
): string | undefined {
    if (!path || typeof path !== 'string') {
        return undefined;
    }
    const trimmed = path.trim();
    if (!trimmed) {
        return undefined;
    }
    if (/^https?:\/\//iu.test(trimmed)) {
        return trimmed;
    }
    const normalized = trimmed.startsWith('/') ? trimmed : `/${trimmed}`;
    return `https://image.tmdb.org/t/p/${size}${normalized}`;
}

export function formatRuntimeSeconds(seconds?: number): string {
    if (!seconds || !Number.isFinite(seconds) || seconds <= 0) {
        return '';
    }
    const mins = Math.round(seconds / 60);
    const hrs = Math.floor(mins / 60);
    const rem = mins % 60;
    return hrs > 0 ? `${hrs}h ${rem}m` : `${mins}m`;
}

export function normalizeXtreamSeriesInfo(
    raw: Record<string, unknown>,
    playlist: Playlist,
    fallbackTitle: string,
    fallbackPoster?: string
): NormalizedSeriesData {
    const info =
        raw.info && typeof raw.info === 'object'
            ? (raw.info as Record<string, unknown>)
            : {};
    const seasonsMeta = Array.isArray(raw.seasons)
        ? (raw.seasons as Array<Record<string, unknown>>)
        : [];
    const seasonNameMap = new Map<number, string>();
    for (const entry of seasonsMeta) {
        const num = Number(entry.season_number);
        const name = typeof entry.name === 'string' ? entry.name.trim() : '';
        if (Number.isFinite(num) && name) {
            seasonNameMap.set(num, name);
        }
    }

    const rawEpisodes =
        raw.episodes && typeof raw.episodes === 'object'
            ? (raw.episodes as Record<string, unknown>)
            : {};

    const seasons: NormalizedSeriesSeason[] = [];
    for (const [key, epList] of Object.entries(rawEpisodes)) {
        if (!Array.isArray(epList)) {
            continue;
        }
        const parsedSeasonNum = Number(key);
        const seasonNumber = Number.isFinite(parsedSeasonNum) ? parsedSeasonNum : 1;
        const episodes = epList.map((epRaw, idx) => {
            const ep =
                epRaw && typeof epRaw === 'object'
                    ? (epRaw as Record<string, unknown>)
                    : {};
            const epInfo =
                ep.info && typeof ep.info === 'object'
                    ? (ep.info as Record<string, unknown>)
                    : {};
            const epId = Number(ep.id ?? 0);
            const epNum = Number(ep.episode_num ?? idx + 1);
            const ext =
                typeof ep.container_extension === 'string'
                    ? ep.container_extension
                    : 'mp4';
            const title =
                (typeof ep.title === 'string' && ep.title.trim()) ||
                `Episode ${epNum}`;
            return {
                id: String(epId || `${seasonNumber}-${epNum}`),
                episodeNumber: Number.isFinite(epNum) ? epNum : idx + 1,
                seasonNumber,
                seasonKey: key,
                title,
                plot: typeof epInfo.plot === 'string' ? epInfo.plot : undefined,
                stillUrl:
                    typeof epInfo.movie_image === 'string'
                        ? epInfo.movie_image
                        : undefined,
                duration:
                    typeof epInfo.duration === 'string'
                        ? epInfo.duration
                        : undefined,
                containerExtension: ext,
                xtreamEpisodeId: Number.isFinite(epId) && epId > 0 ? epId : undefined,
                streamUrl:
                    Number.isFinite(epId) && epId > 0
                        ? buildXtreamEpisodeUrl(playlist, epId, ext)
                        : undefined,
            };
        });

        episodes.sort((a, b) => a.episodeNumber - b.episodeNumber);
        seasons.push({
            seasonNumber,
            seasonKey: key,
            name:
                seasonNameMap.get(seasonNumber) ??
                (seasonNumber === 0 ? 'Extras' : `Season ${seasonNumber}`),
            isExtras: seasonNumber === 0,
            seasonUnknown: false,
            episodes,
        });
    }

    seasons.sort((a, b) => a.seasonNumber - b.seasonNumber);

    const backdropRaw = info.backdrop_path;
    const backdropUrl = Array.isArray(backdropRaw)
        ? typeof backdropRaw[0] === 'string'
            ? backdropRaw[0]
            : undefined
        : typeof backdropRaw === 'string'
          ? backdropRaw
          : undefined;
    const tmdbVal = Number(info.tmdb ?? info.tmdb_id);
    const yearRaw =
        typeof info.releaseDate === 'string'
            ? info.releaseDate
            : typeof info.release_date === 'string'
              ? info.release_date
              : '';
    const parsedYear = Number(yearRaw.slice(0, 4));
    const genreStr = typeof info.genre === 'string' ? info.genre : '';
    const castStr = typeof info.cast === 'string' ? info.cast : '';

    return {
        source: 'xtream',
        title:
            (typeof info.name === 'string' && info.name.trim()) || fallbackTitle,
        plot: typeof info.plot === 'string' ? info.plot : undefined,
        posterUrl:
            (typeof info.cover === 'string' && info.cover.trim()) ||
            fallbackPoster,
        backdropUrl,
        releaseYear:
            Number.isFinite(parsedYear) && parsedYear > 1900
                ? parsedYear
                : undefined,
        rating:
            info.rating !== undefined && info.rating !== null
                ? String(info.rating)
                : undefined,
        genres: genreStr
            .split(',')
            .map((g) => g.trim())
            .filter(Boolean),
        tmdbId: Number.isFinite(tmdbVal) && tmdbVal > 0 ? tmdbVal : undefined,
        castNames: castStr
            .split(',')
            .map((c) => c.trim())
            .filter(Boolean),
        seasons,
    };
}

export function normalizeStalkerSeriesCatalog(
    catalog: StalkerSeriesCatalog,
    fallbackTitle: string,
    fallbackPoster?: string
): NormalizedSeriesData {
    const seasons: NormalizedSeriesSeason[] = catalog.seasons.map((grp) => {
        const isExtras =
            grp.seasonNumber === 0 ||
            grp.name.trim().toLowerCase() === 'extras';
        const seasonUnknown = grp.episodes.some((e) => e.seasonUnknown);
        return {
            seasonNumber: grp.seasonNumber,
            seasonKey: grp.seasonKey,
            name: isExtras ? 'Extras' : grp.name,
            isExtras,
            seasonUnknown,
            episodes: grp.episodes.map((ep) => ({
                id: ep.id,
                episodeNumber: ep.episodeNum,
                seasonNumber: ep.seasonNumber,
                seasonKey: ep.seasonKey,
                title: ep.title.trim() || `Episode ${ep.episodeNum}`,
                plot: ep.description,
                stillUrl: ep.posterUrl ?? fallbackPoster,
                duration: ep.duration,
                stalkerEpisode: ep,
                seasonUnknown: ep.seasonUnknown,
            })),
        };
    });

    seasons.sort((a, b) => a.seasonNumber - b.seasonNumber);

    return {
        source: 'stalker',
        stalkerMode: catalog.mode,
        title: fallbackTitle,
        posterUrl: fallbackPoster,
        genres: [],
        castNames: [],
        seasons,
    };
}

export function buildDownloadMetadataSnapshot(
    snapshot: Omit<DownloadMetadataSnapshot, 'version'>
): string {
    return JSON.stringify({ version: 1, ...snapshot });
}
