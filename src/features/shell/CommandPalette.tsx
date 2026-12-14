import {
    Command,
    Compass,
    Globe,
    HelpCircle,
    Lock,
    LockOpen,
    Palette,
    PanelRight,
    PlaySquare,
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { DialogShell } from '../../components/ui';
import {
    useNavigationStore,
    useParentalStore,
    useSettingsStore,
    useSourcesStore,
    type WorkspaceRoute,
} from '../../state';
import type { Language, ThemePreset } from '../../types';

interface PaletteAction {
    id: string;
    category: string;
    label: string;
    keywords: string;
    icon: ReactNode;
    active?: boolean;
    run: () => void;
}

const ROUTE_ENTRIES: readonly { route: WorkspaceRoute; key: string }[] = [
    { route: 'dashboard', key: 'WORKSPACE.SHELL.RAIL_DASHBOARD' },
    { route: 'sources', key: 'WORKSPACE.SHELL.RAIL_SOURCES' },
    { route: 'live', key: 'WORKSPACE.SHELL.RAIL_LIVE' },
    { route: 'movies', key: 'WORKSPACE.SHELL.RAIL_MOVIES' },
    { route: 'series', key: 'WORKSPACE.SHELL.RAIL_SERIES' },
    { route: 'epg', key: 'WORKSPACE.SHELL.RAIL_EPG' },
    { route: 'discover', key: 'WORKSPACE.SHELL.RAIL_DISCOVER' },
    { route: 'multiview', key: 'WORKSPACE.SHELL.RAIL_MULTIVIEW' },
    { route: 'favorites', key: 'WORKSPACE.SHELL.RAIL_GLOBAL_FAVORITES' },
    { route: 'recent', key: 'WORKSPACE.SHELL.RAIL_GLOBAL_RECENT' },
    { route: 'search', key: 'WORKSPACE.SHELL.RAIL_GLOBAL_SEARCH' },
    { route: 'downloads', key: 'WORKSPACE.SHELL.RAIL_DOWNLOADS' },
    { route: 'dvr', key: 'WORKSPACE.SHELL.RAIL_DVR' },
    { route: 'settings', key: 'WORKSPACE.SHELL.RAIL_SETTINGS' },
];

const THEME_ENTRIES: readonly { id: ThemePreset; key: string }[] = [
    { id: 'dark', key: 'THEMES.DARK_THEME' },
    { id: 'light', key: 'THEMES.LIGHT_THEME' },
    { id: 'cream', key: 'THEMES.CREAM_THEME' },
    { id: 'mocha', key: 'THEMES.MOCHA_THEME' },
    { id: 'night-owl', key: 'THEMES.NIGHT_OWL_THEME' },
    { id: 'black-oled', key: 'THEMES.BLACK_OLED_THEME' },
    { id: 'high-contrast', key: 'THEMES.HIGH_CONTRAST_THEME' },
];

export function CommandPalette() {
    const { t } = useTranslation();
    const open = useNavigationStore((s) => s.commandPaletteOpen);
    const setOpen = useNavigationStore((s) => s.setCommandPaletteOpen);
    const navigate = useNavigationStore((s) => s.navigate);
    const currentRoute = useNavigationStore((s) => s.current.route);
    const toggleContextPanel = useNavigationStore((s) => s.toggleContextPanel);
    const setShortcutsDialogOpen = useNavigationStore(
        (s) => s.setShortcutsDialogOpen
    );

    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const setActivePlaylist = useSourcesStore((s) => s.setActivePlaylist);

    const settings = useSettingsStore((s) => s.settings);
    const patchSettings = useSettingsStore((s) => s.patchSettings);
    const saveSettings = useSettingsStore((s) => s.saveSettings);

    const parentalStatus = useParentalStore((s) => s.status);
    const setPinDialogOpen = useParentalStore((s) => s.setPinDialogOpen);
    const lockNow = useParentalStore((s) => s.lockNow);

    const [query, setQuery] = useState('');
    const [selectedIndex, setSelectedIndex] = useState(0);
    const inputRef = useRef<HTMLInputElement>(null);

    useEffect(() => {
        if (open) {
            setQuery('');
            setSelectedIndex(0);
            window.setTimeout(() => inputRef.current?.focus(), 0);
        }
    }, [open]);

    const actions = useMemo<PaletteAction[]>(() => {
        const applyTheme = (theme: ThemePreset) => {
            patchSettings({ theme });
            void saveSettings({ ...settings, theme }).catch(() => {});
        };
        const applyLanguage = (language: Language) => {
            patchSettings({ language });
            void saveSettings({ ...settings, language }).catch(() => {});
        };

        const list: PaletteAction[] = [];

        for (const item of ROUTE_ENTRIES) {
            if (!settings.showDashboard && item.route === 'dashboard') {
                continue;
            }
            const label = t(item.key);
            list.push({
                id: `nav-${item.route}`,
                category: t('HOME.TITLE'),
                label,
                keywords: `navigate go ${item.route} ${label}`,
                icon: <Compass className="w-4 h-4" />,
                active: currentRoute === item.route,
                run: () => navigate(item.route),
            });
        }

        for (const pl of playlists) {
            const title = pl.title || t('HOME.PLAYLISTS.UNTITLED_PLAYLIST');
            list.push({
                id: `source-${pl._id}`,
                category: t('HOME.PLAYLISTS.MY_PLAYLISTS'),
                label: title,
                keywords: `source playlist switch ${title} ${pl.type ?? ''}`,
                icon: <PlaySquare className="w-4 h-4" />,
                active: pl._id === activePlaylistId,
                run: () => setActivePlaylist(pl._id),
            });
        }

        for (const theme of THEME_ENTRIES) {
            const label = `${t('SETTINGS.THEME')}: ${t(theme.key)}`;
            list.push({
                id: `theme-${theme.id}`,
                category: t('SETTINGS.THEME'),
                label,
                keywords: `theme palette appearance ${theme.id} ${t(theme.key)}`,
                icon: <Palette className="w-4 h-4" />,
                active: settings.theme === theme.id,
                run: () => applyTheme(theme.id),
            });
        }

        const langOptions: { code: Language; label: string }[] = [
            { code: 'en', label: t('LANGUAGES.ENGLISH') },
            { code: 'vi', label: t('LANGUAGES.VIETNAMESE') },
        ];
        for (const lang of langOptions) {
            list.push({
                id: `lang-${lang.code}`,
                category: t('SETTINGS.LANGUAGE'),
                label: `${t('SETTINGS.LANGUAGE')}: ${lang.label}`,
                keywords: `language i18n ${lang.code} ${lang.label}`,
                icon: <Globe className="w-4 h-4" />,
                active: settings.language === lang.code,
                run: () => applyLanguage(lang.code),
            });
        }

        if (parentalStatus.enabled) {
            const locked = !parentalStatus.unlocked;
            list.push({
                id: 'parental-toggle',
                category: t('SETTINGS.PARENTAL_LOCK.TITLE'),
                label: locked
                    ? t('SETTINGS.PARENTAL_LOCK.UNLOCK')
                    : t('SETTINGS.PARENTAL_LOCK.LOCK_NOW'),
                keywords: 'parental lock unlock pin',
                icon: locked ? (
                    <Lock className="w-4 h-4" />
                ) : (
                    <LockOpen className="w-4 h-4" />
                ),
                run: () => {
                    if (locked) {
                        setPinDialogOpen(true);
                    } else {
                        void lockNow().catch(() => {});
                    }
                },
            });
        } else {
            list.push({
                id: 'parental-settings',
                category: t('SETTINGS.PARENTAL_LOCK.TITLE'),
                label: t('SETTINGS.PARENTAL_LOCK.TITLE'),
                keywords: 'parental lock pin settings',
                icon: <Lock className="w-4 h-4" />,
                run: () => navigate('settings', 'parental'),
            });
        }

        list.push(
            {
                id: 'toggle-context-panel',
                category: t('INFORMATION'),
                label: t('INFORMATION'),
                keywords: 'context panel sidebar info',
                icon: <PanelRight className="w-4 h-4" />,
                run: () => toggleContextPanel(),
            },
            {
                id: 'open-shortcuts',
                category: t('SETTINGS.KEYBOARD_SHORTCUTS'),
                label: t('SETTINGS.KEYBOARD_SHORTCUTS'),
                keywords: 'keyboard shortcuts help ?',
                icon: <HelpCircle className="w-4 h-4" />,
                run: () => setShortcutsDialogOpen(true),
            }
        );

        return list;
    }, [
        activePlaylistId,
        currentRoute,
        lockNow,
        navigate,
        parentalStatus.enabled,
        parentalStatus.unlocked,
        patchSettings,
        playlists,
        saveSettings,
        setActivePlaylist,
        setPinDialogOpen,
        setShortcutsDialogOpen,
        settings,
        t,
        toggleContextPanel,
    ]);

    const filtered = useMemo(() => {
        const needle = query.trim().toLowerCase();
        if (!needle) {
            return actions;
        }
        return actions.filter(
            (a) =>
                a.label.toLowerCase().includes(needle) ||
                a.category.toLowerCase().includes(needle) ||
                a.keywords.toLowerCase().includes(needle)
        );
    }, [actions, query]);

    const clampedIdx =
        filtered.length === 0 ? 0 : Math.min(selectedIndex, filtered.length - 1);

    const executeAction = (action: PaletteAction) => {
        setOpen(false);
        action.run();
    };

    return (
        <DialogShell
            open={open}
            onClose={() => setOpen(false)}
            title={t('WORKSPACE.COMMAND_PALETTE.TITLE')}
            size="md"
        >
            <div className="flex flex-col gap-3">
                <div className="relative">
                    <Command
                        aria-hidden="true"
                        className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-[var(--app-muted-color)] pointer-events-none"
                    />
                    <input
                        ref={inputRef}
                        type="text"
                        value={query}
                        aria-label={t('WORKSPACE.COMMAND_PALETTE.SEARCH_PLACEHOLDER')}
                        placeholder={t('WORKSPACE.COMMAND_PALETTE.SEARCH_PLACEHOLDER')}
                        onChange={(e) => {
                            setQuery(e.target.value);
                            setSelectedIndex(0);
                        }}
                        onKeyDown={(e) => {
                            if (e.key === 'ArrowDown') {
                                e.preventDefault();
                                setSelectedIndex((prev) =>
                                    filtered.length === 0
                                        ? 0
                                        : (prev + 1) % filtered.length
                                );
                            } else if (e.key === 'ArrowUp') {
                                e.preventDefault();
                                setSelectedIndex((prev) =>
                                    filtered.length === 0
                                        ? 0
                                        : (prev - 1 + filtered.length) %
                                          filtered.length
                                );
                            } else if (e.key === 'Enter' && filtered[clampedIdx]) {
                                e.preventDefault();
                                executeAction(filtered[clampedIdx]);
                            }
                        }}
                        className="w-full h-10 pl-9 pr-3 rounded-[var(--app-radius-lg)] bg-[var(--app-search-bg)] border border-[var(--app-search-border)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] placeholder:text-[var(--app-muted-color)] focus:outline-none focus:border-[var(--app-selection-border)]"
                    />
                </div>

                <div
                    role="listbox"
                    aria-label={t('WORKSPACE.COMMAND_PALETTE.TITLE')}
                    className="max-h-72 overflow-y-auto flex flex-col gap-1"
                >
                    {filtered.length === 0 ? (
                        <div className="py-6 text-center text-[length:var(--app-text-sm)] text-[var(--app-muted-color)]">
                            {t('WORKSPACE.COMMAND_PALETTE.EMPTY')}
                        </div>
                    ) : (
                        filtered.map((action, idx) => {
                            const selected = idx === clampedIdx;
                            return (
                                <button
                                    key={action.id}
                                    type="button"
                                    role="option"
                                    aria-selected={selected}
                                    onClick={() => executeAction(action)}
                                    className={[
                                        'w-full px-3 py-2 rounded-[var(--app-radius-md)] flex items-center gap-3 text-left transition-colors cursor-pointer',
                                        selected
                                            ? 'bg-[var(--app-list-selected-bg)] text-[var(--app-list-selected-fg)]'
                                            : 'text-[var(--app-heading-color)] hover:bg-[var(--app-card-hover-bg)]',
                                    ].join(' ')}
                                >
                                    <span className="shrink-0 opacity-85">
                                        {action.icon}
                                    </span>
                                    <span className="flex-1 truncate text-[length:var(--app-text-sm)] font-medium">
                                        {action.label}
                                    </span>
                                    <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)] shrink-0">
                                        {action.active
                                            ? `• ${action.category}`
                                            : action.category}
                                    </span>
                                </button>
                            );
                        })
                    )}
                </div>
            </div>
        </DialogShell>
    );
}
