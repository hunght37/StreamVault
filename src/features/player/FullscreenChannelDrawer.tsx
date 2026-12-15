import { Tv, X } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { getPlaylist } from '../../ipc/tauriBridge';
import { usePlayerStore, useSourcesStore } from '../../state';
import { foldSearchText } from '../../utils';
import {
    loadPlaylistLiveChannels,
    type LiveChannelItem,
} from '../live/types';

export interface FullscreenChannelDrawerProps {
    open: boolean;
    playlistId?: string;
    currentXtreamId?: number;
    currentStreamUrl?: string;
    onClose: () => void;
    onSelectChannel: (channel: LiveChannelItem) => void;
}

export function FullscreenChannelDrawer({
    open,
    playlistId,
    currentXtreamId,
    currentStreamUrl,
    onClose,
    onSelectChannel,
}: FullscreenChannelDrawerProps) {
    const { t } = useTranslation();
    const tRef = useRef(t);
    tRef.current = t;
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const acquireNativeHwndHide = usePlayerStore((s) => s.acquireNativeHwndHide);
    const releaseNativeHwndHide = usePlayerStore((s) => s.releaseNativeHwndHide);
    const isFullscreen = usePlayerStore((s) => s.isFullscreen);

    const [channels, setChannels] = useState<LiveChannelItem[]>([]);
    const [filter, setFilter] = useState('');

    useLayoutEffect(() => {
        if (!open) return;
        void acquireNativeHwndHide();
        return () => {
            void releaseNativeHwndHide();
        };
    }, [open, acquireNativeHwndHide, releaseNativeHwndHide]);

    useEffect(() => {
        if (!open) return;
        const pid = playlistId ?? activePlaylistId;
        if (!pid) {
            setChannels([]);
            return;
        }
        let cancelled = false;
        const load = async () => {
            const activePlaylist =
                playlists.find((p) => p._id === pid) ?? (await getPlaylist(pid));
            if (!activePlaylist || cancelled) {
                if (!cancelled) setChannels([]);
                return;
            }
            const res = await loadPlaylistLiveChannels(
                activePlaylist,
                tRef.current('EPG.LIVE_STREAM')
            );
            if (!cancelled) {
                setChannels(res.channels);
            }
        };
        void load().catch(() => {
            if (!cancelled) setChannels([]);
        });
        return () => {
            cancelled = true;
        };
    }, [open, playlistId, activePlaylistId, playlists]);

    if (!open) {
        return null;
    }

    const q = foldSearchText(filter.trim());
    const visible = q
        ? channels.filter((c) => foldSearchText(c.name).includes(q))
        : channels;

    return (
        <aside
            role="dialog"
            aria-label={t('EMBEDDED_MPV.PLAYER.CHANNEL_LIST')}
            className={[
                'sv-no-drag fixed right-0 bottom-0 w-80 border-l border-white/15 flex flex-col shadow-2xl',
                isFullscreen ? 'top-0' : 'top-9',
            ].join(' ')}
            style={{
                backgroundColor: 'var(--pc-surface)',
                color: 'var(--pc-text)',
                zIndex: 'var(--app-z-drawer)',
            }}
        >
            <div className="flex items-center justify-between px-3.5 py-3 border-b border-white/10">
                <div className="flex items-center gap-2 text-[length:var(--app-text-sm)] font-semibold">
                    <Tv className="w-4 h-4" />
                    <span>{t('EMBEDDED_MPV.PLAYER.CHANNEL_LIST')}</span>
                </div>
                <Button
                    variant="ghost"
                    size="icon"
                    aria-label={t('CLOSE')}
                    onClick={onClose}
                >
                    <X className="w-4 h-4" />
                </Button>
            </div>

            <div className="p-2.5 border-b border-white/10">
                <input
                    type="search"
                    value={filter}
                    onChange={(e) => setFilter(e.target.value)}
                    placeholder={t('EPG.GUIDE.FILTER_CHANNELS')}
                    className="w-full h-8 px-2.5 rounded-[var(--app-radius-md)] bg-white/10 text-[length:var(--app-text-xs)] text-white placeholder:text-white/50 border border-white/15"
                />
            </div>

            <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
                {visible.map((ch) => {
                    const active =
                        (typeof currentXtreamId === 'number' &&
                            ch.xtreamId === currentXtreamId) ||
                        (Boolean(currentStreamUrl) &&
                            ch.streamUrl === currentStreamUrl);
                    return (
                        <button
                            key={ch.id}
                            type="button"
                            onClick={() => {
                                onSelectChannel(ch);
                                onClose();
                            }}
                            className={[
                                'w-full px-2.5 py-2 rounded-[var(--app-radius-md)] flex items-center gap-2.5 text-left text-[length:var(--app-text-xs)] cursor-pointer transition-colors',
                                active
                                    ? 'bg-[var(--pc-accent)] text-black font-semibold'
                                    : 'hover:bg-white/10',
                            ].join(' ')}
                        >
                            {ch.logoUrl ? (
                                <img
                                    src={ch.logoUrl}
                                    alt=""
                                    className="w-6 h-6 rounded object-contain shrink-0 bg-black/40"
                                />
                            ) : null}
                            <span className="truncate">{ch.name}</span>
                        </button>
                    );
                })}
            </div>
        </aside>
    );
}
