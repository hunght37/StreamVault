import { Heart, Info, Link2, MoreVertical, Play, Radio, Square } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Menu, type MenuEntry } from '../../components/ui';
import type { LiveChannelItem } from './types';

export interface ChannelContextMenuProps {
    channel: LiveChannelItem;
    isFavorite: boolean;
    isRecording: boolean;
    onPlay: (channel: LiveChannelItem) => void;
    onToggleFavorite: (channel: LiveChannelItem) => void;
    onMapEpg: (channel: LiveChannelItem) => void;
    onToggleRecord: (channel: LiveChannelItem) => void;
    onShowDetails?: (channel: LiveChannelItem) => void;
}

export function ChannelContextMenu({
    channel,
    isFavorite,
    isRecording,
    onPlay,
    onToggleFavorite,
    onMapEpg,
    onToggleRecord,
    onShowDetails,
}: ChannelContextMenuProps) {
    const { t } = useTranslation();

    const items: MenuEntry[] = [
        {
            id: 'play',
            label: t('EMBEDDED_MPV.PLAYER.PLAY'),
            icon: <Play className="w-4 h-4" />,
            onSelect: () => onPlay(channel),
        },
        {
            id: 'favorite',
            label: isFavorite
                ? t('CHANNELS.REMOVE_FAVORITE')
                : t('CHANNELS.ADD_FAVORITE'),
            icon: <Heart className="w-4 h-4" />,
            onSelect: () => onToggleFavorite(channel),
        },
        {
            id: 'map-epg',
            label: t('CHANNELS.MAP_EPG'),
            icon: <Link2 className="w-4 h-4" />,
            onSelect: () => onMapEpg(channel),
        },
        {
            id: 'dvr',
            label: isRecording
                ? t('RECORDINGS.STOP')
                : t('RECORDINGS.START_MANUAL'),
            icon: isRecording ? (
                <Square className="w-4 h-4" />
            ) : (
                <Radio className="w-4 h-4" />
            ),
            danger: isRecording,
            onSelect: () => onToggleRecord(channel),
        },
    ];

    if (onShowDetails) {
        items.push({ type: 'divider', id: 'div-1' });
        items.push({
            id: 'details',
            label: t('CHANNELS.SHOW_DETAILS'),
            icon: <Info className="w-4 h-4" />,
            onSelect: () => onShowDetails(channel),
        });
    }

    return (
        <Menu
            ariaLabel={channel.name}
            align="right"
            items={items}
            trigger={(props) => (
                <button
                    type="button"
                    aria-label={t('CHANNELS.CHANNEL_ACTIONS', { name: channel.name })}
                    {...props}
                    className="w-7 h-7 rounded-[var(--app-radius-md)] inline-flex items-center justify-center text-[var(--app-muted-color)] hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)] cursor-pointer bg-transparent border-0"
                >
                    <MoreVertical className="w-4 h-4" />
                </button>
            )}
        />
    );
}
