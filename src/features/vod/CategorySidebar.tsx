import { useTranslation } from 'react-i18next';
import type { CategoryRow } from '../../types';

export interface CategorySidebarProps {
    catalogType: 'movie' | 'series';
    categories: CategoryRow[];
    selectedCategoryId: number | undefined;
    onSelectCategory: (categoryId: number | undefined) => void;
}

export function CategorySidebar({
    catalogType,
    categories,
    selectedCategoryId,
    onSelectCategory,
}: CategorySidebarProps) {
    const { t } = useTranslation();

    return (
        <aside
            aria-label={t('CHANNELS.GROUPS')}
            className="w-56 shrink-0 border-r border-[var(--app-separator)] bg-[var(--app-rail-bg)] flex flex-col min-h-0"
        >
            <div className="px-3 py-2.5 border-b border-[var(--app-separator)] text-[length:var(--app-text-xs)] font-semibold uppercase tracking-wider text-[var(--app-eyebrow-color)]">
                {catalogType === 'movie'
                    ? t('PORTALS.MOVIES')
                    : t('PORTALS.SERIES')}
            </div>
            <div className="flex-1 overflow-y-auto p-1.5 space-y-0.5">
                <button
                    type="button"
                    onClick={() => onSelectCategory(undefined)}
                    aria-pressed={selectedCategoryId === undefined}
                    className={[
                        'sv-no-drag w-full px-2.5 py-2 rounded-[var(--app-radius-md)] text-left text-[length:var(--app-text-sm)] font-medium truncate cursor-pointer transition-colors',
                        selectedCategoryId === undefined
                            ? 'bg-[var(--app-list-selected-bg)] text-[var(--app-list-selected-fg)]'
                            : 'text-[var(--app-body-color)] hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)]',
                    ].join(' ')}
                >
                    {t('PORTALS.ALL_CATEGORIES')}
                </button>
                {categories.map((cat) => {
                    const active = selectedCategoryId === cat.id;
                    return (
                        <button
                            key={cat.id}
                            type="button"
                            onClick={() => onSelectCategory(cat.id)}
                            aria-pressed={active}
                            className={[
                                'sv-no-drag w-full px-2.5 py-2 rounded-[var(--app-radius-md)] text-left text-[length:var(--app-text-sm)] font-medium truncate cursor-pointer transition-colors',
                                active
                                    ? 'bg-[var(--app-list-selected-bg)] text-[var(--app-list-selected-fg)]'
                                    : 'text-[var(--app-body-color)] hover:bg-[var(--app-hover-overlay)] hover:text-[var(--app-heading-color)]',
                            ].join(' ')}
                        >
                            {cat.name}
                        </button>
                    );
                })}
            </div>
        </aside>
    );
}
