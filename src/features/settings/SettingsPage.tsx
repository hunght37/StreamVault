import { RotateCcw, Save } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell } from '../../components/ui';
import { setI18nLanguage } from '../../i18n';
import {
    applyDocumentTheme,
    DEFAULT_SETTINGS,
    useNavigationStore,
    useSettingsStore,
    useToastStore,
} from '../../state';
import type { Settings } from '../../types';
import { AboutSection } from './sections/AboutSection';
import { BackupSection } from './sections/BackupSection';
import { DashboardSection } from './sections/DashboardSection';
import { EpgSection } from './sections/EpgSection';
import { GeneralSection } from './sections/GeneralSection';
import { ParentalSection } from './sections/ParentalSection';
import { PlaybackSection } from './sections/PlaybackSection';
import { RemoteControlSection } from './sections/RemoteControlSection';
import { ResetSection } from './sections/ResetSection';
import { TmdbSection } from './sections/TmdbSection';
import { SECTION_DEFAULT_KEYS } from './sectionDefaults';
import {
    SETTINGS_SECTIONS,
    SettingsSidebar,
    type SettingsSectionId,
} from './SettingsSidebar';

function isValidSection(param?: string): param is SettingsSectionId {
    return SETTINGS_SECTIONS.some((s) => s.id === param);
}

export function SettingsPage() {
    const { t } = useTranslation();
    const routeParam = useNavigationStore((s) => s.current.param);
    const savedSettings = useSettingsStore((s) => s.settings);
    const loaded = useSettingsStore((s) => s.loaded);
    const loadSettings = useSettingsStore((s) => s.loadSettings);
    const saveSettings = useSettingsStore((s) => s.saveSettings);
    const pushToast = useToastStore((s) => s.pushToast);

    const [activeSection, setActiveSection] = useState<SettingsSectionId>(
        isValidSection(routeParam) ? routeParam : 'general'
    );
    const [draft, setDraft] = useState<Settings>(savedSettings);
    const [pendingSection, setPendingSection] =
        useState<SettingsSectionId | null>(null);
    const [saving, setSaving] = useState(false);

    useEffect(() => {
        if (!loaded) {
            void loadSettings();
        }
    }, [loaded, loadSettings]);

    useEffect(() => {
        setDraft(savedSettings);
    }, [savedSettings]);

    useEffect(() => {
        if (isValidSection(routeParam)) {
            setActiveSection(routeParam);
        }
    }, [routeParam]);

    const isDirty = useMemo(
        () => JSON.stringify(draft) !== JSON.stringify(savedSettings),
        [draft, savedSettings]
    );

    const isDirtyRef = useRef(false);
    const savedSettingsRef = useRef(savedSettings);
    isDirtyRef.current = isDirty;
    savedSettingsRef.current = savedSettings;

    useEffect(() => {
        return () => {
            if (isDirtyRef.current) {
                const target = savedSettingsRef.current;
                applyDocumentTheme(target.theme, target.coverSize);
                void setI18nLanguage(target.language);
            }
        };
    }, []);

    const patchDraft = (patch: Partial<Settings>) => {
        setDraft((prev) => ({ ...prev, ...patch }));
    };

    const handleSave = async (): Promise<boolean> => {
        setSaving(true);
        try {
            const saved = await saveSettings(draft);
            isDirtyRef.current = false;
            savedSettingsRef.current = saved;
            setDraft(saved);
            pushToast({ message: t('SETTINGS.SETTINGS_SAVED'), variant: 'success' });
            return true;
        } catch (err) {
            pushToast({
                message:
                    err instanceof Error
                        ? err.message
                        : t('SETTINGS.SETTINGS_SAVE_FAILED'),
                variant: 'danger',
            });
            return false;
        } finally {
            setSaving(false);
        }
    };

    const revertLivePreviews = (target: Settings) => {
        applyDocumentTheme(target.theme, target.coverSize);
        void setI18nLanguage(target.language);
    };

    const handleDiscard = () => {
        revertLivePreviews(savedSettings);
        setDraft(savedSettings);
    };

    const handleSelectSection = (target: SettingsSectionId) => {
        if (target === activeSection) {
            return;
        }
        if (isDirty) {
            setPendingSection(target);
            return;
        }
        setActiveSection(target);
    };

    const handleResetSectionDefaults = () => {
        const keys = SECTION_DEFAULT_KEYS[activeSection];
        if (!keys) {
            return;
        }
        const patch: Partial<Settings> = {};
        for (const key of keys) {
            (patch as Record<string, unknown>)[key] = DEFAULT_SETTINGS[key];
        }
        const next = { ...draft, ...patch };
        revertLivePreviews(next);
        setDraft(next);
    };

    const canResetSection = Boolean(SECTION_DEFAULT_KEYS[activeSection]);

    return (
        <section className="h-full flex flex-col gap-4 p-5 overflow-hidden">
            <header className="flex flex-wrap items-center justify-between gap-3 shrink-0">
                <div>
                    <h1 className="m-0 text-[length:var(--app-text-2xl)] font-semibold text-[var(--app-heading-color)]">
                        {t('SETTINGS.TITLE')}
                    </h1>
                    {isDirty ? (
                        <div className="mt-0.5 text-[length:var(--app-text-xs)] text-[var(--app-status-warning)]">
                            {t('SETTINGS.UNSAVED_CHANGES')}
                        </div>
                    ) : null}
                </div>

                <div className="flex flex-wrap items-center gap-2">
                    {canResetSection ? (
                        <Button
                            size="sm"
                            variant="ghost"
                            leftIcon={<RotateCcw className="w-3.5 h-3.5" />}
                            onClick={handleResetSectionDefaults}
                        >
                            Reset defaults
                        </Button>
                    ) : null}
                    {isDirty ? (
                        <Button size="sm" variant="secondary" onClick={handleDiscard}>
                            {t('SETTINGS.DISCARD_CHANGES')}
                        </Button>
                    ) : null}
                    <Button
                        size="sm"
                        variant="primary"
                        loading={saving}
                        disabled={!isDirty}
                        leftIcon={<Save className="w-3.5 h-3.5" />}
                        onClick={() => void handleSave()}
                    >
                        {t('SETTINGS.SAVE_CHANGES')}
                    </Button>
                </div>
            </header>

            <div className="flex-1 min-h-0 flex flex-col md:flex-row gap-5">
                <SettingsSidebar
                    activeSection={activeSection}
                    onSelectSection={handleSelectSection}
                />

                <div className="flex-1 min-w-0 overflow-y-auto rounded-[var(--app-radius-2xl)] border border-[var(--app-line-strong)] bg-[var(--app-widget-bg)] p-5">
                    {activeSection === 'general' ? (
                        <GeneralSection draft={draft} onChange={patchDraft} />
                    ) : activeSection === 'playback' ? (
                        <PlaybackSection draft={draft} onChange={patchDraft} />
                    ) : activeSection === 'epg' ? (
                        <EpgSection draft={draft} onChange={patchDraft} />
                    ) : activeSection === 'dashboard' ? (
                        <DashboardSection draft={draft} onChange={patchDraft} />
                    ) : activeSection === 'remote-control' ? (
                        <RemoteControlSection draft={draft} onChange={patchDraft} />
                    ) : activeSection === 'tmdb' ? (
                        <TmdbSection draft={draft} onChange={patchDraft} />
                    ) : activeSection === 'parental' ? (
                        <ParentalSection draft={draft} onChange={patchDraft} />
                    ) : activeSection === 'backup' ? (
                        <BackupSection />
                    ) : activeSection === 'reset' ? (
                        <ResetSection
                            onResetComplete={(defaults) => {
                                revertLivePreviews(defaults);
                                setDraft(defaults);
                            }}
                        />
                    ) : (
                        <AboutSection />
                    )}
                </div>
            </div>

            <DialogShell
                open={pendingSection !== null}
                onClose={() => setPendingSection(null)}
                title={t('SETTINGS.UNSAVED_DIALOG_TITLE')}
                size="sm"
                footer={
                    <>
                        <Button
                            size="sm"
                            variant="ghost"
                            onClick={() => setPendingSection(null)}
                        >
                            {t('CANCEL')}
                        </Button>
                        <Button
                            size="sm"
                            variant="secondary"
                            onClick={() => {
                                const target = pendingSection;
                                handleDiscard();
                                setPendingSection(null);
                                if (target) {
                                    setActiveSection(target);
                                }
                            }}
                        >
                            {t('SETTINGS.UNSAVED_DIALOG_DISCARD')}
                        </Button>
                        <Button
                            size="sm"
                            variant="primary"
                            loading={saving}
                            onClick={() => {
                                const target = pendingSection;
                                void handleSave().then((ok) => {
                                    if (ok) {
                                        setPendingSection(null);
                                        if (target) {
                                            setActiveSection(target);
                                        }
                                    }
                                });
                            }}
                        >
                            {t('SETTINGS.UNSAVED_DIALOG_SAVE')}
                        </Button>
                    </>
                }
            >
                <p className="m-0">{t('SETTINGS.UNSAVED_DIALOG_MESSAGE')}</p>
            </DialogShell>
        </section>
    );
}
