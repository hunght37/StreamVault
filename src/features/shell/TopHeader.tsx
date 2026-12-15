import {
    ArrowLeft,
    ArrowUpCircle,
    ChevronDown,
    Command,
    FolderOpen,
    HelpCircle,
    LayoutDashboard,
    Lock,
    LockOpen,
    MoreHorizontal,
    PanelRight,
    Search,
    Settings,
    X,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, Menu, type MenuEntry } from '../../components/ui';
import {
    useNavigationStore,
    useParentalStore,
    useSettingsStore,
    useSourcesStore,
    useUpdaterStore,
    type WorkspaceRoute,
} from '../../state';

type HeaderLayoutTier = 'wide' | 'compact' | 'narrow';

const GLOBAL_SEARCH_ROUTES = new Set<WorkspaceRoute>([
    'dashboard',
    'sources',
    'search',
    'favorites',
    'recent',
    'discover',
    'downloads',
    'dvr',
    'settings',
]);

function resolveTier(width: number): HeaderLayoutTier {
    if (width <= 0 || width >= 740) {
        return 'wide';
    }
    if (width >= 560) {
        return 'compact';
    }
    return 'narrow';
}

export function TopHeader() {
    const { t } = useTranslation();
    const containerRef = useRef<HTMLDivElement>(null);
    const [layoutTier, setLayoutTier] = useState<HeaderLayoutTier>('wide');

    const currentRoute = useNavigationStore((s) => s.current.route);
    const historyLen = useNavigationStore((s) => s.history.length);
    const goBack = useNavigationStore((s) => s.goBack);
    const navigate = useNavigationStore((s) => s.navigate);
    const searchQuery = useNavigationStore((s) => s.searchQuery);
    const setSearchQuery = useNavigationStore((s) => s.setSearchQuery);
    const contextPanelOpen = useNavigationStore((s) => s.contextPanelOpen);
    const toggleContextPanel = useNavigationStore((s) => s.toggleContextPanel);
    const setCommandPaletteOpen = useNavigationStore(
        (s) => s.setCommandPaletteOpen
    );
    const setShortcutsDialogOpen = useNavigationStore(
        (s) => s.setShortcutsDialogOpen
    );

    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const setActivePlaylist = useSourcesStore((s) => s.setActivePlaylist);
    const showDashboard = useSettingsStore((s) => s.settings.showDashboard);

    const overviewRoute: WorkspaceRoute = showDashboard ? 'dashboard' : 'sources';
    const showOverviewButton = currentRoute !== overviewRoute;

    const parentalStatus = useParentalStore((s) => s.status);
    const setPinDialogOpen = useParentalStore((s) => s.setPinDialogOpen);
    const lockNow = useParentalStore((s) => s.lockNow);
    const availableUpdate = useUpdaterStore((s) => s.availableUpdate);
    const setUpdateDialogOpen = useUpdaterStore((s) => s.setDialogOpen);

    useEffect(() => {
        const el = containerRef.current;
        if (!el) {
            return;
        }
        if (el.clientWidth > 0) {
            setLayoutTier(resolveTier(el.clientWidth));
        }
        if (typeof ResizeObserver === 'undefined') {
            return;
        }
        const observer = new ResizeObserver((entries) => {
            const width = entries[0]?.contentRect.width ?? 0;
            setLayoutTier(resolveTier(width));
        });
        observer.observe(el);
        return () => observer.disconnect();
    }, []);

    const activePlaylist = playlists.find((p) => p._id === activePlaylistId);
    const isGlobalSearch = GLOBAL_SEARCH_ROUTES.has(currentRoute);
    const searchPlaceholder = isGlobalSearch
        ? t('WORKSPACE.SHELL.SEARCH_GLOBAL_PLACEHOLDER')
        : t('WORKSPACE.SHELL.SEARCH_PLAYLIST_PLACEHOLDER');

    const sourceMenuItems: MenuEntry[] = [
        {
            type: 'label',
            id: 'sources-heading',
            label: t('HOME.PLAYLISTS.MY_PLAYLISTS'),
        },
        ...playlists.map((pl) => ({
            id: `source-${pl._id}`,
            label: pl.title || t('HOME.PLAYLISTS.UNTITLED_PLAYLIST'),
            role: 'menuitemradio' as const,
            checked: pl._id === activePlaylistId,
            onSelect: () => setActivePlaylist(pl._id),
        })),
        ...(playlists.length > 0
            ? [{ type: 'divider' as const, id: 'sources-divider' }]
            : []),
        {
            id: 'manage-sources',
            label: t('WORKSPACE.SHELL.RAIL_SOURCES'),
            icon: <FolderOpen className="w-4 h-4" />,
            onSelect: () => navigate('sources'),
        },
    ];

    const isParentalLocked = parentalStatus.enabled && !parentalStatus.unlocked;
    const handleParentalAction = () => {
        if (!parentalStatus.enabled) {
            navigate('settings', 'parental');
            return;
        }
        if (isParentalLocked) {
            setPinDialogOpen(true);
        } else {
            void lockNow().catch(() => {});
        }
    };

    const overflowItems: MenuEntry[] = [];
    if (layoutTier === 'narrow') {
        overflowItems.push({
            id: 'overflow-command-palette',
            label: t('WORKSPACE.SHELL.OPEN_COMMAND_PALETTE'),
            shortcut: 'Ctrl+K',
            icon: <Command className="w-4 h-4" />,
            onSelect: () => setCommandPaletteOpen(true),
        });
        if (parentalStatus.enabled) {
            overflowItems.push({
                id: 'overflow-parental',
                label: isParentalLocked
                    ? t('SETTINGS.PARENTAL_LOCK.UNLOCK')
                    : t('SETTINGS.PARENTAL_LOCK.LOCK_NOW'),
                icon: isParentalLocked ? (
                    <Lock className="w-4 h-4" />
                ) : (
                    <LockOpen className="w-4 h-4" />
                ),
                onSelect: handleParentalAction,
            });
        }
    }
    if (layoutTier !== 'wide') {
        if (availableUpdate) {
            overflowItems.push({
                id: 'overflow-update-available',
                label: t('ABOUT.UPDATE_NOW', {
                    version: availableUpdate.version,
                }),
                icon: <ArrowUpCircle className="w-4 h-4" />,
                onSelect: () => setUpdateDialogOpen(true),
            });
        }
        overflowItems.push(
            {
                id: 'overflow-context-panel',
                label: contextPanelOpen
                    ? t('SHOW_LESS')
                    : t('INFORMATION'),
                icon: <PanelRight className="w-4 h-4" />,
                onSelect: () => toggleContextPanel(),
            },
            {
                id: 'overflow-shortcuts',
                label: t('SETTINGS.KEYBOARD_SHORTCUTS'),
                shortcut: '?',
                icon: <HelpCircle className="w-4 h-4" />,
                onSelect: () => setShortcutsDialogOpen(true),
            },
            {
                id: 'overflow-settings',
                label: t('SETTINGS.TITLE'),
                icon: <Settings className="w-4 h-4" />,
                onSelect: () => navigate('settings'),
            }
        );
    }

    return (
        <div
            ref={containerRef}
            data-layout-tier={layoutTier}
            className="h-[52px] shrink-0 flex items-center gap-2.5 px-3 bg-[var(--app-header-bg)] border-b border-[var(--app-separator)]"
        >
            <Button
                variant="ghost"
                size="icon"
                aria-label={t('BACK')}
                title={`${t('BACK')} (Alt+Left)`}
                disabled={historyLen === 0}
                onClick={goBack}
            >
                <ArrowLeft className="w-4 h-4" />
            </Button>

            {showOverviewButton ? (
                <Button
                    variant="ghost"
                    size="icon"
                    aria-label={t('WORKSPACE.SHELL.HOME_OVERVIEW')}
                    title={t('WORKSPACE.SHELL.HOME_OVERVIEW')}
                    onClick={() => navigate(overviewRoute)}
                >
                    <LayoutDashboard className="w-4 h-4" />
                </Button>
            ) : null}

            <Menu
                align="left"
                ariaLabel={t('HOME.PLAYLISTS.SELECT_PLAYLIST')}
                items={sourceMenuItems}
                trigger={(triggerProps) => (
                    <Button
                        variant="secondary"
                        size="sm"
                        aria-label={t('HOME.PLAYLISTS.SELECT_PLAYLIST')}
                        rightIcon={<ChevronDown className="w-3.5 h-3.5" />}
                        className="max-w-[180px]"
                        {...triggerProps}
                    >
                        <span className="truncate">
                            {activePlaylist?.title ||
                                t('HOME.PLAYLISTS.SELECT_PLAYLIST')}
                        </span>
                    </Button>
                )}
            />

            <div className="sv-no-drag relative flex-1 min-w-[120px] max-w-md">
                <Search
                    aria-hidden="true"
                    className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-[var(--app-muted-color)] pointer-events-none"
                />
                <input
                    type="search"
                    value={searchQuery}
                    aria-label={searchPlaceholder}
                    placeholder={searchPlaceholder}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    onKeyDown={(e) => {
                        if (e.key === 'Enter' && searchQuery.trim()) {
                            if (
                                currentRoute !== 'live' &&
                                currentRoute !== 'movies' &&
                                currentRoute !== 'series' &&
                                currentRoute !== 'epg'
                            ) {
                                navigate('search');
                            }
                        }
                    }}
                    className="w-full h-8 pl-8 pr-8 rounded-[var(--app-radius-lg)] bg-[var(--app-search-bg)] border border-[var(--app-search-border)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] placeholder:text-[var(--app-muted-color)] focus:outline-none focus:border-[var(--app-selection-border)]"
                />
                {searchQuery ? (
                    <button
                        type="button"
                        aria-label={t('CLEAR_SEARCH')}
                        onClick={() => setSearchQuery('')}
                        className="absolute right-2 top-1/2 -translate-y-1/2 p-0.5 rounded text-[var(--app-muted-color)] hover:text-[var(--app-heading-color)] cursor-pointer"
                    >
                        <X className="w-3.5 h-3.5" />
                    </button>
                ) : null}
            </div>

            <div className="ml-auto flex items-center gap-1.5 shrink-0">
                {layoutTier !== 'narrow' && availableUpdate ? (
                    <Button
                        variant="secondary"
                        size="sm"
                        aria-label={t('ABOUT.BADGE_LABEL', {
                            version: availableUpdate.version,
                        })}
                        leftIcon={<ArrowUpCircle className="w-3.5 h-3.5" />}
                        onClick={() => setUpdateDialogOpen(true)}
                    >
                        <span>v{availableUpdate.version}</span>
                    </Button>
                ) : null}

                {layoutTier !== 'narrow' ? (
                    <Button
                        variant="secondary"
                        size="sm"
                        aria-label={t('WORKSPACE.SHELL.OPEN_COMMAND_PALETTE')}
                        title={t('WORKSPACE.SHELL.COMMAND_PALETTE_SHORTCUT')}
                        leftIcon={<Command className="w-3.5 h-3.5" />}
                        onClick={() => setCommandPaletteOpen(true)}
                    >
                        <span className="hidden sm:inline">Ctrl+K</span>
                    </Button>
                ) : null}

                {layoutTier !== 'narrow' && parentalStatus.enabled ? (
                    <Button
                        variant={isParentalLocked ? 'secondary' : 'ghost'}
                        size="sm"
                        aria-label={
                            isParentalLocked
                                ? t('SETTINGS.PARENTAL_LOCK.UNLOCK')
                                : t('SETTINGS.PARENTAL_LOCK.LOCK_NOW')
                        }
                        leftIcon={
                            isParentalLocked ? (
                                <Lock className="w-3.5 h-3.5 text-[var(--app-status-warning)]" />
                            ) : (
                                <LockOpen className="w-3.5 h-3.5 text-[var(--app-status-success)]" />
                            )
                        }
                        onClick={handleParentalAction}
                    >
                        <span>
                            {isParentalLocked
                                ? t('SETTINGS.PARENTAL_LOCK.UNLOCK')
                                : t('SETTINGS.PARENTAL_LOCK.LOCK_NOW')}
                        </span>
                    </Button>
                ) : null}

                {layoutTier === 'wide' ? (
                    <>
                        <Button
                            variant="ghost"
                            size="icon"
                            aria-label={t('INFORMATION')}
                            aria-pressed={contextPanelOpen}
                            onClick={toggleContextPanel}
                        >
                            <PanelRight className="w-4 h-4" />
                        </Button>
                        <Button
                            variant="ghost"
                            size="icon"
                            aria-label={t('SETTINGS.KEYBOARD_SHORTCUTS')}
                            title="?"
                            onClick={() => setShortcutsDialogOpen(true)}
                        >
                            <HelpCircle className="w-4 h-4" />
                        </Button>
                        <Button
                            variant="ghost"
                            size="icon"
                            aria-label={t('MENU.SETTINGS_ARIA')}
                            onClick={() => navigate('settings')}
                        >
                            <Settings className="w-4 h-4" />
                        </Button>
                    </>
                ) : null}

                {overflowItems.length > 0 ? (
                    <Menu
                        align="right"
                        ariaLabel={t('MENU.OPEN')}
                        items={overflowItems}
                        trigger={(triggerProps) => (
                            <Button
                                variant="ghost"
                                size="icon"
                                aria-label={t('MENU.OPEN')}
                                {...triggerProps}
                            >
                                <MoreHorizontal className="w-4 h-4" />
                            </Button>
                        )}
                    />
                ) : null}
            </div>
        </div>
    );
}
