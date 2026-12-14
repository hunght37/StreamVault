import { CalendarDays, LayoutList, Radio, Tv } from 'lucide-react';
import { useMemo, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import {
    useNavigationStore,
    useSettingsStore,
    useSourcesStore,
} from '../../state';
import type { Playlist } from '../../types';
import { foldSearchText } from '../../utils';
import { EpgMappingDialog } from '../epg/EpgMappingDialog';
import { CategoryManagementDialog } from '../sources/CategoryManagementDialog';
import { ChannelContextMenu } from './ChannelContextMenu';
import {
    ALL_CATEGORIES_ID,
    FAVORITES_CATEGORY_ID,
    LiveCategorySidebar,
    type LiveCategoryEntry,
} from './LiveCategorySidebar';
import { buildChannelKey, type LiveChannelItem } from './types';
import { useLiveChannels } from './useLiveChannels';
import { VirtualizedChannelList } from './VirtualizedChannelList';

export interface LiveLayoutProps {
    channelsOverride?: LiveChannelItem[];
    activeChannelId?: string | null;
    playerSlot?: ReactNode;
    onPlayChannel?: (channel: LiveChannelItem) => void;
    onSelectChannel?: (channel: LiveChannelItem) => void;
}

export function LiveLayout({
    channelsOverride,
    activeChannelId: controlledActiveId,
    playerSlot,
    onPlayChannel,
    onSelectChannel,
}: LiveLayoutProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const navigate = useNavigationStore((s) => s.navigate);

    const activePlaylist: Playlist | null = useMemo(
        () => playlists.find((p) => p._id === activePlaylistId) ?? playlists[0] ?? null,
        [playlists, activePlaylistId]
    );

    const [selectedCategoryId, setSelectedCategoryId] = useState(ALL_CATEGORIES_ID);
    const [searchTerm, setSearchTerm] = useState('');
    const [radioOnly, setRadioOnly] = useState(false);
    const [compactRows, setCompactRows] = useState(!settings.epgEnabled);
    const [internalActiveId, setInternalActiveId] = useState<string | null>(null);
    const [manageGroupsOpen, setManageGroupsOpen] = useState(false);
    const [mappingTarget, setMappingTarget] = useState<LiveChannelItem | null>(null);

    const {
        allChannels,
        loadingChannels,
        favoriteIds,
        nowPlayingMap,
        recordingKeys,
        handleToggleFavorite,
        handleToggleRecord,
    } = useLiveChannels(activePlaylist, settings.epgEnabled, channelsOverride);

    const activeChannelId = controlledActiveId ?? internalActiveId;

    const categoryEntries = useMemo<LiveCategoryEntry[]>(() => {
        const counts = new Map<string, number>();
        for (const ch of allChannels) {
            if (radioOnly && !ch.isRadio) {
                continue;
            }
            counts.set(ch.groupTitle, (counts.get(ch.groupTitle) ?? 0) + 1);
        }
        return Array.from(counts.entries()).map(([label, count]) => ({
            id: label,
            label,
            count,
        }));
    }, [allChannels, radioOnly]);

    const filteredChannels = useMemo(() => {
        const foldedNeedle = foldSearchText(searchTerm.trim());
        return allChannels.filter((ch) => {
            if (radioOnly && !ch.isRadio) {
                return false;
            }
            if (selectedCategoryId === FAVORITES_CATEGORY_ID && !favoriteIds.has(ch.id)) {
                return false;
            }
            if (
                selectedCategoryId !== ALL_CATEGORIES_ID &&
                selectedCategoryId !== FAVORITES_CATEGORY_ID &&
                ch.groupTitle !== selectedCategoryId
            ) {
                return false;
            }
            if (foldedNeedle && !foldSearchText(ch.name).includes(foldedNeedle)) {
                return false;
            }
            return true;
        });
    }, [allChannels, radioOnly, selectedCategoryId, favoriteIds, searchTerm]);

    const activeChannel = useMemo(
        () => allChannels.find((c) => c.id === activeChannelId) ?? null,
        [allChannels, activeChannelId]
    );

    return (
        <div className="h-full flex min-h-0 overflow-hidden">
            <LiveCategorySidebar
                categories={categoryEntries}
                selectedCategoryId={selectedCategoryId}
                totalCount={allChannels.length}
                favoritesCount={favoriteIds.size}
                onSelectCategory={setSelectedCategoryId}
                onManageGroups={
                    activePlaylist ? () => setManageGroupsOpen(true) : undefined
                }
            />

            <section className="flex-1 min-w-0 h-full flex flex-col border-r border-[var(--app-line-subtle)] bg-[var(--app-content-bg)]">
                <div className="flex flex-wrap items-center gap-2 px-3 py-2.5 border-b border-[var(--app-line-subtle)] bg-[var(--app-widget-header-bg)]">
                    <input
                        type="search"
                        value={searchTerm}
                        onChange={(e) => setSearchTerm(e.target.value)}
                        placeholder={t('EPG.GUIDE.FILTER_CHANNELS')}
                        aria-label={t('EPG.GUIDE.FILTER_CHANNELS')}
                        className="flex-1 min-w-[160px] h-8 px-2.5 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    />

                    <Button
                        variant={radioOnly ? 'primary' : 'secondary'}
                        size="sm"
                        aria-pressed={radioOnly}
                        leftIcon={<Radio className="w-3.5 h-3.5" />}
                        onClick={() => setRadioOnly((v) => !v)}
                    >
                        Radio
                    </Button>

                    <Button
                        variant={compactRows ? 'primary' : 'secondary'}
                        size="icon"
                        aria-pressed={compactRows}
                        aria-label="Toggle compact rows"
                        onClick={() => setCompactRows((v) => !v)}
                    >
                        <LayoutList className="w-4 h-4" />
                    </Button>

                    <Button
                        variant="ghost"
                        size="icon"
                        aria-label={t('EPG.GUIDE.TITLE')}
                        onClick={() => navigate('epg')}
                    >
                        <CalendarDays className="w-4 h-4" />
                    </Button>
                </div>

                {loadingChannels ? (
                    <StateView kind="loading" title={t('LOADING')} />
                ) : (
                    <VirtualizedChannelList
                        channels={filteredChannels}
                        activeChannelId={activeChannelId}
                        compact={compactRows}
                        stripCountryPrefix={settings.stripCountryPrefix}
                        doubleClickToPlay={settings.openStreamOnDoubleClick}
                        epgOffsetMinutes={settings.epgOffsetMinutes}
                        favoriteIds={favoriteIds}
                        recordingChannelKeys={recordingKeys}
                        nowPlayingMap={nowPlayingMap}
                        onSelectChannel={(ch) => {
                            setInternalActiveId(ch.id);
                            onSelectChannel?.(ch);
                        }}
                        onPlayChannel={(ch) => {
                            setInternalActiveId(ch.id);
                            onPlayChannel?.(ch);
                        }}
                        onToggleFavorite={(ch) => void handleToggleFavorite(ch)}
                        renderTrailingActions={(ch) => (
                            <ChannelContextMenu
                                channel={ch}
                                isFavorite={favoriteIds.has(ch.id)}
                                isRecording={
                                    recordingKeys.has(ch.id) || recordingKeys.has(ch.name)
                                }
                                onPlay={(item) => {
                                    setInternalActiveId(item.id);
                                    onPlayChannel?.(item);
                                }}
                                onToggleFavorite={(item) => void handleToggleFavorite(item)}
                                onMapEpg={setMappingTarget}
                                onToggleRecord={(item) => void handleToggleRecord(item)}
                            />
                        )}
                    />
                )}
            </section>

            <aside className="hidden lg:flex w-[420px] shrink-0 h-full flex-col bg-[var(--app-shell-bg)]">
                {playerSlot ? (
                    playerSlot
                ) : activeChannel ? (
                    <div className="p-5 flex flex-col gap-3">
                        <div className="aspect-video rounded-[var(--app-radius-2xl)] sv-video-stage flex flex-col items-center justify-center p-4 text-center">
                            <Tv className="w-8 h-8 mb-2 opacity-70" aria-hidden="true" />
                            <div className="text-[length:var(--app-text-md)] font-semibold">
                                {activeChannel.name}
                            </div>
                            <div className="mt-1 text-[length:var(--app-text-xs)] text-[var(--pc-muted)]">
                                {activeChannel.groupTitle}
                            </div>
                        </div>
                        <Button
                            variant="primary"
                            size="sm"
                            onClick={() => onPlayChannel?.(activeChannel)}
                        >
                            {t('EMBEDDED_MPV.PLAYER.PLAY')}
                        </Button>
                    </div>
                ) : (
                    <StateView
                        kind="empty"
                        icon={<Tv className="w-5 h-5" />}
                        title={t('PORTALS.LIVE_TV')}
                        description={t('CHANNELS.ALL_CHANNELS')}
                    />
                )}
            </aside>

            <CategoryManagementDialog
                open={manageGroupsOpen}
                playlist={activePlaylist}
                onClose={() => setManageGroupsOpen(false)}
            />

            <EpgMappingDialog
                open={Boolean(mappingTarget)}
                channelName={mappingTarget?.name ?? ''}
                channelKey={mappingTarget ? buildChannelKey(mappingTarget) : ''}
                playlistId={mappingTarget?.playlistId}
                onClose={() => setMappingTarget(null)}
            />
        </div>
    );
}
