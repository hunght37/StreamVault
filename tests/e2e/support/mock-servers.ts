import http, { type IncomingMessage, type ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';

export interface MockServersHandle {
    baseUrl: string;
    port: number;
    m3uUrl: string;
    m3uClearKeyUrl: string;
    xtreamBaseUrl: string;
    stalkerPortalUrl: string;
    stalkerDiscoveryBaseUrl: string;
    xmltvUrl: string;
    mp4DownloadUrl: string;
    posterUrl: string;
    liveHlsUrl: string;
    clearkeyMpdUrl: string;
    requests: Array<{ method: string; url: string }>;
    stop: () => Promise<void>;
}

const TINY_PNG_BASE64 =
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';

function formatXmltvTimestamp(date: Date): string {
    const pad = (n: number) => String(n).padStart(2, '0');
    return (
        `${date.getUTCFullYear()}${pad(date.getUTCMonth() + 1)}${pad(date.getUTCDate())}` +
        `${pad(date.getUTCHours())}${pad(date.getUTCMinutes())}${pad(date.getUTCSeconds())} +0000`
    );
}

function buildDynamicXmltv(): string {
    const now = Date.now();
    const pastStart = new Date(now - 90 * 60_000);
    const pastStop = new Date(now - 30 * 60_000);
    const liveStart = new Date(now - 30 * 60_000);
    const liveStop = new Date(now + 30 * 60_000);
    const nextStart = new Date(now + 30 * 60_000);
    const nextStop = new Date(now + 90 * 60_000);

    return `<?xml version="1.0" encoding="UTF-8"?>
<tv generator-info-name="StreamVault-Synthetic-EPG">
  <channel id="aurora-news.fictional">
    <display-name lang="en">Aurora News HD</display-name>
  </channel>
  <channel id="atlas-sports.fictional">
    <display-name lang="en">Atlas Sports 1</display-name>
  </channel>
  <programme start="${formatXmltvTimestamp(pastStart)}" stop="${formatXmltvTimestamp(pastStop)}" channel="aurora-news.fictional">
    <title lang="en">Morning Archive Report</title>
    <desc lang="en">Earlier synthetic archive broadcast for catch-up tests.</desc>
    <category lang="en">News</category>
  </programme>
  <programme start="${formatXmltvTimestamp(liveStart)}" stop="${formatXmltvTimestamp(liveStop)}" channel="aurora-news.fictional">
    <title lang="en">Global Evening Desk</title>
    <desc lang="en">Live synthetic news bulletin currently on air.</desc>
    <category lang="en">News</category>
  </programme>
  <programme start="${formatXmltvTimestamp(nextStart)}" stop="${formatXmltvTimestamp(nextStop)}" channel="aurora-news.fictional">
    <title lang="en">Nightline Horizon</title>
    <desc lang="en">Upcoming synthetic broadcast available for DVR scheduling.</desc>
    <category lang="en">Documentary</category>
    <episode-num system="onscreen">S01E04</episode-num>
  </programme>
  <programme start="${formatXmltvTimestamp(liveStart)}" stop="${formatXmltvTimestamp(liveStop)}" channel="atlas-sports.fictional">
    <title lang="en">Continental Cup Qualifier</title>
    <desc lang="en">Synthetic live sporting match.</desc>
    <category lang="en">Sports</category>
  </programme>
  <programme start="${formatXmltvTimestamp(nextStart)}" stop="${formatXmltvTimestamp(nextStop)}" channel="atlas-sports.fictional">
    <title lang="en">Post-Match Analysis</title>
    <desc lang="en">Synthetic studio breakdown.</desc>
    <category lang="en">Sports</category>
  </programme>
</tv>`;
}

function buildMinimalMpd(baseUrl: string): string {
    return `<?xml version="1.0" encoding="UTF-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" xmlns:cenc="urn:mpeg:cenc:2013" type="static" mediaPresentationDuration="PT0H1M0S" minBufferTime="PT2S" profiles="urn:mpeg:dash:profile:isoff-on-demand:2011">
  <Period>
    <AdaptationSet mimeType="video/mp4" codecs="avc1.42E01E">
      <ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" value="cenc" cenc:default_KID="00112233-4455-6677-8899-aabbccddeeff"/>
      <Representation id="1" bandwidth="800000" width="640" height="360">
        <BaseURL>${baseUrl}/media/movie.mp4</BaseURL>
      </Representation>
    </AdaptationSet>
  </Period>
</MPD>`;
}

function setCorsHeaders(res: ServerResponse): void {
    res.setHeader('Access-Control-Allow-Origin', '*');
    res.setHeader('Access-Control-Allow-Methods', 'GET, POST, OPTIONS, HEAD');
    res.setHeader('Access-Control-Allow-Headers', '*');
    res.setHeader('Access-Control-Expose-Headers', '*');
}

function sendJson(res: ServerResponse, data: unknown, status = 200): void {
    setCorsHeaders(res);
    res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8' });
    res.end(JSON.stringify(data));
}

function sendText(
    res: ServerResponse,
    body: string,
    contentType = 'text/plain; charset=utf-8',
    status = 200
): void {
    setCorsHeaders(res);
    res.writeHead(status, { 'Content-Type': contentType });
    res.end(body);
}

export async function startMockServers(): Promise<MockServersHandle> {
    const requests: Array<{ method: string; url: string }> = [];
    const syntheticMp4Bytes = Buffer.alloc(1024 * 64, 0x42);
    const tinyPngBytes = Buffer.from(TINY_PNG_BASE64, 'base64');

    let port = 0;

    const server = http.createServer((req: IncomingMessage, res: ServerResponse) => {
        const rawUrl = req.url ?? '/';
        const method = req.method ?? 'GET';
        requests.push({ method, url: rawUrl });
        setCorsHeaders(res);

        if (method === 'OPTIONS') {
            res.writeHead(204);
            res.end();
            return;
        }

        const parsed = new URL(rawUrl, `http://127.0.0.1:${port || 80}`);
        const pathname = parsed.pathname;
        const baseUrl = `http://127.0.0.1:${port}`;

        // 1. Health
        if (pathname === '/health') {
            sendJson(res, { status: 'ok', port });
            return;
        }

        // 2. M3U endpoints
        if (pathname === '/playlist.m3u') {
            const m3u = [
                `#EXTM3U url-tvg="${baseUrl}/guide.xml"`,
                `#EXTINF:-1 tvg-id="aurora-news.fictional" tvg-name="Aurora News HD" tvg-logo="${baseUrl}/artwork/poster.png" group-title="News",Aurora News HD`,
                `${baseUrl}/media/stream.m3u8`,
                `#EXTINF:-1 tvg-id="atlas-sports.fictional" tvg-name="Atlas Sports 1" tvg-rec="3" catchup="shift" catchup-days="3" group-title="Sports",Atlas Sports 1`,
                `${baseUrl}/media/stream.m3u8`,
                `#EXTINF:-1 tvg-id="bosphorus.fictional" tvg-name="İnşaat TV" group-title="Culture",Bosphorus İnşaat TV`,
                `${baseUrl}/media/stream.m3u8`,
                `#EXTINF:-1 tvg-id="horizon-radio.fictional" radio="true" group-title="Radio",Radio Horizon FM`,
                `${baseUrl}/media/stream.m3u8`,
            ].join('\n');
            sendText(res, m3u, 'audio/x-mpegurl; charset=utf-8');
            return;
        }

        if (pathname === '/playlist-clearkey.m3u') {
            const m3u = [
                '#EXTM3U',
                '#EXTINF:-1 tvg-id="clearkey-demo" group-title="Protected",ClearKey Cinema Test',
                '#KODIPROP:inputstream.adaptive.license_type=org.w3.clearkey',
                '#KODIPROP:inputstream.adaptive.license_key=00112233445566778899aabbccddeeff:ffeeddccbbaa99887766554433221100',
                `${baseUrl}/media/clearkey/manifest.mpd`,
            ].join('\n');
            sendText(res, m3u, 'audio/x-mpegurl; charset=utf-8');
            return;
        }

        // 3. XMLTV guide
        if (pathname === '/guide.xml' || pathname === '/xmltv.php') {
            sendText(res, buildDynamicXmltv(), 'application/xml; charset=utf-8');
            return;
        }

        // 4. Xtream Codes player_api.php
        if (pathname === '/player_api.php') {
            const action = parsed.searchParams.get('action') ?? '';
            const user = parsed.searchParams.get('username') ?? 'demo';

            if (!action || action === 'get_account_info') {
                const nowSec = Math.floor(Date.now() / 1000);
                sendJson(res, {
                    user_info: {
                        username: user,
                        status: 'Active',
                        auth: 1,
                        exp_date: String(nowSec + 86400 * 30),
                        is_trial: '0',
                        active_cons: '0',
                        max_connections: '2',
                        allowed_output_formats: ['m3u8', 'ts'],
                    },
                    server_info: {
                        url: '127.0.0.1',
                        port: String(port),
                        server_protocol: 'http',
                        timezone: 'UTC',
                        timestamp_now: nowSec,
                        time_now: new Date(nowSec * 1000).toISOString().slice(0, 19).replace('T', ' '),
                    },
                });
                return;
            }

            if (action === 'get_live_categories') {
                sendJson(res, [
                    { category_id: '101', category_name: 'News & World', parent_id: 0 },
                    { category_id: '102', category_name: 'Sports Live', parent_id: 0 },
                ]);
                return;
            }

            if (action === 'get_vod_categories') {
                sendJson(res, [
                    { category_id: '201', category_name: 'Feature Films', parent_id: 0 },
                    { category_id: '202', category_name: 'Restricted Vault', parent_id: 0 },
                ]);
                return;
            }

            if (action === 'get_series_categories') {
                sendJson(res, [
                    { category_id: '301', category_name: 'Sci-Fi Originals', parent_id: 0 },
                ]);
                return;
            }

            if (action === 'get_live_streams') {
                sendJson(res, [
                    {
                        num: 1,
                        name: 'Xtream Aurora Live',
                        stream_type: 'live',
                        stream_id: 10001,
                        stream_icon: `${baseUrl}/artwork/poster.png`,
                        epg_channel_id: 'aurora-news.fictional',
                        category_id: '101',
                        tv_archive: 1,
                        tv_archive_duration: 3,
                    },
                    {
                        num: 2,
                        name: 'Xtream Atlas Sports',
                        stream_type: 'live',
                        stream_id: 10002,
                        stream_icon: `${baseUrl}/artwork/poster.png`,
                        epg_channel_id: 'atlas-sports.fictional',
                        category_id: '102',
                        tv_archive: 0,
                        tv_archive_duration: 0,
                    },
                ]);
                return;
            }

            if (action === 'get_vod_streams') {
                sendJson(res, [
                    {
                        num: 1,
                        name: 'Black Harbor',
                        stream_type: 'movie',
                        stream_id: 20001,
                        stream_icon: `${baseUrl}/artwork/poster.png`,
                        rating: '8.4',
                        added: String(Math.floor(Date.now() / 1000) - 3600),
                        category_id: '201',
                        container_extension: 'mp4',
                    },
                    {
                        num: 2,
                        name: 'Midnight Archive',
                        stream_type: 'movie',
                        stream_id: 20002,
                        stream_icon: `${baseUrl}/artwork/poster.png`,
                        rating: '7.1',
                        added: String(Math.floor(Date.now() / 1000) - 7200),
                        category_id: '202',
                        container_extension: 'mp4',
                    },
                ]);
                return;
            }

            if (action === 'get_series') {
                sendJson(res, [
                    {
                        num: 1,
                        name: 'Skyline Sentinels',
                        series_id: 30001,
                        cover: `${baseUrl}/artwork/poster.png`,
                        plot: 'Fictional orbital defense drama.',
                        rating: '8.9',
                        last_modified: String(Math.floor(Date.now() / 1000) - 1800),
                        category_id: '301',
                    },
                ]);
                return;
            }

            if (action === 'get_vod_info') {
                const vodId = parsed.searchParams.get('vod_id') ?? '20001';
                sendJson(res, {
                    info: {
                        name: vodId === '20002' ? 'Midnight Archive' : 'Black Harbor',
                        plot: 'A synthetic detective investigates signal anomalies in a misty coastal port.',
                        duration_secs: 5400,
                        releasedate: '2025-04-12',
                        rating: '8.4',
                        tmdb_id: 990001,
                        movie_image: `${baseUrl}/artwork/poster.png`,
                        backdrop_path: [`${baseUrl}/artwork/poster.png`],
                    },
                    movie_data: {
                        stream_id: Number(vodId),
                        name: vodId === '20002' ? 'Midnight Archive' : 'Black Harbor',
                        container_extension: 'mp4',
                    },
                });
                return;
            }

            if (action === 'get_series_info') {
                sendJson(res, {
                    info: {
                        name: 'Skyline Sentinels',
                        plot: 'Two synthetic seasons of orbital relay engineers.',
                        cover: `${baseUrl}/artwork/poster.png`,
                        backdrop_path: [`${baseUrl}/artwork/poster.png`],
                        rating: '8.9',
                        releaseDate: '2025-01-15',
                    },
                    seasons: [
                        { season_number: 1, name: 'Season 1' },
                        { season_number: 2, name: 'Season 2' },
                    ],
                    episodes: {
                        '1': [
                            {
                                id: '31001',
                                episode_num: 1,
                                title: 'First Beacon',
                                container_extension: 'mp4',
                                info: {
                                    plot: 'Pilot signal check.',
                                    duration: '42:00',
                                    movie_image: `${baseUrl}/artwork/poster.png`,
                                },
                            },
                            {
                                id: '31002',
                                episode_num: 2,
                                title: 'Silent Orbit',
                                container_extension: 'mp4',
                                info: {
                                    plot: 'Tracking relay drift.',
                                    duration: '44:00',
                                    movie_image: `${baseUrl}/artwork/poster.png`,
                                },
                            },
                        ],
                        '2': [
                            {
                                id: '32001',
                                episode_num: 1,
                                title: 'Solar Return',
                                container_extension: 'mp4',
                                info: {
                                    plot: 'Season two opener.',
                                    duration: '45:00',
                                    movie_image: `${baseUrl}/artwork/poster.png`,
                                },
                            },
                        ],
                    },
                });
                return;
            }

            if (action === 'get_short_epg') {
                const nowSec = Math.floor(Date.now() / 1000);
                sendJson(res, {
                    epg_listings: [
                        {
                            id: '9001',
                            epg_id: 'aurora-news.fictional',
                            title: Buffer.from('Global Evening Desk').toString('base64'),
                            description: Buffer.from('Live synthetic bulletin').toString('base64'),
                            lang: 'en',
                            start: new Date((nowSec - 1800) * 1000).toISOString(),
                            end: new Date((nowSec + 1800) * 1000).toISOString(),
                            start_timestamp: nowSec - 1800,
                            stop_timestamp: nowSec + 1800,
                            channel_id: 'aurora-news.fictional',
                            has_archive: 1,
                        },
                    ],
                });
                return;
            }
        }

        // 5. Stalker/Ministra Portal endpoints
        if (
            pathname === '/portal.php' ||
            pathname === '/stalker_portal/server/load.php' ||
            pathname === '/server/load.php'
        ) {
            const type = parsed.searchParams.get('type') ?? '';
            const action = parsed.searchParams.get('action') ?? '';
            const mediaType = parsed.searchParams.get('media_type') ?? type;

            if (action === 'handshake') {
                sendJson(res, {
                    js: {
                        token: 'mock-stalker-token-01',
                        random: 'nonce-42',
                        not_valid: 0,
                    },
                });
                return;
            }

            if (action === 'get_profile') {
                sendJson(res, {
                    js: {
                        id: 1,
                        login: 'stb_demo',
                        status: 1,
                        tariff_plan_name: 'Synthetic Fiber TV',
                        expire_date: Math.floor(Date.now() / 1000) + 86400 * 60,
                        watchdog_timeout: 120,
                    },
                });
                return;
            }

            if (action === 'do_auth') {
                sendJson(res, { js: true });
                return;
            }

            if (action === 'get_events') {
                sendJson(res, { js: { data: [] } });
                return;
            }

            if (action === 'get_genres' || action === 'get_categories') {
                if (mediaType === 'vod') {
                    sendJson(res, {
                        js: [
                            { id: '1', title: 'Stalker Cinema' },
                        ],
                    });
                    return;
                }
                if (mediaType === 'series') {
                    sendJson(res, {
                        js: [
                            { id: '1', title: 'Stalker Series' },
                        ],
                    });
                    return;
                }
                sendJson(res, {
                    js: [
                        { id: '1', title: 'Stalker News' },
                        { id: '2', title: 'Stalker Sports' },
                    ],
                });
                return;
            }

            if (action === 'get_ordered_list') {
                const movieId = parsed.searchParams.get('movie_id');
                if (movieId) {
                    sendJson(res, {
                        js: {
                            total_items: 2,
                            data: [
                                {
                                    id: '1',
                                    name: 'Season 1',
                                    series: [1, 2],
                                    cmd: 'ffmpeg http://127.0.0.1/stalker/s1',
                                },
                                {
                                    id: '2',
                                    name: 'Season 2',
                                    series: [1],
                                    cmd: 'ffmpeg http://127.0.0.1/stalker/s2',
                                },
                            ],
                        },
                    });
                    return;
                }
                if (mediaType === 'vod') {
                    sendJson(res, {
                        js: {
                            total_items: 1,
                            data: [
                                {
                                    id: '501',
                                    name: 'Signal House (1-9 season)',
                                    cmd: 'ffmpeg http://127.0.0.1/stalker/vod/501',
                                    pic: `${baseUrl}/artwork/poster.png`,
                                    series: [1, 2, 3],
                                },
                            ],
                        },
                    });
                    return;
                }
                if (mediaType === 'series') {
                    sendJson(res, {
                        js: {
                            total_items: 1,
                            data: [
                                {
                                    id: '601',
                                    name: 'Ministra Chronicles',
                                    is_series: 1,
                                    cmd: 'ffmpeg http://127.0.0.1/stalker/series/601',
                                    pic: `${baseUrl}/artwork/poster.png`,
                                },
                            ],
                        },
                    });
                    return;
                }
                sendJson(res, {
                    js: {
                        total_items: 2,
                        data: [
                            {
                                id: '101',
                                number: '1',
                                name: 'Stalker One HD',
                                tv_genre_id: '1',
                                cmd: 'ffrt4://ch/101',
                                logo: `${baseUrl}/artwork/poster.png`,
                                use_http_tmp_link: '1',
                            },
                            {
                                id: '102',
                                number: '2',
                                name: 'Stalker Arena',
                                tv_genre_id: '2',
                                cmd: 'ffrt4://ch/102',
                                logo: `${baseUrl}/artwork/poster.png`,
                                use_http_tmp_link: '1',
                            },
                        ],
                    },
                });
                return;
            }

            if (action === 'create_link') {
                sendJson(res, {
                    js: {
                        cmd: `ffmpeg ${baseUrl}/media/stream.m3u8`,
                    },
                });
                return;
            }
        }

        if (pathname === '/c' || pathname === '/c/') {
            res.writeHead(302, { Location: `${baseUrl}/stalker_portal/server/load.php` });
            res.end();
            return;
        }

        // 6. Media & Shaka proxy endpoints
        if (pathname === '/media/stream.m3u8' || pathname.startsWith('/live/')) {
            const hls = [
                '#EXTM3U',
                '#EXT-X-VERSION:3',
                '#EXT-X-TARGETDURATION:4',
                '#EXT-X-MEDIA-SEQUENCE:0',
                '#EXTINF:4.0,',
                `${baseUrl}/media/seg0.ts`,
                '#EXT-X-ENDLIST',
            ].join('\n');
            sendText(res, hls, 'application/vnd.apple.mpegurl');
            return;
        }

        if (pathname === '/media/seg0.ts') {
            const ts = Buffer.alloc(188 * 4, 0);
            for (let i = 0; i < 4; i++) {
                ts[i * 188] = 0x47;
            }
            res.writeHead(200, {
                'Content-Type': 'video/mp2t',
                'Content-Length': String(ts.length),
            });
            res.end(ts);
            return;
        }

        if (pathname === '/media/clearkey/manifest.mpd') {
            sendText(res, buildMinimalMpd(baseUrl), 'application/dash+xml');
            return;
        }

        if (pathname === '/media/movie.mp4' || pathname.startsWith('/movie/') || pathname.startsWith('/series/')) {
            const rangeHeader = req.headers.range;
            if (rangeHeader) {
                const match = /^bytes=(\d+)-(\d*)$/.exec(rangeHeader);
                if (match) {
                    const start = Number.parseInt(match[1], 10);
                    const end = match[2]
                        ? Math.min(syntheticMp4Bytes.length - 1, Number.parseInt(match[2], 10))
                        : syntheticMp4Bytes.length - 1;
                    const slice = syntheticMp4Bytes.subarray(start, end + 1);
                    res.writeHead(206, {
                        'Content-Type': 'video/mp4',
                        'Accept-Ranges': 'bytes',
                        'Content-Range': `bytes ${start}-${end}/${syntheticMp4Bytes.length}`,
                        'Content-Length': String(slice.length),
                    });
                    res.end(slice);
                    return;
                }
            }
            res.writeHead(200, {
                'Content-Type': 'video/mp4',
                'Accept-Ranges': 'bytes',
                'Content-Length': String(syntheticMp4Bytes.length),
            });
            res.end(syntheticMp4Bytes);
            return;
        }

        if (pathname === '/artwork/poster.png') {
            res.writeHead(200, {
                'Content-Type': 'image/png',
                'Content-Length': String(tinyPngBytes.length),
            });
            res.end(tinyPngBytes);
            return;
        }

        if (pathname === '/shaka-proxy') {
            const target = parsed.searchParams.get('url');
            if (!target) {
                sendText(res, 'Missing url', 'text/plain', 400);
                return;
            }
            if (target.endsWith('.mpd')) {
                sendText(res, buildMinimalMpd(baseUrl), 'application/dash+xml');
                return;
            }
            res.writeHead(200, {
                'Content-Type': 'video/mp4',
                'Content-Length': String(syntheticMp4Bytes.length),
            });
            res.end(syntheticMp4Bytes);
            return;
        }

        sendText(res, 'Not found', 'text/plain', 404);
    });

    await new Promise<void>((resolve, reject) => {
        server.once('error', reject);
        server.listen(0, '127.0.0.1', () => resolve());
    });

    const addr = server.address() as AddressInfo;
    port = addr.port;
    const baseUrl = `http://127.0.0.1:${port}`;

    return {
        baseUrl,
        port,
        m3uUrl: `${baseUrl}/playlist.m3u`,
        m3uClearKeyUrl: `${baseUrl}/playlist-clearkey.m3u`,
        xtreamBaseUrl: baseUrl,
        stalkerPortalUrl: `${baseUrl}/portal.php`,
        stalkerDiscoveryBaseUrl: `${baseUrl}/c`,
        xmltvUrl: `${baseUrl}/guide.xml`,
        mp4DownloadUrl: `${baseUrl}/media/movie.mp4`,
        posterUrl: `${baseUrl}/artwork/poster.png`,
        liveHlsUrl: `${baseUrl}/media/stream.m3u8`,
        clearkeyMpdUrl: `${baseUrl}/media/clearkey/manifest.mpd`,
        requests,
        stop: () =>
            new Promise<void>((resolve, reject) => {
                server.close((err) => (err ? reject(err) : resolve()));
            }),
    };
}
