import { Check, Layers, Pin, PinOff } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, Menu, type MenuEntry } from '../../components/ui';
import {
    clearVodSourcePin,
    getVodAlternatives,
    pinVodSource,
} from '../../ipc/tauriBridge';
import { useSettingsStore, useToastStore } from '../../state';
import type { PlaylistType, VodAlternativeSource } from '../../types';

export interface MultiSourceMenuProps {
    title: string;
    tmdbId?: number;
    year?: number;
    currentPlaylistId: string;
    currentContentId: number;
    currentPlaylistTitle?: string;
    currentPortalType?: PlaylistType | string;
    onSelectAlternative?: (alt: VodAlternativeSource) => void;
    onPinChanged?: (pinnedPlaylistId: string | null) => void;
}

function toPortalPinType(portalType?: string): 'xtream' | 'stalker' | 'm3u' {
    if (portalType === 'xtream' || portalType === 'stalker') {
        return portalType;
    }
    return 'm3u';
}

export function MultiSourceMenu({
    title,
    tmdbId,
    year,
    currentPlaylistId,
    currentContentId,
    currentPlaylistTitle,
    currentPortalType,
    onSelectAlternative,
    onPinChanged,
}: MultiSourceMenuProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);
    const vodAutoFailover = useSettingsStore((s) => s.settings.vodAutoFailover);

    const [alternatives, setAlternatives] = useState<VodAlternativeSource[]>([]);
    const [pinnedPlaylistId, setPinnedPlaylistId] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);

    const loadAlternatives = useCallback(async () => {
        if (!title.trim() && !tmdbId) {
            return;
        }
        try {
            const list = await getVodAlternatives({
                title,
                tmdbId,
                excludePlaylistId: currentPlaylistId,
            });
            setAlternatives(list);
        } catch {
            setAlternatives([]);
        }
    }, [title, tmdbId, currentPlaylistId]);

    useEffect(() => {
        void loadAlternatives();
    }, [loadAlternatives]);

    const handlePin = async (
        playlistId: string,
        contentId: number,
        label: string
    ) => {
        setBusy(true);
        try {
            await pinVodSource({
                tmdbId,
                title,
                year,
                playlistId,
                contentId,
                portalType: toPortalPinType(currentPortalType),
            });
            setPinnedPlaylistId(playlistId);
            onPinChanged?.(playlistId);
            pushToast({
                message: `${t('PORTALS.MULTI_SOURCE.PIN_SOURCE')}: ${label}`,
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusy(false);
        }
    };

    const handleClearPin = async () => {
        setBusy(true);
        try {
            await clearVodSourcePin({ tmdbId, title, year });
            setPinnedPlaylistId(null);
            onPinChanged?.(null);
            pushToast({
                message: t('PORTALS.MULTI_SOURCE.UNPIN_SOURCE'),
                variant: 'info',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusy(false);
        }
    };

    const items: MenuEntry[] = [
        {
            type: 'label',
            id: 'lbl-current',
            label: currentPlaylistTitle ?? currentPlaylistId,
        },
        {
            id: 'pin-current',
            label:
                pinnedPlaylistId === currentPlaylistId
                    ? t('PORTALS.MULTI_SOURCE.UNPIN_SOURCE')
                    : t('PORTALS.MULTI_SOURCE.PIN_SOURCE'),
            icon:
                pinnedPlaylistId === currentPlaylistId ? (
                    <PinOff className="w-4 h-4" />
                ) : (
                    <Pin className="w-4 h-4" />
                ),
            disabled: busy,
            onSelect: () => {
                if (pinnedPlaylistId === currentPlaylistId) {
                    void handleClearPin();
                } else {
                    void handlePin(
                        currentPlaylistId,
                        currentContentId,
                        currentPlaylistTitle ?? currentPlaylistId
                    );
                }
            },
        },
    ];

    if (alternatives.length > 0) {
        items.push({ type: 'divider', id: 'div-alts' });
        items.push({
            type: 'label',
            id: 'lbl-alts',
            label: `${t('PORTALS.MULTI_SOURCE.SOURCES')} (${alternatives.length})`,
        });

        for (const alt of alternatives) {
            const isPinned = pinnedPlaylistId === alt.playlistId;
            items.push({
                id: `switch-${alt.playlistId}-${alt.contentId}`,
                label: alt.playlistTitle || alt.title,
                icon: isPinned ? (
                    <Check className="w-4 h-4" />
                ) : (
                    <Layers className="w-4 h-4" />
                ),
                onSelect: () => {
                    onSelectAlternative?.(alt);
                },
            });
            items.push({
                id: `pin-${alt.playlistId}-${alt.contentId}`,
                label: `${t('PORTALS.MULTI_SOURCE.PIN_SOURCE')} (${alt.playlistTitle})`,
                icon: <Pin className="w-4 h-4" />,
                disabled: busy,
                onSelect: () => {
                    void handlePin(
                        alt.playlistId,
                        alt.contentId,
                        alt.playlistTitle || alt.title
                    );
                },
            });
        }
    }

    if (pinnedPlaylistId) {
        items.push({ type: 'divider', id: 'div-clear' });
        items.push({
            id: 'clear-pin',
            label: t('PORTALS.MULTI_SOURCE.UNPIN_SOURCE'),
            icon: <PinOff className="w-4 h-4" />,
            disabled: busy,
            onSelect: () => {
                void handleClearPin();
            },
        });
    }

    const totalSources = 1 + alternatives.length;

    return (
        <Menu
            ariaLabel={t('PORTALS.MULTI_SOURCE.SOURCES')}
            widthClassName="w-72"
            items={items}
            trigger={(props) => (
                <Button
                    variant="secondary"
                    size="md"
                    leftIcon={<Layers className="w-4 h-4" />}
                    title={
                        vodAutoFailover
                            ? `${t('PORTALS.MULTI_SOURCE.SOURCES')} · Auto-failover on`
                            : t('PORTALS.MULTI_SOURCE.SOURCES')
                    }
                    {...props}
                >
                    <span>
                        {t('PORTALS.MULTI_SOURCE.SOURCES')} ({totalSources})
                    </span>
                    {pinnedPlaylistId ? (
                        <Pin className="w-3.5 h-3.5 text-[var(--app-selection-color)]" />
                    ) : null}
                </Button>
            )}
        />
    );
}
