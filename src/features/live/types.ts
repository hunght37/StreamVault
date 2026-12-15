import {
    getCategories,
    getContentPage,
    getPlaylist,
} from '../../ipc/tauriBridge';
import type { Channel, ChannelDrm, ContentRow, Playlist } from '../../types';
import { getM3uArchiveDays } from '../../utils';

export interface LiveChannelItem {
    id: string;
    channelNumber: number;
    contentId?: number;
    xtreamId?: number;
    playlistId: string;
    playlistName: string;
    sourceType: 'm3u' | 'xtream' | 'stalker';
    categoryId?: number;
    groupTitle: string;
    name: string;
    logoUrl?: string;
    streamUrl: string;
    epgChannelId?: string;
    isRadio: boolean;
    catchupDays: number;
    headers?: Record<string, string>;
    drm?: ChannelDrm;
    rawChannel?: Channel;
}

export function buildChannelKey(channel: Pick<LiveChannelItem, 'epgChannelId' | 'name' | 'id'>): string {
    return (channel.epgChannelId && channel.epgChannelId.trim()) || channel.name.trim() || channel.id;
}

export function buildXtreamLiveStreamUrl(
    playlist: Playlist,
    xtreamId: number,
    format: 'ts' | 'm3u8' = 'ts'
): string {
    const base = (playlist.serverUrl ?? playlist.url ?? '').replace(/\/+$/, '');
    const user = encodeURIComponent(playlist.username ?? '');
    const pass = encodeURIComponent(playlist.password ?? '');
    if (!base || !user || !pass) {
        return '';
    }
    return `${base}/live/${user}/${pass}/${xtreamId}.${format}`;
}

function buildInheritedHeaders(
    playlist: Playlist,
    http?: Channel['http']
): Record<string, string> | undefined {
    const headers: Record<string, string> = {};
    const userAgent = http?.['user-agent']?.trim() || playlist.userAgent?.trim();
    const referrer = http?.referrer?.trim() || playlist.referrer?.trim();
    const origin = http?.origin?.trim() || playlist.origin?.trim();
    if (userAgent) {
        headers['User-Agent'] = userAgent;
    }
    if (referrer) {
        headers.Referer = referrer;
    }
    if (origin) {
        headers.Origin = origin;
    }
    return Object.keys(headers).length > 0 ? headers : undefined;
}

export function m3uChannelToLiveItem(
    raw: Channel,
    playlist: Playlist,
    index: number
): LiveChannelItem {
    const headers = buildInheritedHeaders(playlist, raw.http);
    const isRadio =
        raw.radio?.toLowerCase() === 'true' ||
        raw.radio === '1' ||
        raw.group?.title?.toLowerCase().includes('radio') === true;

    return {
        id: raw.id || `m3u:${playlist._id}:${index}`,
        channelNumber: index + 1,
        playlistId: playlist._id,
        playlistName: playlist.title,
        sourceType: 'm3u',
        groupTitle: raw.group?.title?.trim() || 'Ungrouped',
        name: raw.name || raw.tvg?.name || `Channel ${index + 1}`,
        logoUrl: raw.tvg?.logo || undefined,
        streamUrl: raw.url,
        epgChannelId: raw.tvg?.id?.trim() || raw.tvg?.name?.trim() || raw.name,
        isRadio,
        catchupDays: getM3uArchiveDays(raw),
        headers,
        drm: raw.drm,
        rawChannel: raw,
    };
}

export function contentRowToLiveItem(
    row: ContentRow,
    playlist: Playlist,
    categoryName: string,
    index: number
): LiveChannelItem {
    const streamUrl =
        row.directSource?.trim() ||
        buildXtreamLiveStreamUrl(playlist, row.xtreamId, 'ts');

    return {
        id: `xtream:${playlist._id}:${row.id}`,
        channelNumber: index + 1,
        contentId: row.id,
        xtreamId: row.xtreamId,
        playlistId: playlist._id,
        playlistName: playlist.title,
        sourceType: playlist.type === 'stalker' ? 'stalker' : 'xtream',
        categoryId: row.categoryId,
        groupTitle: categoryName,
        name: row.title,
        logoUrl: row.posterUrl ?? row.backdropUrl,
        streamUrl,
        epgChannelId: row.epgChannelId?.trim() || row.title,
        isRadio: categoryName.toLowerCase().includes('radio'),
        catchupDays: row.tvArchive ? row.tvArchiveDuration ?? 1 : 0,
        headers: buildInheritedHeaders(playlist),
    };
}

export function isM3uPlaylist(playlist: Playlist): boolean {
    return (
        playlist.type === 'm3u-file' ||
        playlist.type === 'm3u-text' ||
        playlist.type === 'm3u-url' ||
        Array.isArray(playlist.items)
    );
}

export function extractM3uChannelsFromPlaylist(playlist: Playlist): LiveChannelItem[] {
    const rawItems = Array.isArray(playlist.items) ? (playlist.items as Channel[]) : [];
    return rawItems.map((item, idx) => m3uChannelToLiveItem(item, playlist, idx));
}

export async function loadPlaylistLiveChannels(
    playlist: Playlist,
    defaultGroupName = 'Live'
): Promise<{ playlist: Playlist; channels: LiveChannelItem[] }> {
    if (isM3uPlaylist(playlist)) {
        const hydrated = Array.isArray(playlist.items)
            ? playlist
            : ((await getPlaylist(playlist._id)) ?? playlist);
        return {
            playlist: hydrated,
            channels: extractM3uChannelsFromPlaylist(hydrated),
        };
    }

    const cats = await getCategories({
        playlistId: playlist._id,
        contentType: 'live',
        includeHidden: false,
    });
    const catMap = new Map(cats.map((c) => [c.id, c.name]));

    const allRows: ContentRow[] = [];
    const pageLimit = 1000;
    let offset = 0;
    let total = Number.POSITIVE_INFINITY;

    while (offset < total) {
        const page = await getContentPage({
            playlistId: playlist._id,
            contentType: 'live',
            offset,
            limit: pageLimit,
        });
        if (page.items.length === 0) {
            break;
        }
        allRows.push(...page.items);
        total = page.total;
        offset += page.items.length;
    }

    return {
        playlist,
        channels: allRows.map((row, idx) =>
            contentRowToLiveItem(
                row,
                playlist,
                catMap.get(row.categoryId) ?? defaultGroupName,
                idx
            )
        ),
    };
}
