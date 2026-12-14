import { useTranslation } from 'react-i18next';
import type { DashboardRailsSettings } from '../../../types';
import type { SettingsSectionProps } from './GeneralSection';
import { SectionHeader, ToggleRow } from './SettingsField';

const RAIL_KEYS: { key: keyof DashboardRailsSettings; labelKey: string }[] = [
    { key: 'hero', labelKey: 'SETTINGS.DASHBOARD_HERO' },
    { key: 'continueWatching', labelKey: 'SETTINGS.DASHBOARD_RAIL_CONTINUE' },
    { key: 'liveFavorites', labelKey: 'SETTINGS.DASHBOARD_RAIL_LIVE_FAVORITES' },
    { key: 'recentlyWatchedLive', labelKey: 'SETTINGS.DASHBOARD_RAIL_RECENT_LIVE' },
    { key: 'favoriteMoviesAndSeries', labelKey: 'SETTINGS.DASHBOARD_RAIL_FAVORITE_VOD' },
    { key: 'recentSources', labelKey: 'SETTINGS.DASHBOARD_RAIL_SOURCES' },
    { key: 'xtreamRecentlyAdded', labelKey: 'SETTINGS.DASHBOARD_RAIL_XTREAM_ADDED' },
    { key: 'tmdbTrending', labelKey: 'SETTINGS.DASHBOARD_RAIL_TMDB_TRENDING' },
    {
        key: 'tmdbRecommendations',
        labelKey: 'SETTINGS.DASHBOARD_RAIL_TMDB_RECOMMENDATIONS',
    },
];

export function DashboardSection({ draft, onChange }: SettingsSectionProps) {
    const { t } = useTranslation();

    const toggleRail = (key: keyof DashboardRailsSettings, value: boolean) => {
        onChange({
            dashboardRails: {
                ...draft.dashboardRails,
                [key]: value,
            },
        });
    };

    return (
        <div className="flex flex-col gap-4">
            <SectionHeader
                title={t('SETTINGS.DASHBOARD')}
                subtitle={t('SETTINGS.DASHBOARD_SUBTITLE')}
            />

            <ToggleRow
                label={t('SETTINGS.SHOW_DASHBOARD')}
                description={t('SETTINGS.SHOW_DASHBOARD_DESCRIPTION')}
                checked={draft.showDashboard}
                onChange={(showDashboard) => onChange({ showDashboard })}
            />

            <div className="pt-2 border-t border-[var(--app-separator)] flex flex-col gap-1">
                {RAIL_KEYS.map(({ key, labelKey }) => (
                    <ToggleRow
                        key={key}
                        label={t(labelKey)}
                        checked={draft.dashboardRails[key]}
                        onChange={(checked) => toggleRail(key, checked)}
                    />
                ))}
            </div>
        </div>
    );
}
