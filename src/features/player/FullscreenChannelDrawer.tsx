import { Tv, X } from 'lucide-react';
import { useEffect, useLayoutEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { getContentPage } from '../../ipc/tauriBridge';
import { usePlayerStore, useSourcesStore } from '../../state';
import type { ContentRow } from '../../types';

export interface FullscreenChannelDrawerProps {
    open: boolean;
    playlistId?: string;
    currentXtreamId?: number;
    onClose: () => void;
    onSelectChannel: (item: ContentRow) => void;
}

export function FullscreenChannelDrawer({
    open,
    playlistId,
    currentXtreamId,
    onClose,
    onSelectChannel,
}: FullscreenChannelDrawerProps) {
    const { t } = useTranslation();
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const acquireNativeHwndHide = usePlayerStore((s) => s.acquireNativeHwndHide);
    const releaseNativeHwndHide = usePlayerStore((s) => s.releaseNativeHwndHide);

    const [channels, setChannels] = useState<ContentRow[]>([]);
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
        if (!pid) return;
        let cancelled = false;
        void getContentPage({
            playlistId: pid,
            contentType: 'live',
            offset: 0,
            limit: 200,
        })
            .then((page) => {
                if (!cancelled) setChannels(page.items);
            })
            .catch(() => {});
        return () => {
            cancelled = true;
        };
    }, [open, playlistId, activePlaylistId]);

    if (!open) {
        return null;
    }

    const q = filter.trim().toLowerCase();
    const visible = q
        ? channels.filter((c) => c.title.toLowerCase().includes(q))
        : channels;

    return (
        <aside
            role="dialog"
            aria-label={t('EMBEDDED_MPV.PLAYER.CHANNEL_LIST')}
            className="sv-no-drag fixed top-0 right-0 bottom-0 w-80 border-l border-white/15 flex flex-col shadow-2xl"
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
                    const active = ch.xtreamId === currentXtreamId;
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
                            {ch.posterUrl ? (
                                <img
                                    src={ch.posterUrl}
                                    alt=""
                                    className="w-6 h-6 rounded object-contain shrink-0 bg-black/40"
                                />
                            ) : null}
                            <span className="truncate">{ch.title}</span>
                        </button>
                    );
                })}
            </div>
        </aside>
    );
}
