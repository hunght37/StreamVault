import { Film } from 'lucide-react';

export interface TrailerBackdropProps {
    trailerUrl?: string;
    backdropUrl?: string;
    posterUrl?: string;
    enabled: boolean;
    title: string;
}

function resolveYoutubeEmbedUrl(raw: string): string | null {
    const trimmed = raw.trim();
    if (!trimmed) {
        return null;
    }
    if (/^[a-zA-Z0-9_-]{11}$/u.test(trimmed)) {
        return `https://www.youtube-nocookie.com/embed/${trimmed}?autoplay=1&mute=1&controls=0&loop=1&playlist=${trimmed}`;
    }
    try {
        const parsed = new URL(trimmed);
        const host = parsed.hostname.toLowerCase();
        if (host.includes('youtube.com')) {
            const v = parsed.searchParams.get('v');
            if (v) {
                return `https://www.youtube-nocookie.com/embed/${encodeURIComponent(v)}?autoplay=1&mute=1&controls=0`;
            }
        } else if (host === 'youtu.be') {
            const id = parsed.pathname.replace(/^\/+/u, '').split('/')[0];
            if (id) {
                return `https://www.youtube-nocookie.com/embed/${encodeURIComponent(id)}?autoplay=1&mute=1&controls=0`;
            }
        }
    } catch {
        return null;
    }
    return null;
}

function isDirectVideoFile(raw: string): boolean {
    return /\.(mp4|webm|m3u8)(\?.*)?$/iu.test(raw.trim());
}

export function TrailerBackdrop({
    trailerUrl,
    backdropUrl,
    posterUrl,
    enabled,
    title,
}: TrailerBackdropProps) {
    const fallbackImg = backdropUrl || posterUrl;
    const ytUrl = enabled && trailerUrl ? resolveYoutubeEmbedUrl(trailerUrl) : null;
    const directVideo =
        enabled && trailerUrl && !ytUrl && isDirectVideoFile(trailerUrl)
            ? trailerUrl.trim()
            : null;

    return (
        <div
            className="absolute inset-0 overflow-hidden pointer-events-none select-none"
            aria-hidden="true"
        >
            {fallbackImg ? (
                <img
                    src={fallbackImg}
                    alt=""
                    className="w-full h-full object-cover opacity-35 scale-105 blur-[2px]"
                />
            ) : (
                <div className="w-full h-full flex items-center justify-center bg-[var(--app-hero-surface)] text-[var(--app-muted-color)] opacity-20">
                    <Film className="w-20 h-20" />
                </div>
            )}

            {directVideo ? (
                <video
                    src={directVideo}
                    autoPlay
                    muted
                    loop
                    playsInline
                    aria-label={`${title} trailer`}
                    className="absolute inset-0 w-full h-full object-cover opacity-45"
                />
            ) : ytUrl ? (
                <iframe
                    src={ytUrl}
                    title={`${title} trailer`}
                    allow="autoplay; encrypted-media"
                    className="absolute inset-0 w-full h-full border-0 opacity-40 scale-110"
                />
            ) : null}

            <div
                className="absolute inset-0"
                style={{
                    background:
                        'linear-gradient(to top, var(--app-content-bg) 5%, transparent 65%), linear-gradient(to right, var(--app-content-bg) 15%, transparent 75%)',
                }}
            />
        </div>
    );
}
