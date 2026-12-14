import { useEffect, useState } from 'react';
import { artworkCacheUrl } from '../../ipc/tauriBridge';

/**
 * Resolves remote artwork URLs via `artwork_cache_url` (`streamvault-artwork://`)
 * when running under Tauri IPC, falling back safely to the raw URL on error or in
 * browser/test harnesses.
 */
export function useArtworkUrl(rawUrl?: string | null): string | undefined {
    const trimmed = rawUrl?.trim() || undefined;
    const [resolved, setResolved] = useState<string | undefined>(trimmed);

    useEffect(() => {
        setResolved(trimmed);
        if (!trimmed) {
            return;
        }
        if (
            trimmed.startsWith('http://streamvault-artwork.localhost/') ||
            trimmed.startsWith('streamvault-artwork://') ||
            trimmed.startsWith('data:') ||
            trimmed.startsWith('blob:')
        ) {
            return;
        }
        let cancelled = false;
        void artworkCacheUrl(trimmed)
            .then((cached) => {
                if (!cancelled && cached) {
                    setResolved(cached);
                }
            })
            .catch(() => {
                // Keep raw URL fallback if artwork cache is unavailable.
            });
        return () => {
            cancelled = true;
        };
    }, [trimmed]);

    return resolved;
}
