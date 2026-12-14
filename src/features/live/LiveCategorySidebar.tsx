import { Heart, Layers, Tv } from 'lucide-react';
import { useTranslation } from 'react-i18next';

export interface LiveCategoryEntry {
    id: string;
    label: string;
    count: number;
}

export interface LiveCategorySidebarProps {
    categories: LiveCategoryEntry[];
    selectedCategoryId: string;
    totalCount: number;
    favoritesCount: number;
    onSelectCategory: (id: string) => void;
    onManageGroups?: () => void;
}

export const ALL_CATEGORIES_ID = '__all__';
export const FAVORITES_CATEGORY_ID = '__favorites__';

export function LiveCategorySidebar({
    categories,
    selectedCategoryId,
    totalCount,
    favoritesCount,
    onSelectCategory,
    onManageGroups,
}: LiveCategorySidebarProps) {
    const { t } = useTranslation();

    const renderRow = (id: string, label: string, count: number, icon?: React.ReactNode) => {
        const active = selectedCategoryId === id;
        return (
            <button
                key={id}
                type="button"
                aria-current={active ? 'true' : undefined}
                onClick={() => onSelectCategory(id)}
                className={[
                    'w-full h-9 px-2.5 rounded-[var(--app-radius-lg)] flex items-center justify-between gap-2 text-left text-[length:var(--app-text-sm)] transition-colors cursor-pointer',
                    active
                        ? 'sv-selected-surface font-semibold'
                        : 'border border-transparent text-[var(--app-body-color)] hover:bg-[var(--app-card-hover-bg)] hover:text-[var(--app-heading-color)]',
                ].join(' ')}
            >
                <span className="flex items-center gap-2 min-w-0">
                    {icon}
                    <span className="truncate">{label}</span>
                </span>
                <span className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)] shrink-0">
                    {count}
                </span>
            </button>
        );
    };

    return (
        <aside
            aria-label={t('CHANNELS.GROUPS')}
            className="w-56 shrink-0 h-full flex flex-col border-r border-[var(--app-line-subtle)] bg-[var(--app-sidebar-bg)]"
        >
            <div className="flex items-center justify-between px-3 py-2.5 border-b border-[var(--app-line-subtle)]">
                <span className="text-[length:var(--app-text-2xs)] font-semibold uppercase tracking-wider text-[var(--app-eyebrow-color)]">
                    {t('CHANNELS.GROUPS')}
                </span>
                {onManageGroups ? (
                    <button
                        type="button"
                        onClick={onManageGroups}
                        className="text-[length:var(--app-text-2xs)] font-medium text-[var(--app-selection-text-color)] bg-transparent border-0 p-0 cursor-pointer"
                    >
                        {t('CHANNELS.MANAGE_GROUPS')}
                    </button>
                ) : null}
            </div>

            <div className="flex-1 overflow-y-auto p-2 flex flex-col gap-0.5">
                {renderRow(
                    ALL_CATEGORIES_ID,
                    t('CHANNELS.ALL_CHANNELS'),
                    totalCount,
                    <Tv className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                )}
                {renderRow(
                    FAVORITES_CATEGORY_ID,
                    t('CHANNELS.FAVORITES'),
                    favoritesCount,
                    <Heart className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                )}

                {categories.length > 0 ? (
                    <div className="my-1.5 h-px bg-[var(--app-separator)]" />
                ) : null}

                {categories.map((cat) =>
                    renderRow(
                        cat.id,
                        cat.label,
                        cat.count,
                        <Layers className="w-3.5 h-3.5 shrink-0 opacity-60" aria-hidden="true" />
                    )
                )}
            </div>
        </aside>
    );
}
