import {
    Calendar,
    DatabaseBackup,
    Film,
    Info,
    LayoutDashboard,
    Play,
    RotateCcw,
    Shield,
    SlidersHorizontal,
    Smartphone,
} from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

export type SettingsSectionId =
    | 'general'
    | 'playback'
    | 'epg'
    | 'dashboard'
    | 'remote-control'
    | 'tmdb'
    | 'parental'
    | 'backup'
    | 'reset'
    | 'about';

export const SETTINGS_SECTIONS: {
    id: SettingsSectionId;
    labelKey: string;
    icon: ReactNode;
}[] = [
    {
        id: 'general',
        labelKey: 'SETTINGS.NAV_GENERAL',
        icon: <SlidersHorizontal className="w-4 h-4" />,
    },
    {
        id: 'playback',
        labelKey: 'SETTINGS.NAV_PLAYBACK',
        icon: <Play className="w-4 h-4" />,
    },
    {
        id: 'epg',
        labelKey: 'SETTINGS.NAV_EPG',
        icon: <Calendar className="w-4 h-4" />,
    },
    {
        id: 'dashboard',
        labelKey: 'SETTINGS.NAV_DASHBOARD',
        icon: <LayoutDashboard className="w-4 h-4" />,
    },
    {
        id: 'remote-control',
        labelKey: 'SETTINGS.NAV_REMOTE',
        icon: <Smartphone className="w-4 h-4" />,
    },
    {
        id: 'tmdb',
        labelKey: 'SETTINGS.NAV_TMDB',
        icon: <Film className="w-4 h-4" />,
    },
    {
        id: 'parental',
        labelKey: 'SETTINGS.NAV_PARENTAL',
        icon: <Shield className="w-4 h-4" />,
    },
    {
        id: 'backup',
        labelKey: 'SETTINGS.NAV_BACKUP',
        icon: <DatabaseBackup className="w-4 h-4" />,
    },
    {
        id: 'reset',
        labelKey: 'SETTINGS.NAV_RESET',
        icon: <RotateCcw className="w-4 h-4" />,
    },
    {
        id: 'about',
        labelKey: 'SETTINGS.NAV_ABOUT',
        icon: <Info className="w-4 h-4" />,
    },
];

export interface SettingsSidebarProps {
    activeSection: SettingsSectionId;
    onSelectSection: (section: SettingsSectionId) => void;
}

export function SettingsSidebar({
    activeSection,
    onSelectSection,
}: SettingsSidebarProps) {
    const { t } = useTranslation();

    return (
        <nav
            aria-label="Settings sections"
            className="w-full md:w-56 shrink-0 flex flex-row md:flex-col gap-1 overflow-x-auto md:overflow-visible"
        >
            {SETTINGS_SECTIONS.map((sec) => {
                const active = activeSection === sec.id;
                return (
                    <button
                        key={sec.id}
                        type="button"
                        aria-current={active ? 'page' : undefined}
                        onClick={() => onSelectSection(sec.id)}
                        className={[
                            'h-10 px-3 rounded-[var(--app-radius-lg)] flex items-center gap-2.5 text-left text-[length:var(--app-text-sm)] font-medium transition-colors cursor-pointer shrink-0',
                            active
                                ? 'sv-selected-surface'
                                : 'text-[var(--app-heading-color)] hover:bg-[var(--app-card-hover-bg)]',
                        ].join(' ')}
                    >
                        <span className="shrink-0">{sec.icon}</span>
                        <span className="truncate">{t(sec.labelKey)}</span>
                    </button>
                );
            })}
        </nav>
    );
}
