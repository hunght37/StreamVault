import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell } from '../../components/ui';
import type { DashboardRailsSettings } from '../../types';

export const DASHBOARD_RAIL_KEYS: ReadonlyArray<{
    key: keyof DashboardRailsSettings;
    labelKey: string;
}> = [
    { key: 'hero', labelKey: 'SETTINGS.DASHBOARD_HERO' },
    { key: 'continueWatching', labelKey: 'SETTINGS.DASHBOARD_RAIL_CONTINUE' },
    { key: 'liveFavorites', labelKey: 'SETTINGS.DASHBOARD_RAIL_LIVE_FAVORITES' },
    { key: 'recentlyWatchedLive', labelKey: 'SETTINGS.DASHBOARD_RAIL_RECENT_LIVE' },
    { key: 'favoriteMoviesAndSeries', labelKey: 'SETTINGS.DASHBOARD_RAIL_FAVORITE_VOD' },
    { key: 'recentSources', labelKey: 'SETTINGS.DASHBOARD_RAIL_SOURCES' },
    { key: 'xtreamRecentlyAdded', labelKey: 'SETTINGS.DASHBOARD_RAIL_XTREAM_ADDED' },
    { key: 'tmdbTrending', labelKey: 'SETTINGS.DASHBOARD_RAIL_TMDB_TRENDING' },
    { key: 'tmdbRecommendations', labelKey: 'SETTINGS.DASHBOARD_RAIL_TMDB_RECOMMENDATIONS' },
];

export interface DashboardCustomizeDialogProps {
    open: boolean;
    rails: DashboardRailsSettings;
    onClose: () => void;
    onSave: (nextRails: DashboardRailsSettings) => Promise<void>;
}

export function DashboardCustomizeDialog({
    open,
    rails,
    onClose,
    onSave,
}: DashboardCustomizeDialogProps) {
    const { t } = useTranslation();
    const [draft, setDraft] = useState<DashboardRailsSettings>(rails);
    const [saving, setSaving] = useState(false);

    useEffect(() => {
        if (open) {
            setDraft(rails);
        }
    }, [open, rails]);

    const toggle = (key: keyof DashboardRailsSettings) => {
        setDraft((prev) => ({ ...prev, [key]: !prev[key] }));
    };

    const handleSave = async () => {
        setSaving(true);
        try {
            await onSave(draft);
            onClose();
        } finally {
            setSaving(false);
        }
    };

    return (
        <DialogShell
            open={open}
            onClose={onClose}
            title={t('SETTINGS.DASHBOARD')}
            subtitle={t('SETTINGS.DASHBOARD_SUBTITLE')}
            size="sm"
            footer={
                <>
                    <Button variant="ghost" size="sm" onClick={onClose}>
                        {t('CANCEL')}
                    </Button>
                    <Button
                        variant="primary"
                        size="sm"
                        loading={saving}
                        onClick={() => void handleSave()}
                    >
                        {t('SETTINGS.SAVE_CHANGES')}
                    </Button>
                </>
            }
        >
            <div className="flex flex-col gap-2">
                {DASHBOARD_RAIL_KEYS.map(({ key, labelKey }) => (
                    <label
                        key={key}
                        className="flex items-center justify-between gap-3 px-3 py-2 rounded-[var(--app-radius-lg)] bg-[var(--app-content-bg)] border border-[var(--app-line-subtle)] cursor-pointer"
                    >
                        <span className="text-[length:var(--app-text-sm)] font-medium text-[var(--app-heading-color)]">
                            {t(labelKey)}
                        </span>
                        <input
                            type="checkbox"
                            checked={draft[key]}
                            onChange={() => toggle(key)}
                            className="w-4 h-4 accent-[var(--app-selection-color)] cursor-pointer"
                        />
                    </label>
                ))}
            </div>
        </DialogShell>
    );
}
