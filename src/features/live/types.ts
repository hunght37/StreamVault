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

export function m3uChannelToLiveItem(
    raw: Channel,
    playlist: Playlist,
    index: number
): LiveChannelItem {
    const headers: Record<string, string> = {};
    if (raw.http?.['user-agent']) {
        headers['User-Agent'] = raw.http['user-agent'];
    }
    if (raw.http?.referrer) {
        headers.Referer = raw.http.referrer;
    }
    if (raw.http?.origin) {
        headers.Origin = raw.http.origin;
    }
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
        headers: Object.keys(headers).length > 0 ? headers : undefined,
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
    };
}

export function extractM3uChannelsFromPlaylist(playlist: Playlist): LiveChannelItem[] {
    const rawItems = Array.isArray(playlist.items) ? (playlist.items as Channel[]) : [];
    return rawItems.map((item, idx) => m3uChannelToLiveItem(item, playlist, idx));
}
