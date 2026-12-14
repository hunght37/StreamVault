import { useTranslation } from 'react-i18next';
import { SegmentedControl } from '../../../components/ui';
import { setI18nLanguage } from '../../../i18n';
import { applyDocumentTheme } from '../../../state';
import type {
    CollectionScopeSetting,
    CoverSize,
    Language,
    Settings,
    StartupBehavior,
    StartupWindowMode,
    ThemePreset,
} from '../../../types';
import { SectionHeader, SettingsRow, ToggleRow } from './SettingsField';

export interface SettingsSectionProps {
    draft: Settings;
    onChange: (patch: Partial<Settings>) => void;
}

const THEME_OPTIONS: { value: ThemePreset; labelKey: string; swatch: string }[] = [
    { value: 'light', labelKey: 'THEMES.LIGHT_THEME', swatch: '#f5f6f8' },
    { value: 'cream', labelKey: 'THEMES.CREAM_THEME', swatch: '#f3eee4' },
    { value: 'dark', labelKey: 'THEMES.DARK_THEME', swatch: '#161a22' },
    { value: 'mocha', labelKey: 'THEMES.MOCHA_THEME', swatch: '#251f1b' },
    { value: 'night-owl', labelKey: 'THEMES.NIGHT_OWL_THEME', swatch: '#071d2b' },
    { value: 'black-oled', labelKey: 'THEMES.BLACK_OLED_THEME', swatch: '#000000' },
    { value: 'high-contrast', labelKey: 'THEMES.HIGH_CONTRAST_THEME', swatch: '#ffd60a' },
];

export function GeneralSection({ draft, onChange }: SettingsSectionProps) {
    const { t } = useTranslation();

    const handleThemeSelect = (theme: ThemePreset) => {
        applyDocumentTheme(theme, draft.coverSize);
        onChange({ theme });
    };

    const handleCoverSize = (coverSize: CoverSize) => {
        applyDocumentTheme(draft.theme, coverSize);
        onChange({ coverSize });
    };

    const handleLanguage = (language: Language) => {
        void setI18nLanguage(language);
        onChange({ language });
    };

    return (
        <div className="flex flex-col gap-5">
            <SectionHeader
                title={t('SETTINGS.GENERAL')}
                subtitle={t('SETTINGS.GENERAL_SUBTITLE')}
            />

            <div className="flex flex-col gap-2">
                <div className="text-[length:var(--app-text-md)] font-medium text-[var(--app-heading-color)]">
                    {t('SETTINGS.THEME')}
                </div>
                <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    {t('SETTINGS.THEME_DESCRIPTION')}
                </div>
                <div
                    role="radiogroup"
                    aria-label={t('SETTINGS.THEME')}
                    className="grid grid-cols-2 sm:grid-cols-4 gap-2 pt-1"
                >
                    {THEME_OPTIONS.map((opt) => {
                        const selected = draft.theme === opt.value;
                        return (
                            <button
                                key={opt.value}
                                type="button"
                                role="radio"
                                aria-checked={selected}
                                onClick={() => handleThemeSelect(opt.value)}
                                className={[
                                    'h-11 px-3 rounded-[var(--app-radius-lg)] flex items-center gap-2.5 text-[length:var(--app-text-sm)] font-medium transition-colors cursor-pointer',
                                    selected
                                        ? 'sv-selected-surface'
                                        : 'bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[var(--app-heading-color)] hover:bg-[var(--app-card-hover-bg)]',
                                ].join(' ')}
                            >
                                <span
                                    className="w-4 h-4 rounded-full border border-[var(--app-line-strong)] shrink-0"
                                    style={{ backgroundColor: opt.swatch }}
                                    aria-hidden="true"
                                />
                                <span className="truncate">{t(opt.labelKey)}</span>
                            </button>
                        );
                    })}
                </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>{t('THEMES.SYSTEM_LIGHT_PAIR')}</span>
                    <select
                        value={draft.systemLightTheme ?? 'light'}
                        onChange={(e) =>
                            onChange({ systemLightTheme: e.target.value as ThemePreset })
                        }
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    >
                        {THEME_OPTIONS.map((opt) => (
                            <option key={opt.value} value={opt.value}>
                                {t(opt.labelKey)}
                            </option>
                        ))}
                    </select>
                </label>

                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>{t('THEMES.SYSTEM_DARK_PAIR')}</span>
                    <select
                        value={draft.systemDarkTheme ?? 'dark'}
                        onChange={(e) =>
                            onChange({ systemDarkTheme: e.target.value as ThemePreset })
                        }
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    >
                        {THEME_OPTIONS.map((opt) => (
                            <option key={opt.value} value={opt.value}>
                                {t(opt.labelKey)}
                            </option>
                        ))}
                    </select>
                </label>
            </div>

            <SettingsRow
                label={t('SETTINGS.LANGUAGE')}
                description={t('SETTINGS.LANGUAGE_DESCRIPTION')}
            >
                <SegmentedControl<Language>
                    value={draft.language}
                    onChange={handleLanguage}
                    ariaLabel={t('SETTINGS.LANGUAGE')}
                    options={[
                        { value: 'en', label: t('LANGUAGES.ENGLISH') },
                        { value: 'vi', label: t('LANGUAGES.VIETNAMESE') },
                    ]}
                />
            </SettingsRow>

            <SettingsRow
                label={t('SETTINGS.COVER_SIZE')}
                description={t('SETTINGS.COVER_SIZE_DESCRIPTION')}
            >
                <SegmentedControl<CoverSize>
                    value={draft.coverSize}
                    onChange={handleCoverSize}
                    ariaLabel={t('SETTINGS.COVER_SIZE')}
                    options={[
                        { value: 'small', label: t('SETTINGS.COVER_SIZE_SMALL') },
                        { value: 'medium', label: t('SETTINGS.COVER_SIZE_MEDIUM') },
                        { value: 'large', label: t('SETTINGS.COVER_SIZE_LARGE') },
                    ]}
                />
            </SettingsRow>

            <ToggleRow
                label={t('SETTINGS.COVER_TITLES')}
                description={t('SETTINGS.COVER_TITLES_DESCRIPTION')}
                checked={draft.showCoverTitles}
                onChange={(showCoverTitles) => onChange({ showCoverTitles })}
            />

            <SettingsRow
                label={t('SETTINGS.COLLECTION_SCOPE')}
                description={t('SETTINGS.COLLECTION_SCOPE_DESCRIPTION')}
            >
                <SegmentedControl<CollectionScopeSetting>
                    value={draft.collectionScope}
                    onChange={(collectionScope) => onChange({ collectionScope })}
                    ariaLabel={t('SETTINGS.COLLECTION_SCOPE')}
                    options={[
                        { value: 'all', label: t('SETTINGS.COLLECTION_SCOPE_ALL') },
                        { value: 'switch', label: t('SETTINGS.COLLECTION_SCOPE_SWITCH') },
                    ]}
                />
            </SettingsRow>

            <ToggleRow
                label={t('SETTINGS.STRIP_COUNTRY_PREFIX')}
                description={t('SETTINGS.STRIP_COUNTRY_PREFIX_DESCRIPTION')}
                checked={draft.stripCountryPrefix}
                onChange={(stripCountryPrefix) => onChange({ stripCountryPrefix })}
            />

            <ToggleRow
                label={t('SETTINGS.SHOW_CAPTIONS')}
                description={t('SETTINGS.SHOW_CAPTIONS_DESCRIPTION')}
                checked={draft.showCaptions}
                onChange={(showCaptions) => onChange({ showCaptions })}
            />

            <SettingsRow
                label={t('SETTINGS.STARTUP_BEHAVIOR')}
                description={t('SETTINGS.STARTUP_BEHAVIOR_DESCRIPTION')}
            >
                <select
                    aria-label={t('SETTINGS.STARTUP_BEHAVIOR')}
                    value={draft.startupBehavior}
                    onChange={(e) =>
                        onChange({ startupBehavior: e.target.value as StartupBehavior })
                    }
                    className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                >
                    <option value="first-view">
                        {t('SETTINGS.STARTUP_BEHAVIOR_FIRST_VIEW')}
                    </option>
                    <option value="restore-last-view">
                        {t('SETTINGS.STARTUP_BEHAVIOR_RESTORE_LAST_VIEW')}
                    </option>
                </select>
            </SettingsRow>

            <SettingsRow
                label={t('SETTINGS.STARTUP_WINDOW_MODE')}
                description={t('SETTINGS.STARTUP_WINDOW_MODE_DESCRIPTION')}
            >
                <select
                    aria-label={t('SETTINGS.STARTUP_WINDOW_MODE')}
                    value={draft.startupWindowMode}
                    onChange={(e) =>
                        onChange({
                            startupWindowMode: e.target.value as StartupWindowMode,
                        })
                    }
                    className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                >
                    <option value="normal">{t('SETTINGS.STARTUP_WINDOW_MODE_NORMAL')}</option>
                    <option value="maximized">
                        {t('SETTINGS.STARTUP_WINDOW_MODE_MAXIMIZED')}
                    </option>
                    <option value="fullscreen">
                        {t('SETTINGS.STARTUP_WINDOW_MODE_FULLSCREEN')}
                    </option>
                </select>
            </SettingsRow>
        </div>
    );
}
