import type { Page } from '@playwright/test';
import type {
    DownloadItem,
    Playlist,
    RecordingItem,
    Settings,
} from '../../../src/types';

export interface TauriShimSeed {
    mockBaseUrl: string;
    settings?: Partial<Settings>;
    playlists?: Playlist[];
    downloads?: DownloadItem[];
    recordings?: RecordingItem[];
}

export interface RecordedIpcCall {
    cmd: string;
    args: Record<string, unknown>;
}

/**
 * Installs a complete Tauri v2 `window.__TAURI_INTERNALS__` +
 * `window.__TAURI_EVENT_PLUGIN_INTERNALS__` shim into the browser page before
 * React mounts. All HTTP calls (`import_m3u_url`, `add_xtream_source`,
 * `add_stalker_source`, `import_xmltv`, `xtream_get_*`, `stalker_*`) execute
 * real `fetch()` requests against the local synthetic mock servers.
 */
export async function installTauriShim(
    page: Page,
    seed: TauriShimSeed
): Promise<void> {
    await page.addInitScript((initSeed: TauriShimSeed) => {
        const win = window as unknown as Record<string, unknown>;
        win.isTauri = true;

        const defaultSettings = {
            player: 'embedded-mpv',
            embeddedMpvFrameCopy: false,
            embeddedMpvScreenResolution: false,
            embeddedMpvAutoReconnect: true,
            mpvPlayerPath: '',
            mpvPlayerArguments: '',
            mpvReuseInstance: false,
            vlcPlayerPath: '',
            vlcPlayerArguments: '',
            vlcReuseInstance: false,
            theme: 'dark',
            systemLightTheme: 'light',
            systemDarkTheme: 'dark',
            language: 'en',
            dashboardRails: {
                hero: true,
                continueWatching: true,
                liveFavorites: true,
                recentlyWatchedLive: true,
                favoriteMoviesAndSeries: true,
                recentSources: true,
                xtreamRecentlyAdded: true,
                tmdbTrending: true,
                tmdbRecommendations: true,
            },
            epgEnabled: true,
            epgUrl: [] as string[],
            epgViewMode: 'timeline',
            epgOffsetMinutes: 0,
            preferUploadedEpgOverXtream: false,
            trustedPrivateNetworkEpgUrls: [] as string[],
            trustedInsecureTlsHosts: [] as string[],
            portalConnectivityGuard: true,
            parentalLockEnabled: false,
            parentalLockRelockMinutes: 15,
            tmdb: { enabled: false },
            remoteControl: false,
            remoteControlPort: 8765,
            coverSize: 'medium',
            showCoverTitles: true,
            collectionScope: 'all',
            stripCountryPrefix: false,
            showCaptions: false,
            showDashboard: true,
            startupBehavior: 'first-view',
            startupWindowMode: 'normal',
            streamFormat: 'auto',
            openStreamOnDoubleClick: false,
            seriesAutoplay: true,
            playerUpNextRail: true,
            playerUpNextCard: true,
            fullscreenChannelPanel: true,
            vodAutoFailover: false,
            m3uVodDetails: true,
            detailTrailerBackdrop: false,
            playerAmbientMode: false,
            showExternalPlaybackBar: true,
            allowPrivateNetworkDvr: false,
        };

        let settings = { ...defaultSettings, ...(initSeed.settings ?? {}) };
        let parentalPin: string | null = null;
        let parentalUnlocked = true;

        const playlists: Array<Record<string, unknown>> = (
            initSeed.playlists ?? []
        ).map((p) => ({ ...p }) as unknown as Record<string, unknown>);
        const categories: Array<Record<string, unknown>> = [];
        const contents: Array<Record<string, unknown>> = [];
        const favorites: Array<Record<string, unknown>> = [];
        const recentlyViewed: Array<Record<string, unknown>> = [];
        const playbackPositions: Array<Record<string, unknown>> = [];
        const downloads: Array<Record<string, unknown>> = (
            initSeed.downloads ?? []
        ).map((d) => ({ ...d }) as unknown as Record<string, unknown>);
        const recordings: Array<Record<string, unknown>> = (
            initSeed.recordings ?? []
        ).map((r) => ({ ...r }) as unknown as Record<string, unknown>);
        const epgChannels: Array<Record<string, unknown>> = [];
        const epgPrograms: Array<Record<string, unknown>> = [];
        const epgMappings: Array<Record<string, unknown>> = [];
        const vodPins = new Map<string, { playlistId: string; contentId: number; portalType: string }>();

        let nextCategoryId = 1;
        let nextContentId = 1;
        let nextFavoriteId = 1;
        let nextDownloadId = Math.max(1, ...downloads.map((d) => Number(d.id ?? 0) + 1));
        let nextRecordingId = Math.max(1, ...recordings.map((r) => Number(r.id ?? 0) + 1));
        let nextMpvSession = 1;
        let nextWglSeq = 1;
        let windowMaximized = false;
        let windowFullscreen = false;

        const mpvSessions = new Map<string, Record<string, unknown>>();
        let multiviewAudioSlot: number | null = null;
        const ipcCalls: RecordedIpcCall[] = [];

        let nextCallbackId = 1;
        const callbacks = new Map<number, (data: unknown) => void>();
        const eventListeners = new Map<string, Map<number, number>>();
        let nextEventId = 1;

        function emitEvent(eventName: string, payload: unknown): void {
            const listeners = eventListeners.get(eventName);
            if (!listeners) return;
            for (const [eventId, cbId] of listeners.entries()) {
                const cb = callbacks.get(cbId);
                if (cb) {
                    cb({ event: eventName, id: eventId, payload });
                }
            }
        }

        function foldText(input: string): string {
            return input
                .toLowerCase()
                .normalize('NFC')
                .replace(/[\u0300-\u036f]/g, '');
        }

        function parseKodipropFromLines(rawLines: string[]): Record<string, unknown> | undefined {
            let licenseType = '';
            let licenseKey = '';
            for (const line of rawLines) {
                const trimmed = line.trim();
                const lower = trimmed.toLowerCase();
                if (!lower.startsWith('#kodiprop:')) continue;
                const rest = trimmed.slice('#kodiprop:'.length);
                const eq = rest.indexOf('=');
                if (eq < 0) continue;
                const k = rest.slice(0, eq).trim().toLowerCase();
                const v = rest.slice(eq + 1).trim();
                if (k === 'inputstream.adaptive.license_type') licenseType = v;
                if (k === 'inputstream.adaptive.license_key') licenseKey = v;
            }
            if (!licenseType && !licenseKey) return undefined;
            const norm = licenseType.toLowerCase();
            if (norm === 'clearkey' || norm === 'org.w3.clearkey') {
                const clearKeys: Record<string, string> = {};
                for (const pair of licenseKey.split(',')) {
                    const [kid, key] = pair.split(':');
                    if (kid && key) {
                        clearKeys[kid.trim().toLowerCase()] = key.trim().toLowerCase();
                    }
                }
                return {
                    licenseType: norm,
                    supported: Object.keys(clearKeys).length > 0,
                    clearKeys,
                };
            }
            return { licenseType: norm, supported: false };
        }

        function parseM3uText(
            rawText: string,
            playlistId: string
        ): { channels: Array<Record<string, unknown>>; epgUrls: string[] } {
            const lines = rawText.split(/\r?\n/);
            const epgUrls: string[] = [];
            const channels: Array<Record<string, unknown>> = [];
            let pendingExtinf = '';
            let pendingGroup = '';
            let pendingRawLines: string[] = [];

            for (const rawLine of lines) {
                const line = rawLine.trim();
                if (!line) continue;
                if (line.startsWith('#EXTM3U')) {
                    const m = /(?:url-tvg|x-tvg-url)="([^"]+)"/i.exec(line);
                    if (m?.[1]) epgUrls.push(m[1]);
                    continue;
                }
                if (line.startsWith('#EXTINF')) {
                    pendingExtinf = line;
                    pendingRawLines = [line];
                    continue;
                }
                if (line.startsWith('#EXTGRP:')) {
                    pendingGroup = line.slice('#EXTGRP:'.length).trim();
                    pendingRawLines.push(line);
                    continue;
                }
                if (line.startsWith('#')) {
                    pendingRawLines.push(line);
                    continue;
                }
                if (pendingExtinf) {
                    const commaIdx = pendingExtinf.indexOf(',');
                    const meta = commaIdx >= 0 ? pendingExtinf.slice(0, commaIdx) : pendingExtinf;
                    const name = commaIdx >= 0 ? pendingExtinf.slice(commaIdx + 1).trim() : `Channel ${channels.length + 1}`;
                    const attr = (key: string) => {
                        const match = new RegExp(`${key}="([^"]*)"`, 'i').exec(meta);
                        return match?.[1] ?? '';
                    };
                    const groupTitle = attr('group-title') || pendingGroup || 'General';
                    const drm = parseKodipropFromLines(pendingRawLines);
                    const ch = {
                        id: `m3u:${playlistId}:${channels.length}`,
                        url: line,
                        name,
                        group: { title: groupTitle },
                        tvg: {
                            id: attr('tvg-id'),
                            name: attr('tvg-name') || name,
                            url: '',
                            logo: attr('tvg-logo'),
                            rec: attr('tvg-rec'),
                        },
                        catchup: {
                            type: attr('catchup'),
                            source: attr('catchup-source'),
                            days: attr('catchup-days') || attr('tvg-rec'),
                        },
                        http: {
                            referrer: '',
                            'user-agent': '',
                            origin: '',
                        },
                        radio: attr('radio'),
                        drm,
                        raw: pendingRawLines.join('\n'),
                    };
                    channels.push(ch);
                    pendingExtinf = '';
                    pendingGroup = '';
                    pendingRawLines = [];
                }
            }
            return { channels, epgUrls };
        }

        function registerM3uCatalog(
            playlistId: string,
            channels: Array<Record<string, unknown>>
        ): void {
            const catByName = new Map<string, number>();
            for (let i = 0; i < channels.length; i++) {
                const ch = channels[i];
                const groupName = ((ch.group as { title?: string })?.title ?? 'General').trim();
                let catId = catByName.get(groupName);
                if (!catId) {
                    catId = nextCategoryId++;
                    catByName.set(groupName, catId);
                    categories.push({
                        id: catId,
                        playlistId,
                        name: groupName,
                        type: 'live',
                        xtreamId: catId,
                        hidden: false,
                        locked: false,
                    });
                }
                const contentId = nextContentId++;
                contents.push({
                    id: contentId,
                    categoryId: catId,
                    playlistId,
                    title: ch.name,
                    posterUrl: (ch.tvg as { logo?: string })?.logo || undefined,
                    epgChannelId: (ch.tvg as { id?: string })?.id || undefined,
                    directSource: ch.url,
                    xtreamId: contentId,
                    type: 'live',
                    sourceType: 'm3u',
                    groupTitle: groupName,
                    channel: ch,
                });
            }
        }

        function isParentalActive(): boolean {
            return Boolean(settings.parentalLockEnabled && !parentalUnlocked);
        }

        function lockedCategoryIdsSet(): Set<number> {
            const set = new Set<number>();
            if (!isParentalActive()) return set;
            for (const cat of categories) {
                if (cat.locked) set.add(Number(cat.id));
            }
            return set;
        }

        function hiddenCategoryIdsSet(): Set<number> {
            const set = new Set<number>();
            for (const cat of categories) {
                if (cat.hidden) set.add(Number(cat.id));
            }
            return set;
        }

        function normalizeMac(raw: string): string {
            const digits = raw.replace(/[\s:.-]/g, '').toUpperCase();
            if (!/^[0-9A-F]{12}$/.test(digits)) {
                throw new Error('Invalid MAC address');
            }
            return [
                digits.slice(0, 2),
                digits.slice(2, 4),
                digits.slice(4, 6),
                digits.slice(6, 8),
                digits.slice(8, 10),
                digits.slice(10, 12),
            ].join(':');
        }

        function storeXmltvText(xml: string, sourceUrl: string) {
            const doc = new DOMParser().parseFromString(xml, 'application/xml');
            if (doc.querySelector('parsererror')) {
                throw new Error('Failed to parse XMLTV content');
            }
            const chNodes = Array.from(doc.querySelectorAll('tv > channel'));
            const progNodes = Array.from(doc.querySelectorAll('tv > programme'));
            let addedChannels = 0;
            let addedPrograms = 0;

            for (const chEl of chNodes) {
                const id = chEl.getAttribute('id') ?? '';
                if (!id) continue;
                const displayName =
                    chEl.querySelector('display-name')?.textContent?.trim() || id;
                const existing = epgChannels.find((c) => c.id === id);
                if (!existing) {
                    epgChannels.push({
                        id,
                        displayName: [{ lang: 'en', value: displayName }],
                        icon: [],
                        url: [],
                        sourceUrl,
                    });
                    addedChannels++;
                }
            }

            for (const pEl of progNodes) {
                const channel = pEl.getAttribute('channel') ?? '';
                const start = pEl.getAttribute('start') ?? '';
                const stop = pEl.getAttribute('stop') ?? '';
                const title = pEl.querySelector('title')?.textContent?.trim() || 'Program';
                const desc = pEl.querySelector('desc')?.textContent?.trim();
                const category = pEl.querySelector('category')?.textContent?.trim();
                const episodeNum = pEl.querySelector('episode-num')?.textContent?.trim();
                epgPrograms.push({
                    id: epgPrograms.length + 1,
                    channel,
                    start,
                    stop,
                    title,
                    desc,
                    category,
                    episodeNum,
                    sourceUrl,
                });
                addedPrograms++;
            }

            return {
                totalChannels: addedChannels || chNodes.length,
                totalPrograms: addedPrograms || progNodes.length,
            };
        }

        async function parseAndStoreXmltv(url: string) {
            const res = await fetch(url);
            if (!res.ok) throw new Error(`XMLTV HTTP ${res.status}`);
            const xml = await res.text();
            return storeXmltvText(xml, url);
        }

        function parseCompactTimeSecs(raw: string): number | null {
            const m = /^(\d{4})(\d{2})(\d{2})(\d{2})(\d{2})(\d{2})(?:\s*([+-])(\d{2})(\d{2}))?$/.exec(
                raw.trim()
            );
            if (!m) {
                const ms = Date.parse(raw);
                return Number.isNaN(ms) ? null : Math.floor(ms / 1000);
            }
            const [, yr, mo, dy, hr, mn, sc, sign, oh, om] = m;
            const utc = Date.UTC(
                Number(yr),
                Number(mo) - 1,
                Number(dy),
                Number(hr),
                Number(mn),
                Number(sc)
            );
            const offMins =
                sign && oh && om ? (sign === '-' ? -1 : 1) * (Number(oh) * 60 + Number(om)) : 0;
            return Math.floor((utc - offMins * 60_000) / 1000);
        }

        function makeSnapshot(sessionId: string, overrides: Record<string, unknown> = {}) {
            const existing = mpvSessions.get(sessionId) ?? {};
            return {
                sessionId,
                title: 'Stream',
                streamUrl: '',
                status: 'playing',
                positionSeconds: 12,
                durationSeconds: 120,
                volume: 100,
                muted: false,
                audioTracks: [{ id: 1, title: 'English AAC', language: 'en', selected: true }],
                selectedAudioTrackId: 1,
                subtitleTracks: [],
                chapters: [],
                playbackSpeed: 1,
                aspectOverride: 'auto',
                deinterlace: false,
                pictureAdjustments: {
                    brightness: 0,
                    contrast: 0,
                    saturation: 0,
                    gamma: 0,
                    hue: 0,
                },
                videoWidth: 1280,
                videoHeight: 720,
                ...existing,
                ...overrides,
            };
        }

        async function handleCommand(
            cmd: string,
            args: Record<string, unknown> = {}
        ): Promise<unknown> {
            ipcCalls.push({ cmd, args });

            // Tauri internal plugin commands
            if (cmd === 'plugin:event|listen') {
                const eventName = String(args.event ?? '');
                const cbId = Number(args.handler ?? 0);
                const eventId = nextEventId++;
                let map = eventListeners.get(eventName);
                if (!map) {
                    map = new Map();
                    eventListeners.set(eventName, map);
                }
                map.set(eventId, cbId);
                return eventId;
            }
            if (cmd === 'plugin:event|unlisten') {
                const eventName = String(args.event ?? '');
                const eventId = Number(args.eventId ?? 0);
                eventListeners.get(eventName)?.delete(eventId);
                return null;
            }
            if (cmd === 'plugin:event|emit' || cmd === 'plugin:event|emit_to') {
                emitEvent(String(args.event ?? ''), args.payload);
                return null;
            }
            if (cmd.startsWith('plugin:window|')) {
                const action = cmd.slice('plugin:window|'.length);
                if (action === 'is_maximized') return windowMaximized;
                if (action === 'is_fullscreen') return windowFullscreen;
                if (action === 'toggle_maximize') {
                    windowMaximized = !windowMaximized;
                    return null;
                }
                if (action === 'maximize') {
                    windowMaximized = true;
                    return null;
                }
                if (action === 'set_fullscreen') {
                    windowFullscreen = Boolean(args.value);
                    return null;
                }
                return null;
            }
            if (cmd === 'plugin:dialog|open') {
                return null;
            }

            // Settings & Parental Lock
            switch (cmd) {
                case 'get_settings':
                    return { ...settings };
                case 'update_settings': {
                    settings = { ...settings, ...(args.settings as Record<string, unknown>) };
                    return { ...settings };
                }
                case 'set_parental_pin': {
                    const pin = String(args.pin ?? '');
                    const currentPin = args.currentPin as string | undefined;
                    if (parentalPin !== null && currentPin !== parentalPin) {
                        throw new Error('Current PIN is incorrect.');
                    }
                    parentalPin = pin;
                    parentalUnlocked = false;
                    return null;
                }
                case 'verify_parental_pin': {
                    const pin = String(args.pin ?? '');
                    if (parentalPin !== null && pin === parentalPin) {
                        parentalUnlocked = true;
                        return true;
                    }
                    return false;
                }
                case 'lock_parental': {
                    parentalUnlocked = false;
                    return {
                        enabled: Boolean(settings.parentalLockEnabled),
                        unlocked: parentalUnlocked,
                        active: isParentalActive(),
                        hasPin: parentalPin !== null,
                        relockMinutes: settings.parentalLockRelockMinutes,
                    };
                }
                case 'get_parental_status': {
                    return {
                        enabled: Boolean(settings.parentalLockEnabled),
                        unlocked: parentalUnlocked,
                        active: isParentalActive(),
                        hasPin: parentalPin !== null,
                        relockMinutes: settings.parentalLockRelockMinutes,
                    };
                }
                case 'reset_app_data': {
                    settings = { ...defaultSettings };
                    playlists.length = 0;
                    categories.length = 0;
                    contents.length = 0;
                    favorites.length = 0;
                    recentlyViewed.length = 0;
                    playbackPositions.length = 0;
                    downloads.length = 0;
                    recordings.length = 0;
                    epgChannels.length = 0;
                    epgPrograms.length = 0;
                    parentalPin = null;
                    parentalUnlocked = true;
                    return null;
                }

                // Playlists & Import
                case 'consume_pending_open_file':
                    return null;
                case 'list_playlists':
                    return [...playlists];
                case 'get_playlist':
                    return playlists.find((p) => p._id === args.playlistId) ?? null;
                case 'update_playlist': {
                    const pl = args.playlist as Record<string, unknown>;
                    const idx = playlists.findIndex((p) => p._id === pl._id);
                    if (idx >= 0) playlists[idx] = pl;
                    return pl;
                }
                case 'delete_playlist': {
                    const id = String(args.playlistId ?? '');
                    const idx = playlists.findIndex((p) => p._id === id);
                    if (idx >= 0) playlists.splice(idx, 1);
                    for (let i = categories.length - 1; i >= 0; i--) {
                        if (categories[i].playlistId === id) {
                            const cid = categories[i].id;
                            categories.splice(i, 1);
                            for (let j = contents.length - 1; j >= 0; j--) {
                                if (contents[j].categoryId === cid) contents.splice(j, 1);
                            }
                        }
                    }
                    return null;
                }
                case 'import_m3u_url': {
                    const url = String(args.url ?? '');
                    const res = await fetch(url);
                    if (!res.ok) throw new Error(`HTTP ${res.status}`);
                    const rawText = await res.text();
                    const id = `m3u-${playlists.length + 1}`;
                    const { channels, epgUrls } = parseM3uText(rawText, id);
                    const now = new Date().toISOString();
                    const pl = {
                        _id: id,
                        title: (args.title as string) || 'M3U URL Source',
                        type: 'm3u-url',
                        url,
                        importDate: now,
                        lastUsage: now,
                        count: channels.length,
                        autoRefresh: false,
                        items: channels,
                        epgUrls,
                        sourceRawM3u: rawText,
                    };
                    playlists.push(pl);
                    registerM3uCatalog(id, channels);
                    return pl;
                }
                case 'import_m3u_text': {
                    const rawText = String(args.text ?? '');
                    const id = `m3u-${playlists.length + 1}`;
                    const { channels, epgUrls } = parseM3uText(rawText, id);
                    const now = new Date().toISOString();
                    const pl = {
                        _id: id,
                        title: (args.title as string) || 'M3U Text Source',
                        type: 'm3u-text',
                        importDate: now,
                        lastUsage: now,
                        count: channels.length,
                        autoRefresh: false,
                        items: channels,
                        epgUrls,
                        sourceRawM3u: rawText,
                    };
                    playlists.push(pl);
                    registerM3uCatalog(id, channels);
                    return pl;
                }
                case 'import_m3u_file': {
                    const id = `m3u-${playlists.length + 1}`;
                    const now = new Date().toISOString();
                    const pl = {
                        _id: id,
                        title: (args.title as string) || 'M3U File Source',
                        type: 'm3u-file',
                        filePath: args.filePath,
                        importDate: now,
                        lastUsage: now,
                        count: 0,
                        autoRefresh: false,
                        items: [],
                    };
                    playlists.push(pl);
                    return pl;
                }
                case 'add_xtream_source': {
                    const serverUrl = String(args.serverUrl ?? '').replace(/\/+$/, '');
                    const username = String(args.username ?? '');
                    const password = String(args.password ?? '');
                    const id = `xtream-${playlists.length + 1}`;
                    const q = `username=${encodeURIComponent(username)}&password=${encodeURIComponent(password)}`;

                    const [accRes, liveCatsRes, vodCatsRes, seriesCatsRes, liveRes, vodRes, seriesRes] =
                        await Promise.all([
                            fetch(`${serverUrl}/player_api.php?${q}`),
                            fetch(`${serverUrl}/player_api.php?${q}&action=get_live_categories`),
                            fetch(`${serverUrl}/player_api.php?${q}&action=get_vod_categories`),
                            fetch(`${serverUrl}/player_api.php?${q}&action=get_series_categories`),
                            fetch(`${serverUrl}/player_api.php?${q}&action=get_live_streams`),
                            fetch(`${serverUrl}/player_api.php?${q}&action=get_vod_streams`),
                            fetch(`${serverUrl}/player_api.php?${q}&action=get_series`),
                        ]);
                    if (!accRes.ok) throw new Error(`Xtream HTTP ${accRes.status}`);
                    const acc = (await accRes.json()) as { server_info?: { timezone?: string } };
                    const liveCats = (await liveCatsRes.json()) as Array<Record<string, unknown>>;
                    const vodCats = (await vodCatsRes.json()) as Array<Record<string, unknown>>;
                    const seriesCats = (await seriesCatsRes.json()) as Array<Record<string, unknown>>;
                    const liveStreams = (await liveRes.json()) as Array<Record<string, unknown>>;
                    const vodStreams = (await vodRes.json()) as Array<Record<string, unknown>>;
                    const seriesStreams = (await seriesRes.json()) as Array<Record<string, unknown>>;

                    const catLookup = new Map<string, number>();
                    const addCats = (
                        list: Array<Record<string, unknown>>,
                        type: 'live' | 'movies' | 'series'
                    ) => {
                        for (const c of list) {
                            const rowId = nextCategoryId++;
                            const xId = Number(c.category_id ?? rowId);
                            catLookup.set(`${type}:${c.category_id}`, rowId);
                            categories.push({
                                id: rowId,
                                playlistId: id,
                                name: String(c.category_name ?? 'Category'),
                                type,
                                xtreamId: xId,
                                hidden: false,
                                locked: false,
                            });
                        }
                    };
                    addCats(liveCats, 'live');
                    addCats(vodCats, 'movies');
                    addCats(seriesCats, 'series');

                    for (const s of liveStreams) {
                        const catId = catLookup.get(`live:${s.category_id}`) ?? categories[0]?.id ?? 1;
                        contents.push({
                            id: nextContentId++,
                            categoryId: catId,
                            playlistId: id,
                            title: String(s.name ?? 'Live'),
                            posterUrl: s.stream_icon,
                            epgChannelId: s.epg_channel_id,
                            tvArchive: Number(s.tv_archive ?? 0),
                            tvArchiveDuration: Number(s.tv_archive_duration ?? 0),
                            xtreamId: Number(s.stream_id ?? 0),
                            type: 'live',
                            sourceType: 'xtream',
                        });
                    }
                    for (const v of vodStreams) {
                        const catId = catLookup.get(`movies:${v.category_id}`) ?? categories[0]?.id ?? 1;
                        contents.push({
                            id: nextContentId++,
                            categoryId: catId,
                            playlistId: id,
                            title: String(v.name ?? 'Movie'),
                            posterUrl: v.stream_icon,
                            rating: v.rating ? String(v.rating) : undefined,
                            added: v.added ? String(v.added) : undefined,
                            xtreamId: Number(v.stream_id ?? 0),
                            type: 'movie',
                            sourceType: 'xtream',
                        });
                    }
                    for (const sr of seriesStreams) {
                        const catId = catLookup.get(`series:${sr.category_id}`) ?? categories[0]?.id ?? 1;
                        contents.push({
                            id: nextContentId++,
                            categoryId: catId,
                            playlistId: id,
                            title: String(sr.name ?? 'Series'),
                            posterUrl: sr.cover,
                            rating: sr.rating ? String(sr.rating) : undefined,
                            added: sr.last_modified ? String(sr.last_modified) : undefined,
                            xtreamId: Number(sr.series_id ?? 0),
                            type: 'series',
                            sourceType: 'xtream',
                        });
                    }

                    const now = new Date().toISOString();
                    const pl = {
                        _id: id,
                        title: (args.title as string) || 'Xtream Source',
                        type: 'xtream',
                        serverUrl,
                        username,
                        password,
                        serverTimezone: acc.server_info?.timezone ?? 'UTC',
                        xtreamContentTypes: ['live', 'movies', 'series'],
                        importDate: now,
                        lastUsage: now,
                        count: liveStreams.length + vodStreams.length + seriesStreams.length,
                        autoRefresh: false,
                    };
                    playlists.push(pl);
                    return pl;
                }
                case 'stalker_discover': {
                    const rawPortal = String(args.portalUrl ?? '').replace(/\/+$/, '');
                    const probeUrl = rawPortal.endsWith('/c')
                        ? rawPortal.replace(/\/c$/, '/stalker_portal/server/load.php')
                        : rawPortal.endsWith('.php')
                          ? rawPortal
                          : `${rawPortal}/portal.php`;
                    const hs = await fetch(`${probeUrl}?type=stb&action=handshake`);
                    if (!hs.ok) throw new Error(`Stalker handshake HTTP ${hs.status}`);
                    await hs.json();
                    return {
                        portalUrl: probeUrl,
                        isFullPortal: probeUrl.includes('server/load.php'),
                    };
                }
                case 'add_stalker_source': {
                    const mac = normalizeMac(String(args.macAddress ?? ''));
                    const rawPortal = String(args.portalUrl ?? '').replace(/\/+$/, '');
                    const portalUrl = rawPortal.endsWith('/c')
                        ? rawPortal.replace(/\/c$/, '/stalker_portal/server/load.php')
                        : rawPortal.endsWith('.php')
                          ? rawPortal
                          : `${rawPortal}/portal.php`;

                    const hsRes = await fetch(`${portalUrl}?type=stb&action=handshake`);
                    if (!hsRes.ok) throw new Error(`Stalker HTTP ${hsRes.status}`);
                    const hsJson = (await hsRes.json()) as { js?: { token?: string } };
                    const token = hsJson.js?.token ?? 'mock-stalker-token-01';

                    const [profRes, genresRes, itvRes, vodRes, seriesRes] = await Promise.all([
                        fetch(`${portalUrl}?type=stb&action=get_profile`, {
                            headers: { Authorization: `Bearer ${token}` },
                        }),
                        fetch(`${portalUrl}?type=itv&action=get_genres`),
                        fetch(`${portalUrl}?type=itv&action=get_ordered_list&genre=*&p=1`),
                        fetch(`${portalUrl}?type=vod&action=get_ordered_list&category=*&p=1`),
                        fetch(`${portalUrl}?type=series&action=get_ordered_list&category=*&p=1`),
                    ]);
                    const prof = (await profRes.json()) as { js?: Record<string, unknown> };
                    const genres = ((await genresRes.json()) as { js?: Array<Record<string, unknown>> }).js ?? [];
                    const itvList = ((await itvRes.json()) as { js?: { data?: Array<Record<string, unknown>> } }).js?.data ?? [];
                    const vodList = ((await vodRes.json()) as { js?: { data?: Array<Record<string, unknown>> } }).js?.data ?? [];
                    const seriesList = ((await seriesRes.json()) as { js?: { data?: Array<Record<string, unknown>> } }).js?.data ?? [];

                    const id = `stalker-${playlists.length + 1}`;
                    const liveCatMap = new Map<string, number>();
                    for (const g of genres) {
                        const rowId = nextCategoryId++;
                        liveCatMap.set(String(g.id), rowId);
                        categories.push({
                            id: rowId,
                            playlistId: id,
                            name: String(g.title ?? 'Channel Group'),
                            type: 'live',
                            xtreamId: Number(g.id ?? rowId),
                            hidden: false,
                            locked: false,
                        });
                    }
                    for (const ch of itvList) {
                        const catId = liveCatMap.get(String(ch.tv_genre_id ?? '1')) ?? categories[0]?.id ?? 1;
                        contents.push({
                            id: nextContentId++,
                            categoryId: catId,
                            playlistId: id,
                            title: String(ch.name ?? 'Stalker Channel'),
                            posterUrl: ch.logo,
                            directSource: ch.cmd,
                            xtreamId: Number(ch.id ?? nextContentId),
                            type: 'live',
                            sourceType: 'stalker',
                        });
                    }
                    const vodCatId = nextCategoryId++;
                    categories.push({
                        id: vodCatId,
                        playlistId: id,
                        name: 'Stalker Cinema',
                        type: 'movies',
                        xtreamId: 501,
                        hidden: false,
                        locked: false,
                    });
                    for (const v of vodList) {
                        contents.push({
                            id: nextContentId++,
                            categoryId: vodCatId,
                            playlistId: id,
                            title: String(v.name ?? 'VOD'),
                            posterUrl: v.pic,
                            directSource: String(v.cmd ?? v.id),
                            xtreamId: Number(v.id ?? nextContentId),
                            type: 'movie',
                            sourceType: 'stalker',
                        });
                    }
                    const seriesCatId = nextCategoryId++;
                    categories.push({
                        id: seriesCatId,
                        playlistId: id,
                        name: 'Stalker Series',
                        type: 'series',
                        xtreamId: 601,
                        hidden: false,
                        locked: false,
                    });
                    for (const s of seriesList) {
                        contents.push({
                            id: nextContentId++,
                            categoryId: seriesCatId,
                            playlistId: id,
                            title: String(s.name ?? 'Series'),
                            posterUrl: s.pic,
                            directSource: String(s.id ?? s.cmd),
                            xtreamId: Number(s.id ?? nextContentId),
                            type: 'series',
                            sourceType: 'stalker',
                        });
                    }

                    const now = new Date().toISOString();
                    const pl = {
                        _id: id,
                        title: (args.title as string) || 'Stalker Portal',
                        type: 'stalker',
                        portalUrl,
                        macAddress: mac,
                        stalkerToken: token,
                        stalkerAccountInfo: {
                            login: prof.js?.login ?? 'stb_demo',
                            tariffPlanName: prof.js?.tariff_plan_name ?? 'Demo',
                            expireDate: prof.js?.expire_date,
                        },
                        importDate: now,
                        lastUsage: now,
                        count: itvList.length + vodList.length + seriesList.length,
                        autoRefresh: false,
                    };
                    playlists.push(pl);
                    return pl;
                }
                case 'refresh_playlist': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    if (!pl) throw new Error('Playlist not found');
                    return pl;
                }
                case 'export_m3u':
                    return '#EXTM3U\n';
                case 'cancel_db_operation':
                    return true;
                case 'export_backup_json':
                    return {
                        kind: 'streamvault-playlist-backup',
                        version: 1,
                        exportedAt: new Date().toISOString(),
                        includeSecrets: Boolean(args.includeSecrets),
                        settings: { epgUrls: settings.epgUrl },
                        playlists: [],
                    };
                case 'import_backup_json':
                    return { importedPlaylists: 0, skippedPlaylists: 0, restoredEpgUrls: 0 };

                // Catalog & Search
                case 'get_categories': {
                    const pid = String(args.playlistId ?? '');
                    const ctype = String(args.contentType ?? '');
                    const includeHidden = Boolean(args.includeHidden);
                    const lockedOnly = isParentalActive();
                    return categories.filter((c) => {
                        if (c.playlistId !== pid || c.type !== ctype) return false;
                        if (!includeHidden && c.hidden) return false;
                        if (!includeHidden && lockedOnly && c.locked) return false;
                        return true;
                    });
                }
                case 'set_category_visibility': {
                    const ids = new Set((args.categoryIds as number[]) ?? []);
                    const hidden = Boolean(args.hidden);
                    for (const c of categories) {
                        if (ids.has(Number(c.id))) c.hidden = hidden;
                    }
                    return null;
                }
                case 'set_category_locks': {
                    const pid = String(args.playlistId ?? '');
                    const ctype = String(args.contentType ?? '');
                    const lockedXtreamIds = new Set((args.lockedXtreamIds as number[]) ?? []);
                    for (const c of categories) {
                        if (c.playlistId === pid && c.type === ctype) {
                            c.locked = lockedXtreamIds.has(Number(c.xtreamId));
                        }
                    }
                    return null;
                }
                case 'get_content_page': {
                    const query = (args.query ?? {}) as Record<string, unknown>;
                    const pid = String(query.playlistId ?? '');
                    const ctype = String(query.contentType ?? 'live');
                    const catId = query.categoryId as number | undefined;
                    const offset = Number(query.offset ?? 0);
                    const limit = Number(query.limit ?? 120);
                    const lockedSet = lockedCategoryIdsSet();
                    const hiddenSet = hiddenCategoryIdsSet();

                    const filtered = contents.filter((item) => {
                        if (item.playlistId !== pid || item.type !== ctype) return false;
                        if (catId !== undefined && item.categoryId !== catId) return false;
                        if (lockedSet.has(Number(item.categoryId))) return false;
                        if (hiddenSet.has(Number(item.categoryId))) return false;
                        return true;
                    });
                    return {
                        items: filtered.slice(offset, offset + limit),
                        total: filtered.length,
                        offset,
                        limit,
                    };
                }
                case 'get_xtream_recently_added': {
                    const lockedSet = lockedCategoryIdsSet();
                    return contents
                        .filter((c) => !lockedSet.has(Number(c.categoryId)))
                        .slice(0, Number(args.limit ?? 20))
                        .map((c) => ({
                            ...c,
                            playlistName:
                                playlists.find((p) => p._id === c.playlistId)?.title ?? 'Source',
                        }));
                }
                case 'global_search': {
                    const opts = (args.options ?? {}) as Record<string, unknown>;
                    const needle = foldText(String(opts.searchTerm ?? '').trim());
                    const types = new Set((opts.types as string[]) ?? ['live', 'movie', 'series']);
                    const sources = new Set((opts.sources as string[]) ?? ['xtream', 'm3u', 'stalker']);
                    const excludeHidden = opts.excludeHidden !== false;
                    const lockedSet = lockedCategoryIdsSet();
                    const hiddenSet = hiddenCategoryIdsSet();
                    const limit = Number(opts.limit ?? 24);
                    const offset = Number(opts.offset ?? 0);

                    const matches = contents
                        .filter((c) => {
                            if (!needle) return false;
                            if (!types.has(String(c.type))) return false;
                            if (!sources.has(String(c.sourceType ?? 'm3u'))) return false;
                            if (lockedSet.has(Number(c.categoryId))) return false;
                            if (excludeHidden && hiddenSet.has(Number(c.categoryId))) return false;
                            const titleMatch = foldText(String(c.title ?? '')).includes(needle);
                            const groupMatch = foldText(String(c.groupTitle ?? '')).includes(needle);
                            return titleMatch || groupMatch;
                        })
                        .map((c) => ({
                            sourceType: c.sourceType ?? 'm3u',
                            contentType: c.type,
                            playlistId: c.playlistId,
                            playlistName:
                                playlists.find((p) => p._id === c.playlistId)?.title ?? 'Source',
                            id: String(c.id),
                            contentId: c.id,
                            categoryId: c.categoryId,
                            xtreamId: c.xtreamId,
                            title: c.title,
                            rating: c.rating,
                            added: c.added,
                            posterUrl: c.posterUrl,
                            epgChannelId: c.epgChannelId,
                            directSource: c.directSource,
                            streamUrl: c.directSource,
                            groupTitle: c.groupTitle,
                        }));

                    return matches.slice(offset, offset + limit);
                }
                case 'get_vod_alternatives':
                    return [];
                case 'pin_vod_source': {
                    const key = String(args.tmdbId ?? args.title ?? 'pin');
                    vodPins.set(key, {
                        playlistId: String(args.playlistId),
                        contentId: Number(args.contentId),
                        portalType: String(args.portalType),
                    });
                    return [key];
                }
                case 'clear_vod_source_pin':
                    vodPins.clear();
                    return null;
                case 'get_storage_usage':
                    return {
                        measuredAt: Date.now(),
                        databaseBytes: 65536,
                        dataDirectory: 'C:\\Users\\Test\\AppData\\Roaming\\com.streamvault.app',
                        freeDiskBytes: 50 * 1024 * 1024 * 1024,
                        parts: [],
                    };

                // Collections
                case 'toggle_favorite': {
                    const contentId = Number(args.contentId);
                    const playlistId = String(args.playlistId);
                    const idx = favorites.findIndex(
                        (f) => f.id === contentId && f.playlistId === playlistId
                    );
                    if (idx >= 0) {
                        favorites.splice(idx, 1);
                        return false;
                    }
                    const item = contents.find((c) => c.id === contentId);
                    const pl = playlists.find((p) => p._id === playlistId);
                    if (item) {
                        favorites.push({
                            favoriteId: nextFavoriteId++,
                            id: item.id,
                            categoryId: item.categoryId,
                            playlistId,
                            playlistName: pl?.title ?? 'Source',
                            xtreamId: item.xtreamId,
                            type: item.type,
                            title: item.title,
                            posterUrl: item.posterUrl,
                            identityConflict: false,
                            addedAt: new Date().toISOString(),
                            position: favorites.length,
                        });
                    }
                    return true;
                }
                case 'list_favorites': {
                    const lockedSet = lockedCategoryIdsSet();
                    return favorites.filter((f) => {
                        if (args.playlistId && f.playlistId !== args.playlistId) return false;
                        if (args.contentType && f.type !== args.contentType) return false;
                        if (!args.includeLocked && lockedSet.has(Number(f.categoryId))) return false;
                        return true;
                    });
                }
                case 'reorder_favorites':
                    return null;
                case 'record_recently_viewed': {
                    const contentId = Number(args.contentId);
                    const playlistId = String(args.playlistId);
                    const item = contents.find((c) => c.id === contentId);
                    const pl = playlists.find((p) => p._id === playlistId);
                    if (item) {
                        const existing = recentlyViewed.findIndex((r) => r.id === contentId);
                        if (existing >= 0) recentlyViewed.splice(existing, 1);
                        recentlyViewed.unshift({
                            ...item,
                            playlistId,
                            playlistName: pl?.title ?? 'Source',
                            viewedAt: new Date().toISOString(),
                        });
                    }
                    return null;
                }
                case 'list_recently_viewed': {
                    const lockedSet = lockedCategoryIdsSet();
                    return recentlyViewed.filter(
                        (r) => !lockedSet.has(Number(r.categoryId))
                    );
                }
                case 'clear_recently_viewed':
                    recentlyViewed.length = 0;
                    return null;
                case 'save_playback_position': {
                    const pid = String(args.playlistId);
                    const input = args.input as Record<string, unknown>;
                    const idx = playbackPositions.findIndex(
                        (p) =>
                            p.playlistId === pid &&
                            p.contentXtreamId === input.contentXtreamId &&
                            p.contentType === input.contentType
                    );
                    const row = {
                        id: idx >= 0 ? playbackPositions[idx].id : playbackPositions.length + 1,
                        playlistId: pid,
                        ...input,
                        updatedAt: new Date().toISOString(),
                    };
                    if (idx >= 0) playbackPositions[idx] = row;
                    else playbackPositions.push(row);
                    return null;
                }
                case 'get_playback_position':
                    return (
                        playbackPositions.find(
                            (p) =>
                                p.playlistId === args.playlistId &&
                                p.contentXtreamId === args.contentXtreamId &&
                                p.contentType === args.contentType
                        ) ?? null
                    );
                case 'list_continue_watching':
                    return [];

                // Portals (Xtream / Stalker)
                case 'xtream_get_account_info': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    if (!pl) throw new Error('Playlist not found');
                    const res = await fetch(
                        `${pl.serverUrl}/player_api.php?username=${encodeURIComponent(String(pl.username))}&password=${encodeURIComponent(String(pl.password))}`
                    );
                    return res.json();
                }
                case 'xtream_get_vod_info': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    if (!pl) throw new Error('Playlist not found');
                    const res = await fetch(
                        `${pl.serverUrl}/player_api.php?username=${encodeURIComponent(String(pl.username))}&password=${encodeURIComponent(String(pl.password))}&action=get_vod_info&vod_id=${args.vodId}`
                    );
                    return res.json();
                }
                case 'xtream_get_series_info': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    if (!pl) throw new Error('Playlist not found');
                    const res = await fetch(
                        `${pl.serverUrl}/player_api.php?username=${encodeURIComponent(String(pl.username))}&password=${encodeURIComponent(String(pl.password))}&action=get_series_info&series_id=${args.seriesId}`
                    );
                    return res.json();
                }
                case 'xtream_get_short_epg': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    if (!pl) return [];
                    const res = await fetch(
                        `${pl.serverUrl}/player_api.php?username=${encodeURIComponent(String(pl.username))}&password=${encodeURIComponent(String(pl.password))}&action=get_short_epg&stream_id=${args.streamId}`
                    );
                    const data = (await res.json()) as {
                        epg_listings?: Array<Record<string, unknown>>;
                    };
                    return (data.epg_listings ?? []).map((e) => ({
                        id: String(e.id),
                        epgId: String(e.epg_id),
                        title: atob(String(e.title ?? '')),
                        description: atob(String(e.description ?? '')),
                        lang: String(e.lang ?? 'en'),
                        start: String(e.start),
                        stop: String(e.end),
                        channelId: String(e.channel_id),
                        startTimestamp: Number(e.start_timestamp),
                        stopTimestamp: Number(e.stop_timestamp),
                        hasArchive: Boolean(e.has_archive),
                    }));
                }
                case 'xtream_get_full_epg': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    if (!pl) return { totalChannels: 0, totalPrograms: 0 };
                    return parseAndStoreXmltv(`${pl.serverUrl}/xmltv.php`);
                }
                case 'stalker_get_account_info': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    return pl?.stalkerAccountInfo ?? null;
                }
                case 'stalker_get_ordered_list': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    if (!pl) throw new Error('Playlist not found');
                    const res = await fetch(
                        `${pl.portalUrl}?type=${args.mediaType}&action=get_ordered_list&category=${args.category}&p=${args.page}`
                    );
                    return res.json();
                }
                case 'stalker_get_seasons': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    if (!pl) throw new Error('Playlist not found');
                    const res = await fetch(
                        `${pl.portalUrl}?type=vod&action=get_ordered_list&movie_id=${encodeURIComponent(String(args.itemId))}`
                    );
                    const data = (await res.json()) as {
                        js?: { data?: Array<Record<string, unknown>> };
                    };
                    const rows = data.js?.data ?? [];
                    return {
                        mode: 'vod-lazy-series',
                        seasons: rows.map((row, idx) => ({
                            id: String(row.id ?? idx + 1),
                            videoId: String(args.itemId),
                            name: String(row.name ?? `Season ${idx + 1}`),
                            seasonNumber: idx + 1,
                            seasonKey: String(row.id ?? idx + 1),
                            episodes: ((row.series as number[]) ?? [1]).map((epNum) => ({
                                id: `${row.id}-${epNum}`,
                                episodeNum: epNum,
                                seasonNumber: idx + 1,
                                seasonKey: String(row.id ?? idx + 1),
                                title: `Episode ${epNum}`,
                                customSid: '',
                                seasonUnknown: false,
                                originalCmd: String(row.cmd ?? ''),
                            })),
                        })),
                    };
                }
                case 'stalker_create_link': {
                    const pl = playlists.find((p) => p._id === args.playlistId);
                    if (!pl) throw new Error('Playlist not found');
                    const res = await fetch(
                        `${pl.portalUrl}?type=${encodeURIComponent(String(args.mediaType ?? 'itv'))}&action=create_link&cmd=${encodeURIComponent(String(args.cmd ?? ''))}`
                    );
                    const data = (await res.json()) as { js?: { cmd?: string } };
                    const rawCmd = data.js?.cmd ?? `${initSeed.mockBaseUrl}/media/stream.m3u8`;
                    const streamUrl = rawCmd.replace(/^ffmpeg\s+/i, '').trim();
                    return { streamUrl, headers: {} };
                }
                case 'stalker_resolve_episode': {
                    return {
                        streamUrl: `${initSeed.mockBaseUrl}/media/movie.mp4`,
                        headers: {},
                    };
                }
                case 'stalker_get_short_epg':
                    return [];
                case 'stalker_get_epg_info':
                    return {};
                case 'reset_host_connectivity_guard':
                    return true;

                // EPG
                case 'import_xmltv':
                    return parseAndStoreXmltv(String(args.url ?? ''));
                case 'import_xmltv_text': {
                    const text = String(args.text ?? '').trim();
                    if (!text) throw new Error('XMLTV text must not be empty');
                    const label = String(args.sourceLabel ?? 'manual').trim() || 'manual';
                    return storeXmltvText(text, `pasted-xml://${label}`);
                }
                case 'import_xmltv_file':
                    return { totalChannels: 0, totalPrograms: 0 };
                case 'get_epg_channels': {
                    const s = String(args.search ?? '').trim().toLowerCase();
                    if (!s) return epgChannels;
                    return epgChannels.filter((c) => {
                        const id = String(c.id).toLowerCase();
                        const dn = ((c.displayName as Array<{ value: string }>)?.[0]?.value ?? '').toLowerCase();
                        return id.includes(s) || dn.includes(s);
                    });
                }
                case 'get_epg_programs': {
                    const channelId = String(args.channelId ?? '');
                    const mapping = epgMappings.find((m) => m.channelKey === channelId);
                    const targetId = mapping ? String(mapping.epgChannelId) : channelId;
                    return epgPrograms.filter((p) => p.channel === targetId);
                }
                case 'get_now_playing_batch': {
                    const ids = (args.channelIds as string[]) ?? [];
                    const nowSec = Number(args.nowEpochSecs ?? Math.floor(Date.now() / 1000));
                    return ids.map((channelId) => {
                        const mapping = epgMappings.find((m) => m.channelKey === channelId);
                        const targetId = mapping ? String(mapping.epgChannelId) : channelId;
                        const progs = epgPrograms.filter((p) => p.channel === targetId);
                        const current = progs.find((p) => {
                            const s = parseCompactTimeSecs(String(p.start));
                            const e = parseCompactTimeSecs(String(p.stop));
                            return s !== null && e !== null && nowSec >= s && nowSec < e;
                        });
                        const next = progs.find((p) => {
                            const s = parseCompactTimeSecs(String(p.start));
                            return s !== null && s > nowSec;
                        });
                        return { channelId, current, next };
                    });
                }
                case 'save_epg_mapping': {
                    const key = String(args.channelKey);
                    const idx = epgMappings.findIndex((m) => m.channelKey === key);
                    const entry = {
                        id: idx >= 0 ? epgMappings[idx].id : epgMappings.length + 1,
                        channelKey: key,
                        epgChannelId: String(args.epgChannelId),
                        playlistId: args.playlistId,
                    };
                    if (idx >= 0) epgMappings[idx] = entry;
                    else epgMappings.push(entry);
                    return null;
                }
                case 'delete_epg_mapping': {
                    const idx = epgMappings.findIndex((m) => m.channelKey === args.channelKey);
                    if (idx >= 0) epgMappings.splice(idx, 1);
                    return null;
                }

                // TMDB
                case 'tmdb_search':
                case 'tmdb_trending':
                case 'tmdb_recommendations':
                    return [];
                case 'tmdb_details':
                case 'tmdb_person':
                    return null;
                case 'tmdb_validate_key':
                    return true;
                case 'tmdb_clear_cache':
                    return 0;

                // Player Hybrid (NativeHwnd / WglOffscreen / ShakaWeb)
                case 'mpv_create_hwnd_session': {
                    const sessionId = `hwnd-${nextMpvSession++}`;
                    const snap = makeSnapshot(sessionId, {
                        title: ((args.config as Record<string, unknown>)?.title as string) ?? 'Live',
                    });
                    mpvSessions.set(sessionId, snap);
                    return snap;
                }
                case 'mpv_create_wgl_session': {
                    const sessionId = `wgl-${nextMpvSession++}`;
                    const snap = makeSnapshot(sessionId, {
                        title: ((args.config as Record<string, unknown>)?.title as string) ?? 'Multiview',
                        muted: Number((args.config as Record<string, unknown>)?.initialVolume ?? 100) === 0,
                    });
                    mpvSessions.set(sessionId, snap);
                    return snap;
                }
                case 'mpv_load_stream': {
                    const sid = String(args.sessionId);
                    const req = (args.request ?? {}) as Record<string, unknown>;
                    const snap = makeSnapshot(sid, {
                        streamUrl: req.streamUrl ?? '',
                        title: req.title ?? 'Stream',
                        status: 'playing',
                    });
                    mpvSessions.set(sid, snap);
                    emitEvent('mpv://snapshot', snap);
                    return null;
                }
                case 'mpv_set_bounds':
                    return null;
                case 'mpv_set_hidden':
                    return null;
                case 'mpv_command': {
                    const sid = String(args.sessionId);
                    const command = (args.command ?? {}) as Record<string, unknown>;
                    const cur = makeSnapshot(sid);
                    if (command.type === 'set-paused') {
                        cur.status = command.paused ? 'paused' : 'playing';
                    } else if (command.type === 'set-muted') {
                        cur.muted = Boolean(command.muted);
                    } else if (command.type === 'set-volume') {
                        cur.volume = Number(command.volume ?? 100);
                    }
                    mpvSessions.set(sid, cur);
                    emitEvent('mpv://snapshot', cur);
                    return cur;
                }
                case 'mpv_get_frame': {
                    const seq = nextWglSeq++;
                    const w = 2;
                    const h = 2;
                    const buf = new ArrayBuffer(24 + w * h * 4);
                    const view = new DataView(buf);
                    view.setUint32(0, w, true);
                    view.setUint32(4, h, true);
                    view.setBigUint64(8, 1n, true);
                    view.setBigUint64(16, BigInt(seq), true);
                    return buf;
                }
                case 'mpv_dispose_session': {
                    mpvSessions.delete(String(args.sessionId));
                    return null;
                }
                case 'mpv_multiview_set_audio_slot': {
                    multiviewAudioSlot = args.slot === undefined ? null : Number(args.slot);
                    return null;
                }
                case 'launch_external_player':
                    return {
                        sessionId: 'ext-1',
                        player: 'mpv',
                        reused: false,
                        streamUrl: '',
                        title: 'External',
                    };
                case 'close_external_player':
                    return null;
                case 'get_shaka_proxy_url': {
                    const streamUrl = String(args.streamUrl ?? '');
                    return `${initSeed.mockBaseUrl}/shaka-proxy?url=${encodeURIComponent(streamUrl)}&token=e2e-token`;
                }

                // Downloads
                case 'download_list':
                    return [...downloads];
                case 'download_enqueue': {
                    const input = (args.input ?? {}) as Record<string, unknown>;
                    const now = new Date().toISOString();
                    const item = {
                        id: nextDownloadId++,
                        playlistId: String(input.playlistId ?? 'default'),
                        xtreamId: Number(input.xtreamId ?? 0),
                        contentType: String(input.contentType ?? 'vod'),
                        programmeStart: Number(input.programmeStart ?? 0),
                        catchup: input.catchup,
                        seriesXtreamId: input.seriesXtreamId,
                        seasonNumber: input.seasonNumber,
                        episodeNumber: input.episodeNumber,
                        episodeIdentityScope: input.episodeIdentityScope,
                        title: String(input.title ?? 'Download'),
                        url: String(input.url ?? ''),
                        posterUrl: input.posterUrl,
                        metadataSnapshot: input.metadataSnapshot,
                        status: 'downloading',
                        bytesDownloaded: 16384,
                        totalBytes: 65536,
                        createdAt: now,
                        updatedAt: now,
                    };
                    downloads.unshift(item);
                    return item;
                }
                case 'download_pause': {
                    const d = downloads.find((item) => item.id === args.id);
                    if (d) {
                        d.status = 'paused';
                        d.updatedAt = new Date().toISOString();
                        emitEvent('download://progress', {
                            id: d.id,
                            status: 'paused',
                            bytesDownloaded: d.bytesDownloaded,
                            totalBytes: d.totalBytes,
                        });
                    }
                    return null;
                }
                case 'download_resume': {
                    const d = downloads.find((item) => item.id === args.id);
                    if (d) {
                        d.status = 'completed';
                        d.bytesDownloaded = d.totalBytes ?? 65536;
                        d.filePath = `C:\\Users\\Test\\Downloads\\${d.id}.mp4`;
                        d.updatedAt = new Date().toISOString();
                        emitEvent('download://progress', {
                            id: d.id,
                            status: 'completed',
                            bytesDownloaded: d.bytesDownloaded,
                            totalBytes: d.totalBytes,
                            filePath: d.filePath,
                        });
                    }
                    return null;
                }
                case 'download_cancel': {
                    const d = downloads.find((item) => item.id === args.id);
                    if (d) d.status = 'canceled';
                    return null;
                }
                case 'download_retry': {
                    const d = downloads.find((item) => item.id === args.id);
                    if (d) d.status = 'downloading';
                    return null;
                }
                case 'download_remove': {
                    const idx = downloads.findIndex((item) => item.id === args.id);
                    if (idx >= 0) downloads.splice(idx, 1);
                    return null;
                }
                case 'download_clear_completed': {
                    let removed = 0;
                    for (let i = downloads.length - 1; i >= 0; i--) {
                        if (downloads[i].status === 'completed') {
                            downloads.splice(i, 1);
                            removed++;
                        }
                    }
                    return removed;
                }
                case 'download_redownload_missing':
                    return null;
                case 'download_reveal_file':
                    return null;
                case 'media_tools_status':
                    return {
                        nM3u8dlRe: {
                            kind: 'n-m3u8dl-re',
                            available: true,
                            path: 'C:\\Tools\\N_m3u8DL-RE.exe',
                            source: 'sidecar',
                        },
                        ffmpeg: {
                            kind: 'ffmpeg',
                            available: true,
                            path: 'C:\\Tools\\ffmpeg.exe',
                            source: 'path',
                        },
                    };
                case 'artwork_cache_url':
                    return `${initSeed.mockBaseUrl}/artwork/poster.png`;

                // DVR
                case 'dvr_list':
                    return [...recordings];
                case 'dvr_start_manual': {
                    const input = (args.input ?? {}) as Record<string, unknown>;
                    const now = new Date().toISOString();
                    const rec = {
                        id: nextRecordingId++,
                        sessionId: `dvr-${nextRecordingId}`,
                        status: 'recording',
                        recorderKind: 'dvr-manual',
                        filePath: `C:\\Users\\Test\\Videos\\dvr-${nextRecordingId}.ts`,
                        fileSizeBytes: 1024 * 512,
                        channelName: String(input.channelName ?? 'Channel'),
                        programTitle: input.programTitle,
                        playlistId: input.playlistId,
                        startedAt: now,
                        streamUrl: input.streamUrl,
                        createdAt: now,
                        updatedAt: now,
                    };
                    recordings.unshift(rec);
                    return rec;
                }
                case 'dvr_stop': {
                    const rec = recordings.find((r) => r.id === args.recordingId);
                    if (rec) {
                        rec.status = 'completed';
                        rec.endedAt = new Date().toISOString();
                        emitEvent('dvr://status', {
                            id: rec.id,
                            status: 'completed',
                            filePath: rec.filePath,
                            fileSizeBytes: rec.fileSizeBytes,
                        });
                    }
                    return null;
                }
                case 'dvr_schedule': {
                    const input = (args.input ?? {}) as Record<string, unknown>;
                    const now = new Date().toISOString();
                    const rec = {
                        id: nextRecordingId++,
                        status: 'scheduled',
                        recorderKind: 'dvr-scheduled',
                        fileSizeBytes: 0,
                        channelName: String(input.channelName ?? 'Channel'),
                        programTitle: input.programTitle,
                        playlistId: input.playlistId,
                        scheduledStart: input.scheduledStart,
                        scheduledStop: input.scheduledStop,
                        createdAt: now,
                        updatedAt: now,
                    };
                    recordings.unshift(rec);
                    return rec;
                }
                case 'dvr_cancel_schedule': {
                    const idx = recordings.findIndex((r) => r.id === args.id);
                    if (idx >= 0) {
                        recordings.splice(idx, 1);
                        return true;
                    }
                    return false;
                }
                case 'dvr_delete_recording': {
                    const idx = recordings.findIndex((r) => r.id === args.id);
                    if (idx >= 0) recordings.splice(idx, 1);
                    return null;
                }

                // Remote control
                case 'remote_get_status':
                    return {
                        running: Boolean(settings.remoteControl),
                        port: settings.remoteControlPort,
                        status: {
                            portal: 'unknown',
                            isLiveView: false,
                            supportsVolume: false,
                        },
                    };
                case 'remote_update_status':
                    return {
                        portal: 'unknown',
                        isLiveView: false,
                        supportsVolume: false,
                        ...(args.update as Record<string, unknown>),
                    };
                case 'remote_start_server':
                    return Number(args.port ?? settings.remoteControlPort);
                case 'remote_stop_server':
                    return null;

                // App metadata & updater
                case 'plugin:app|version':
                    return '0.1.1';
                case 'plugin:updater|check':
                    return null;
                case 'plugin:process|restart':
                    return null;
                case 'prepare_for_update_restart':
                    return null;

                default:
                    throw new Error(`Unhandled Tauri IPC command in E2E shim: ${cmd}`);
            }
        }

        win.__TAURI_INTERNALS__ = {
            metadata: {
                currentWindow: { label: 'main' },
                currentWebview: { label: 'main', windowLabel: 'main' },
            },
            transformCallback(callback: (data: unknown) => void, once = false) {
                const id = nextCallbackId++;
                callbacks.set(id, (data: unknown) => {
                    if (once) callbacks.delete(id);
                    callback(data);
                });
                return id;
            },
            unregisterCallback(id: number) {
                callbacks.delete(id);
            },
            convertFileSrc(filePath: string) {
                return filePath;
            },
            invoke(cmd: string, args?: Record<string, unknown>) {
                return handleCommand(cmd, args ?? {});
            },
        };

        win.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
            unregisterListener(event: string, eventId: number) {
                eventListeners.get(event)?.delete(eventId);
            },
        };

        win.__SV_E2E__ = {
            getIpcCalls: () => [...ipcCalls],
            getMultiviewAudioSlot: () => multiviewAudioSlot,
            emitEvent,
        };
    }, seed);
}
