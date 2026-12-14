import {
    Bookmark,
    CalendarClock,
    Clapperboard,
    Clock,
    Compass,
    Download,
    Film,
    FolderOpen,
    LayoutDashboard,
    LayoutGrid,
    Radio,
    Search,
    Settings,
    Tv,
} from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
    useDownloadsStore,
    useDvrStore,
    useNavigationStore,
    useSettingsStore,
    type WorkspaceRoute,
} from '../../state';

interface RailItemDef {
    route: WorkspaceRoute;
    labelKey: string;
    icon: ReactNode;
    section: 'primary' | 'library' | 'tools' | 'footer';
}

const RAIL_ITEMS: readonly RailItemDef[] = [
    {
        route: 'dashboard',
        labelKey: 'WORKSPACE.SHELL.RAIL_DASHBOARD',
        icon: <LayoutDashboard className="w-[18px] h-[18px]" />,
        section: 'primary',
    },
    {
        route: 'sources',
        labelKey: 'WORKSPACE.SHELL.RAIL_SOURCES',
        icon: <FolderOpen className="w-[18px] h-[18px]" />,
        section: 'primary',
    },
    {
        route: 'live',
        labelKey: 'WORKSPACE.SHELL.RAIL_LIVE',
        icon: <Tv className="w-[18px] h-[18px]" />,
        section: 'library',
    },
    {
        route: 'movies',
        labelKey: 'WORKSPACE.SHELL.RAIL_MOVIES',
        icon: <Film className="w-[18px] h-[18px]" />,
        section: 'library',
    },
    {
        route: 'series',
        labelKey: 'WORKSPACE.SHELL.RAIL_SERIES',
        icon: <Clapperboard className="w-[18px] h-[18px]" />,
        section: 'library',
    },
    {
        route: 'epg',
        labelKey: 'WORKSPACE.SHELL.RAIL_EPG',
        icon: <CalendarClock className="w-[18px] h-[18px]" />,
        section: 'library',
    },
    {
        route: 'discover',
        labelKey: 'WORKSPACE.SHELL.RAIL_DISCOVER',
        icon: <Compass className="w-[18px] h-[18px]" />,
        section: 'library',
    },
    {
        route: 'multiview',
        labelKey: 'WORKSPACE.SHELL.RAIL_MULTIVIEW',
        icon: <LayoutGrid className="w-[18px] h-[18px]" />,
        section: 'library',
    },
    {
        route: 'favorites',
        labelKey: 'WORKSPACE.SHELL.RAIL_GLOBAL_FAVORITES',
        icon: <Bookmark className="w-[18px] h-[18px]" />,
        section: 'tools',
    },
    {
        route: 'recent',
        labelKey: 'WORKSPACE.SHELL.RAIL_GLOBAL_RECENT',
        icon: <Clock className="w-[18px] h-[18px]" />,
        section: 'tools',
    },
    {
        route: 'search',
        labelKey: 'WORKSPACE.SHELL.RAIL_GLOBAL_SEARCH',
        icon: <Search className="w-[18px] h-[18px]" />,
        section: 'tools',
    },
    {
        route: 'downloads',
        labelKey: 'WORKSPACE.SHELL.RAIL_DOWNLOADS',
        icon: <Download className="w-[18px] h-[18px]" />,
        section: 'tools',
    },
    {
        route: 'dvr',
        labelKey: 'WORKSPACE.SHELL.RAIL_DVR',
        icon: <Radio className="w-[18px] h-[18px]" />,
        section: 'tools',
    },
    {
        route: 'settings',
        labelKey: 'WORKSPACE.SHELL.RAIL_SETTINGS',
        icon: <Settings className="w-[18px] h-[18px]" />,
        section: 'footer',
    },
];

export function LeftRail() {
    const { t } = useTranslation();
    const currentRoute = useNavigationStore((s) => s.current.route);
    const navigate = useNavigationStore((s) => s.navigate);
    const showDashboard = useSettingsStore((s) => s.settings.showDashboard);
    const activeDownloads = useDownloadsStore(
        (s) =>
            s.items.filter(
                (i) => i.status === 'downloading' || i.status === 'queued'
            ).length
    );
    const activeRecordings = useDvrStore(
        (s) => s.recordings.filter((r) => r.status === 'recording').length
    );

    const visibleItems = RAIL_ITEMS.filter(
        (item) => showDashboard || item.route !== 'dashboard'
    );
    const mainItems = visibleItems.filter((i) => i.section !== 'footer');
    const footerItems = visibleItems.filter((i) => i.section === 'footer');

    const renderButton = (item: RailItemDef) => {
        const active = currentRoute === item.route;
        const label = t(item.labelKey);
        const badgeCount =
            item.route === 'downloads'
                ? activeDownloads
                : item.route === 'dvr'
                  ? activeRecordings
                  : 0;

        return (
            <button
                key={item.route}
                type="button"
                aria-label={label}
                aria-current={active ? 'page' : undefined}
                title={label}
                data-route={item.route}
                onClick={() => navigate(item.route)}
                className={[
                    'sv-no-drag relative w-10 h-10 rounded-[var(--app-radius-xl)] inline-flex items-center justify-center transition-all cursor-pointer shrink-0',
                    active
                        ? 'sv-selected-surface'
                        : 'text-[var(--app-muted-color)] border border-transparent hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)]',
                ].join(' ')}
            >
                {item.icon}
                {badgeCount > 0 ? (
                    <span
                        aria-hidden="true"
                        className="absolute -top-0.5 -right-0.5 min-w-[16px] h-4 px-1 rounded-full bg-[var(--app-selection-color)] text-[var(--app-selection-on-color)] text-[length:var(--app-text-2xs)] font-bold leading-4 text-center"
                    >
                        {badgeCount > 9 ? '9+' : badgeCount}
                    </span>
                ) : null}
            </button>
        );
    };

    return (
        <nav
            aria-label={t('WORKSPACE.SHELL.RAIL_SOURCES')}
            className="w-[60px] shrink-0 h-full flex flex-col items-center py-2.5 px-2 bg-[var(--app-rail-bg)] border-r border-[var(--app-separator)] select-none"
        >
            <div className="flex-1 w-full flex flex-col items-center gap-1 overflow-y-auto overflow-x-hidden py-0.5">
                {mainItems.map((item, idx) => {
                    const prev = mainItems[idx - 1];
                    const needsDivider = prev && prev.section !== item.section;
                    return (
                        <div
                            key={item.route}
                            className="flex flex-col items-center gap-1 w-full"
                        >
                            {needsDivider ? (
                                <div
                                    role="separator"
                                    className="w-6 h-px my-1 bg-[var(--app-separator)]"
                                />
                            ) : null}
                            {renderButton(item)}
                        </div>
                    );
                })}
            </div>

            <div className="pt-2 mt-1 border-t border-[var(--app-separator)] flex flex-col items-center gap-1 w-full shrink-0">
                {footerItems.map(renderButton)}
            </div>
        </nav>
    );
}
