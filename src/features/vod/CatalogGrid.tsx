import { useVirtualizer } from '@tanstack/react-virtual';
import { Film, FolderOpen, Star, Tv } from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CoverGridCard, StateView } from '../../components/ui';
import { getCategories, getContentPage } from '../../ipc/tauriBridge';
import {
    useParentalStore,
    useSettingsStore,
    useSourcesStore,
} from '../../state';
import type {
    CategoryRow,
    ContentRow,
    ContentSort,
    Playlist,
    XtreamCatalogItemType,
    XtreamContentType,
} from '../../types';
import { CategorySidebar } from './CategorySidebar';
import { RefineMenu } from './RefineMenu';
import {
    COVER_GAP_PX,
    COVER_MIN_WIDTH_PX,
    computeGridColumns,
} from './vodHelpers';

export interface CatalogGridProps {
    catalogType: 'movie' | 'series';
    playlistId?: string;
    onSelectItem?: (item: ContentRow, playlist: Playlist) => void;
    initialCategoryId?: number;
}

const PAGE_LIMIT = 120;

export function CatalogGrid({
    catalogType,
    playlistId: explicitPlaylistId,
    onSelectItem,
    initialCategoryId,
}: CatalogGridProps) {
    const { t } = useTranslation();
    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const settings = useSettingsStore((s) => s.settings);
    const parentalActive = useParentalStore((s) => Boolean(s.status?.active));

    const targetPlaylistId =
        explicitPlaylistId ?? activePlaylistId ?? playlists[0]?._id ?? null;
    const activePlaylist = useMemo(
        () => playlists.find((p) => p._id === targetPlaylistId) ?? null,
        [playlists, targetPlaylistId]
    );

    const categoryContentType: XtreamContentType =
        catalogType === 'movie' ? 'movies' : 'series';
    const itemContentType: XtreamCatalogItemType = catalogType;

    const [categories, setCategories] = useState<CategoryRow[]>([]);
    const [selectedCategoryId, setSelectedCategoryId] = useState<
        number | undefined
    >(initialCategoryId);
    const [items, setItems] = useState<ContentRow[]>([]);
    const [total, setTotal] = useState(0);
    const [sortBy, setSortBy] = useState<ContentSort>('default');
    const [filterText, setFilterText] = useState('');
    const [loading, setLoading] = useState(false);
    const [loadingMore, setLoadingMore] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const scrollRef = useRef<HTMLDivElement>(null);
    const requestIdRef = useRef(0);
    const [containerWidth, setContainerWidth] = useState(960);

    useEffect(() => {
        const el = scrollRef.current;
        if (!el || typeof ResizeObserver === 'undefined') return;
        const update = () => {
            if (el.clientWidth > 0) setContainerWidth(el.clientWidth);
        };
        update();
        const obs = new ResizeObserver(() => update());
        obs.observe(el);
        return () => obs.disconnect();
    }, []);

    useEffect(() => {
        setSelectedCategoryId(initialCategoryId);
    }, [initialCategoryId, targetPlaylistId]);

    useEffect(() => {
        if (!targetPlaylistId) {
            setCategories([]);
            return;
        }
        let cancelled = false;
        void getCategories({
            playlistId: targetPlaylistId,
            contentType: categoryContentType,
        })
            .then((rows) => {
                if (cancelled) return;
                const visible = rows.filter((c) => !c.hidden);
                setCategories(visible);
                setSelectedCategoryId((prev) =>
                    prev !== undefined && !visible.some((c) => c.id === prev)
                        ? undefined
                        : prev
                );
            })
            .catch(() => {
                if (!cancelled) setCategories([]);
            });
        return () => {
            cancelled = true;
        };
    }, [targetPlaylistId, categoryContentType, parentalActive]);

    const loadFirstPage = useCallback(async () => {
        const requestId = ++requestIdRef.current;
        if (!targetPlaylistId) {
            setItems([]);
            setTotal(0);
            setLoading(false);
            setLoadingMore(false);
            return;
        }
        setLoading(true);
        setLoadingMore(false);
        setError(null);
        try {
            const page = await getContentPage({
                playlistId: targetPlaylistId,
                contentType: itemContentType,
                categoryId: selectedCategoryId,
                offset: 0,
                limit: PAGE_LIMIT,
                sortBy,
            });
            if (requestId !== requestIdRef.current) {
                return;
            }
            setItems(page.items);
            setTotal(page.total);
        } catch (err) {
            if (requestId !== requestIdRef.current) {
                return;
            }
            setError(err instanceof Error ? err.message : String(err));
            setItems([]);
            setTotal(0);
        } finally {
            if (requestId === requestIdRef.current) {
                setLoading(false);
            }
        }
    }, [targetPlaylistId, itemContentType, selectedCategoryId, sortBy, parentalActive]);

    useEffect(() => {
        void loadFirstPage();
        return () => {
            requestIdRef.current += 1;
        };
    }, [loadFirstPage]);

    const loadMore = useCallback(async () => {
        if (!targetPlaylistId || loading || loadingMore || items.length >= total) {
            return;
        }
        const requestId = requestIdRef.current;
        setLoadingMore(true);
        try {
            const page = await getContentPage({
                playlistId: targetPlaylistId,
                contentType: itemContentType,
                categoryId: selectedCategoryId,
                offset: items.length,
                limit: PAGE_LIMIT,
                sortBy,
            });
            if (requestId !== requestIdRef.current) {
                return;
            }
            setItems((prev) => {
                const seen = new Set(prev.map((i) => i.id));
                return [...prev, ...page.items.filter((i) => !seen.has(i.id))];
            });
            setTotal(page.total);
        } catch {
            // Keep existing items on incremental fetch error
        } finally {
            if (requestId === requestIdRef.current) {
                setLoadingMore(false);
            }
        }
    }, [
        targetPlaylistId,
        loading,
        loadingMore,
        items.length,
        total,
        itemContentType,
        selectedCategoryId,
        sortBy,
    ]);

    const filteredItems = useMemo(() => {
        const q = filterText.trim().toLowerCase();
        if (!q) return items;
        return items.filter(
            (item) =>
                item.title.toLowerCase().includes(q) ||
                (item.originalTitle?.toLowerCase().includes(q) ?? false)
        );
    }, [items, filterText]);

    const columns = useMemo(
        () => computeGridColumns(containerWidth - 32, settings.coverSize),
        [containerWidth, settings.coverSize]
    );
    const rowCount = Math.ceil(filteredItems.length / columns);
    const gap = COVER_GAP_PX[settings.coverSize];
    const minCardW = COVER_MIN_WIDTH_PX[settings.coverSize];
    const estimatedCardWidth = Math.max(
        minCardW,
        Math.floor((Math.max(320, containerWidth - 32) - gap * (columns - 1)) / columns)
    );
    const estimatedRowHeight = Math.round(
        estimatedCardWidth * 1.5 + (settings.showCoverTitles ? 54 : 12) + gap
    );

    const rowVirtualizer = useVirtualizer({
        count: rowCount,
        getScrollElement: () => scrollRef.current,
        estimateSize: () => estimatedRowHeight,
        overscan: 3,
        initialRect: { width: 960, height: 640 },
        observeElementRect: (instance, cb) => {
            const el = instance.scrollElement;
            if (!el) return;
            const notify = () => {
                const rect = el.getBoundingClientRect();
                cb({
                    width: rect.width || el.clientWidth || 960,
                    height: rect.height || el.clientHeight || 640,
                });
            };
            notify();
            if (typeof ResizeObserver === 'undefined') return;
            const ro = new ResizeObserver(notify);
            ro.observe(el);
            return () => ro.disconnect();
        },
    });

    const virtualRows = rowVirtualizer.getVirtualItems();

    useEffect(() => {
        const lastRow = virtualRows[virtualRows.length - 1];
        if (lastRow && lastRow.index >= rowCount - 2) {
            void loadMore();
        }
    }, [virtualRows, rowCount, loadMore]);

    if (!targetPlaylistId || !activePlaylist) {
        return (
            <StateView
                kind="empty"
                icon={<FolderOpen className="w-6 h-6" />}
                title={t('HOME.PLAYLISTS.SELECT_PLAYLIST')}
                description={t('HOME.PLAYLISTS.SOURCES_WELCOME_BODY')}
            />
        );
    }

    const EmptyIcon = catalogType === 'movie' ? Film : Tv;

    return (
        <div className="flex h-full min-h-0 bg-[var(--app-content-bg)]">
            <CategorySidebar
                catalogType={catalogType}
                categories={categories}
                selectedCategoryId={selectedCategoryId}
                onSelectCategory={setSelectedCategoryId}
            />

            <div className="flex-1 flex flex-col min-w-0 min-h-0">
                <RefineMenu
                    sortBy={sortBy}
                    onSortChange={setSortBy}
                    filterText={filterText}
                    onFilterTextChange={setFilterText}
                    totalCount={filterText.trim() ? filteredItems.length : total}
                />

                <div
                    ref={scrollRef}
                    data-testid="vod-catalog-scroll"
                    className="flex-1 overflow-y-auto px-4 py-4 min-h-0"
                >
                    {loading ? (
                        <StateView kind="loading" title={t('LOADING')} />
                    ) : error ? (
                        <StateView
                            kind="error"
                            title={t('RETRY')}
                            description={error}
                            primaryAction={{
                                label: t('RETRY'),
                                onClick: () => void loadFirstPage(),
                            }}
                        />
                    ) : filteredItems.length === 0 ? (
                        <StateView
                            kind="empty"
                            icon={<EmptyIcon className="w-6 h-6" />}
                            title={t('CHANNELS.NO_CHANNELS_FOUND')}
                            description={
                                filterText
                                    ? t('CHANNELS.TRY_DIFFERENT_SEARCH')
                                    : undefined
                            }
                        />
                    ) : (
                        <div
                            data-testid="vod-virtual-grid"
                            data-columns={columns}
                            style={{
                                height: `${rowVirtualizer.getTotalSize()}px`,
                                position: 'relative',
                                width: '100%',
                            }}
                        >
                            {virtualRows.map((virtualRow) => {
                                const startIdx = virtualRow.index * columns;
                                const rowItems = filteredItems.slice(
                                    startIdx,
                                    startIdx + columns
                                );
                                return (
                                    <div
                                        key={virtualRow.key}
                                        data-index={virtualRow.index}
                                        style={{
                                            position: 'absolute',
                                            top: 0,
                                            left: 0,
                                            width: '100%',
                                            transform: `translateY(${virtualRow.start}px)`,
                                            display: 'grid',
                                            gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
                                            gap: `${gap}px`,
                                        }}
                                    >
                                        {rowItems.map((item) => (
                                            <CoverGridCard
                                                key={item.id}
                                                title={item.title}
                                                subtitle={
                                                    [
                                                        item.releaseYear
                                                            ? String(item.releaseYear)
                                                            : null,
                                                        item.rating
                                                            ? `★ ${item.rating}`
                                                            : null,
                                                    ]
                                                        .filter(Boolean)
                                                        .join(' · ') || undefined
                                                }
                                                posterUrl={item.posterUrl}
                                                coverSize={settings.coverSize}
                                                showTitle={settings.showCoverTitles}
                                                topRightBadge={
                                                    item.rating ? (
                                                        <span className="inline-flex items-center gap-0.5 px-1.5 py-0.5 rounded-[var(--app-radius-xs)] bg-black/75 text-[var(--app-rating-color)] text-[length:var(--app-text-2xs)] font-semibold">
                                                            <Star className="w-3 h-3 fill-current" />
                                                            {item.rating}
                                                        </span>
                                                    ) : undefined
                                                }
                                                onClick={() =>
                                                    onSelectItem?.(
                                                        item,
                                                        activePlaylist
                                                    )
                                                }
                                            />
                                        ))}
                                    </div>
                                );
                            })}
                        </div>
                    )}
                </div>
            </div>
        </div>
    );
}
