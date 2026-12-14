import { Plus, Tv } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell } from '../../components/ui';
import { getContentPage } from '../../ipc/tauriBridge';
import { useSourcesStore } from '../../state';
import type { ContentRow, PlaybackTarget, Playlist } from '../../types';
import { buildPlaylistHeaders, normalizeXtreamBaseUrl } from '../vod/vodHelpers';

export interface MultiviewPickerDialogProps {
    open: boolean;
    slotNumber: number;
    onClose: () => void;
    onSelect: (target: PlaybackTarget) => void;
}

function resolveLiveUrl(item: ContentRow, playlist: Playlist): string | null {
    if (item.directSource) {
        return item.directSource;
    }
    if (playlist.type === 'xtream') {
        const base = normalizeXtreamBaseUrl(playlist.serverUrl ?? playlist.url);
        const user = encodeURIComponent((playlist.username ?? '').trim());
        const pass = encodeURIComponent((playlist.password ?? '').trim());
        return `${base}/live/${user}/${pass}/${item.xtreamId}.m3u8`;
    }
    return null;
}

export function MultiviewPickerDialog({
    open,
    slotNumber,
    onClose,
    onSelect,
}: MultiviewPickerDialogProps) {
    const { t } = useTranslation();
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);

    const [selectedPlaylistId, setSelectedPlaylistId] = useState<string>(
        activePlaylistId ?? playlists[0]?._id ?? ''
    );
    const [channels, setChannels] = useState<ContentRow[]>([]);
    const [filter, setFilter] = useState('');
    const [customTitle, setCustomTitle] = useState('');
    const [customUrl, setCustomUrl] = useState('');

    useEffect(() => {
        if (!selectedPlaylistId && playlists[0]) {
            setSelectedPlaylistId(playlists[0]._id);
        }
    }, [playlists, selectedPlaylistId]);

    useEffect(() => {
        if (!open || !selectedPlaylistId) {
            return;
        }
        let cancelled = false;
        void getContentPage({
            playlistId: selectedPlaylistId,
            contentType: 'live',
            offset: 0,
            limit: 120,
        })
            .then((page) => {
                if (!cancelled) setChannels(page.items);
            })
            .catch(() => {
                if (!cancelled) setChannels([]);
            });
        return () => {
            cancelled = true;
        };
    }, [open, selectedPlaylistId]);

    const activePlaylist =
        playlists.find((p) => p._id === selectedPlaylistId) ?? null;

    const q = filter.trim().toLowerCase();
    const filteredChannels = q
        ? channels.filter((c) => c.title.toLowerCase().includes(q))
        : channels;

    const handleAddCustom = () => {
        const url = customUrl.trim();
        if (!url) return;
        onSelect({
            streamUrl: url,
            title: customTitle.trim() || `Stream ${slotNumber}`,
            isLive: true,
        });
        setCustomTitle('');
        setCustomUrl('');
        onClose();
    };

    return (
        <DialogShell
            open={open}
            onClose={onClose}
            title={t('TWO_STREAMS.WINDOW', { slot: slotNumber })}
            subtitle={t('TWO_STREAMS.ADD_STREAM')}
            size="md"
        >
            <div className="space-y-4">
                <div className="p-3 rounded-[var(--app-radius-lg)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] space-y-2">
                    <div className="text-[length:var(--app-text-xs)] font-semibold text-[var(--app-heading-color)]">
                        Stream URL
                    </div>
                    <div className="flex flex-col sm:flex-row gap-2">
                        <input
                            type="text"
                            value={customTitle}
                            onChange={(e) => setCustomTitle(e.target.value)}
                            placeholder="Title (optional)"
                            className="h-8 px-2.5 rounded-[var(--app-radius-md)] border border-[var(--app-search-border)] bg-[var(--app-search-bg)] text-[length:var(--app-text-xs)] sm:w-36"
                        />
                        <input
                            type="url"
                            value={customUrl}
                            onChange={(e) => setCustomUrl(e.target.value)}
                            placeholder="http://..."
                            className="flex-1 h-8 px-2.5 rounded-[var(--app-radius-md)] border border-[var(--app-search-border)] bg-[var(--app-search-bg)] text-[length:var(--app-text-xs)]"
                        />
                        <Button
                            variant="primary"
                            size="sm"
                            disabled={!customUrl.trim()}
                            leftIcon={<Plus className="w-3.5 h-3.5" />}
                            onClick={handleAddCustom}
                        >
                            {t('TWO_STREAMS.ADD_STREAM')}
                        </Button>
                    </div>
                </div>

                {playlists.length > 0 ? (
                    <div className="space-y-2">
                        <div className="flex gap-2">
                            <select
                                aria-label={t('HOME.PLAYLISTS.SELECT_PLAYLIST')}
                                value={selectedPlaylistId}
                                onChange={(e) =>
                                    setSelectedPlaylistId(e.target.value)
                                }
                                className="h-8 px-2.5 rounded-[var(--app-radius-md)] border border-[var(--app-search-border)] bg-[var(--app-search-bg)] text-[length:var(--app-text-xs)]"
                            >
                                {playlists.map((pl) => (
                                    <option key={pl._id} value={pl._id}>
                                        {pl.title}
                                    </option>
                                ))}
                            </select>
                            <input
                                type="search"
                                value={filter}
                                onChange={(e) => setFilter(e.target.value)}
                                placeholder={t('EPG.GUIDE.FILTER_CHANNELS')}
                                className="flex-1 h-8 px-2.5 rounded-[var(--app-radius-md)] border border-[var(--app-search-border)] bg-[var(--app-search-bg)] text-[length:var(--app-text-xs)]"
                            />
                        </div>

                        <div className="max-h-60 overflow-y-auto space-y-1">
                            {filteredChannels.map((ch) => (
                                <button
                                    key={ch.id}
                                    type="button"
                                    onClick={() => {
                                        if (!activePlaylist) return;
                                        const url = resolveLiveUrl(ch, activePlaylist);
                                        if (!url) return;
                                        onSelect({
                                            streamUrl: url,
                                            title: ch.title,
                                            headers: buildPlaylistHeaders(activePlaylist),
                                            isLive: true,
                                            playlistId: activePlaylist._id,
                                            contentId: ch.id,
                                            xtreamId: ch.xtreamId,
                                            contentType: 'live',
                                        });
                                        onClose();
                                    }}
                                    className="w-full px-2.5 py-2 rounded-[var(--app-radius-md)] flex items-center gap-2 text-left text-[length:var(--app-text-sm)] hover:bg-[var(--app-card-hover-bg)] cursor-pointer"
                                >
                                    <Tv className="w-4 h-4 shrink-0 text-[var(--app-muted-color)]" />
                                    <span className="truncate">{ch.title}</span>
                                </button>
                            ))}
                        </div>
                    </div>
                ) : null}
            </div>
        </DialogShell>
    );
}
