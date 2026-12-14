import { ArrowUpDown, Eye, EyeOff, Search, SlidersHorizontal, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button, Menu, SegmentedControl, type MenuEntry } from '../../components/ui';
import { useSettingsStore } from '../../state';
import type { ContentSort, CoverSize } from '../../types';

export interface RefineMenuProps {
    sortBy: ContentSort;
    onSortChange: (next: ContentSort) => void;
    filterText: string;
    onFilterTextChange: (next: string) => void;
    totalCount?: number;
}

const SORT_VALUES: readonly ContentSort[] = [
    'default',
    'title-asc',
    'title-desc',
    'added-desc',
    'rating-desc',
];

function getSortLabel(sort: ContentSort, t: (k: string) => string): string {
    switch (sort) {
        case 'title-asc':
            return t('HOME.SORT_OPTIONS.NAME_ASC');
        case 'title-desc':
            return t('HOME.SORT_OPTIONS.NAME_DESC');
        case 'added-desc':
            return t('HOME.SORT_OPTIONS.NEWEST');
        case 'rating-desc':
            return 'Rating';
        default:
            return t('HOME.SORT_OPTIONS.CUSTOM_ORDER');
    }
}

export function RefineMenu({
    sortBy,
    onSortChange,
    filterText,
    onFilterTextChange,
    totalCount,
}: RefineMenuProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const patchSettings = useSettingsStore((s) => s.patchSettings);
    const saveSettings = useSettingsStore((s) => s.saveSettings);

    const updateCoverSize = (coverSize: CoverSize) => {
        const next = { ...settings, coverSize };
        patchSettings({ coverSize });
        void saveSettings(next).catch(() => {});
    };

    const toggleCoverTitles = () => {
        const showCoverTitles = !settings.showCoverTitles;
        const next = { ...settings, showCoverTitles };
        patchSettings({ showCoverTitles });
        void saveSettings(next).catch(() => {});
    };

    const sortMenuItems: MenuEntry[] = SORT_VALUES.map((val) => ({
        id: val,
        label: getSortLabel(val, t),
        role: 'menuitemradio',
        checked: sortBy === val,
        onSelect: () => onSortChange(val),
    }));

    const coverOptions: Array<{ value: CoverSize; label: string }> = [
        { value: 'small', label: t('SETTINGS.COVER_SIZE_SMALL') },
        { value: 'medium', label: t('SETTINGS.COVER_SIZE_MEDIUM') },
        { value: 'large', label: t('SETTINGS.COVER_SIZE_LARGE') },
    ];

    return (
        <div className="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 border-b border-[var(--app-separator)] bg-[var(--app-content-bg)]">
            <div className="flex items-center gap-2 min-w-[200px] flex-1 max-w-sm">
                <div className="relative flex-1">
                    <Search
                        className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--app-muted-color)] pointer-events-none"
                        aria-hidden="true"
                    />
                    <input
                        type="search"
                        value={filterText}
                        onChange={(e) => onFilterTextChange(e.target.value)}
                        placeholder={t('HOME.FILTER_BY_NAME')}
                        aria-label={t('HOME.FILTER_BY_NAME')}
                        className="sv-no-drag w-full h-8 pl-8 pr-7 rounded-[var(--app-radius-md)] border border-[var(--app-search-border)] bg-[var(--app-search-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] placeholder:text-[var(--app-muted-color)]"
                    />
                    {filterText ? (
                        <button
                            type="button"
                            aria-label={t('CLEAR_SEARCH')}
                            onClick={() => onFilterTextChange('')}
                            className="sv-no-drag absolute right-1.5 top-1/2 -translate-y-1/2 p-1 rounded text-[var(--app-muted-color)] hover:text-[var(--app-heading-color)] cursor-pointer"
                        >
                            <X className="w-3.5 h-3.5" />
                        </button>
                    ) : null}
                </div>
                {typeof totalCount === 'number' ? (
                    <span className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] whitespace-nowrap">
                        {totalCount}
                    </span>
                ) : null}
            </div>

            <div className="flex flex-wrap items-center gap-2">
                <Menu
                    ariaLabel="Sort catalog"
                    items={sortMenuItems}
                    trigger={(props) => (
                        <Button
                            variant="secondary"
                            size="sm"
                            leftIcon={<ArrowUpDown className="w-3.5 h-3.5" />}
                            {...props}
                        >
                            {getSortLabel(sortBy, t)}
                        </Button>
                    )}
                />

                <SegmentedControl<CoverSize>
                    ariaLabel={t('SETTINGS.COVER_SIZE')}
                    value={settings.coverSize}
                    onChange={updateCoverSize}
                    options={coverOptions}
                />

                <Button
                    variant={settings.showCoverTitles ? 'secondary' : 'primary'}
                    size="sm"
                    onClick={toggleCoverTitles}
                    aria-pressed={settings.showCoverTitles}
                    title={t('SETTINGS.COVER_TITLES')}
                    leftIcon={
                        settings.showCoverTitles ? (
                            <Eye className="w-3.5 h-3.5" />
                        ) : (
                            <EyeOff className="w-3.5 h-3.5" />
                        )
                    }
                >
                    <SlidersHorizontal className="w-3.5 h-3.5 hidden" aria-hidden="true" />
                    {t('SETTINGS.COVER_TITLES')}
                </Button>
            </div>
        </div>
    );
}
