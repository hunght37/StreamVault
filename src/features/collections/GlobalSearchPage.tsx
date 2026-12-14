import { ChevronLeft, ChevronRight, Search } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, StateView } from '../../components/ui';
import { globalSearch, toggleFavorite } from '../../ipc/tauriBridge';
import {
    useNavigationStore,
    useParentalStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../state';
import type { GlobalSearchResult, SearchSource } from '../../types';
import { foldSearchText } from '../../utils';
import {
    resolveCollectionPlayback,
    resolveCollectionPlaybackSync,
} from './resolveCollectionPlayback';
import { SearchResultCard } from './SearchResultCard';

const PAGE_SIZE = 24;
const ALL_SOURCES: SearchSource[] = ['xtream', 'm3u', 'stalker'];
const ALL_TYPES = ['live', 'movie', 'series'] as const;

export function GlobalSearchPage() {
    const { t } = useTranslation();
    const navSearchQuery = useNavigationStore((s) => s.searchQuery);
    const setNavSearchQuery = useNavigationStore((s) => s.setSearchQuery);
    const playlists = useSourcesStore((s) => s.playlists);
    const streamFormat = useSettingsStore((s) => s.settings.streamFormat);
    const parentalActive = useParentalStore((s) => Boolean(s.status?.active));
    const requestPlayback = usePlayerStore((s) => s.requestPlayback);
    const pushToast = useToastStore((s) => s.pushToast);

    const [query, setQuery] = useState(navSearchQuery);
    const [sources, setSources] = useState<SearchSource[]>(ALL_SOURCES);
    const [types, setTypes] = useState<string[]>([...ALL_TYPES]);
    const [page, setPage] = useState(0);
    const [results, setResults] = useState<GlobalSearchResult[]>([]);
    const [loading, setLoading] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const [hasSearched, setHasSearched] = useState(false);
    const [favoritedKeys, setFavoritedKeys] = useState<Record<string, boolean>>({});

    useEffect(() => {
        setQuery(navSearchQuery);
        setPage(0);
    }, [navSearchQuery]);

    const runSearch = useCallback(
        async (term: string, targetPage: number) => {
            const trimmed = term.trim();
            if (!trimmed || sources.length === 0 || types.length === 0) {
                setResults([]);
                setHasSearched(false);
                return;
            }
            setLoading(true);
            setError(null);
            try {
                const rows = await globalSearch({
                    searchTerm: trimmed,
                    types,
                    sources,
                    excludeHidden: true,
                    limit: PAGE_SIZE,
                    offset: targetPage * PAGE_SIZE,
                });
                setResults(rows);
                setHasSearched(true);
            } catch (err) {
                setError(err instanceof Error ? err.message : String(err));
            } finally {
                setLoading(false);
            }
        },
        [sources, types, parentalActive]
    );

    useEffect(() => {
        const timer = setTimeout(() => {
            void runSearch(query, page);
        }, 180);
        return () => clearTimeout(timer);
    }, [query, page, runSearch]);

    const toggleSource = (src: SearchSource) => {
        setPage(0);
        setSources((prev) =>
            prev.includes(src) ? prev.filter((s) => s !== src) : [...prev, src]
        );
    };

    const toggleType = (tp: string) => {
        setPage(0);
        setTypes((prev) =>
            prev.includes(tp) ? prev.filter((item) => item !== tp) : [...prev, tp]
        );
    };

    const handlePlay = async (item: GlobalSearchResult) => {
        const isLive = item.contentType === 'live';
        const contentType = isLive
            ? 'live'
            : item.contentType === 'series'
              ? 'episode'
              : 'vod';
        const source = {
            playlistId: item.playlistId,
            title: item.title,
            contentType,
            xtreamId: item.xtreamId,
            contentId: item.contentId,
            directSource: item.directSource,
            streamUrl: item.streamUrl,
            sourceType: item.sourceType,
            channel: item.channel,
        } as const;
        const dispatchPlayback = (resolved: {
            streamUrl: string;
            headers?: Record<string, string>;
            drm?: import('../../types').ChannelDrm;
        }) => {
            requestPlayback({
                streamUrl: resolved.streamUrl,
                title: item.title,
                headers: resolved.headers,
                drm: resolved.drm,
                isLive,
                playlistId: item.playlistId,
                contentId: item.contentId,
                xtreamId: item.xtreamId,
                contentType,
                posterUrl: item.posterUrl,
                epgChannelId: item.epgChannelId,
            });
        };

        const syncResolved = resolveCollectionPlaybackSync(
            source,
            playlists,
            streamFormat
        );
        if (syncResolved?.streamUrl) {
            dispatchPlayback(syncResolved);
            return;
        }
        try {
            const resolved = await resolveCollectionPlayback(
                source,
                playlists,
                streamFormat
            );
            if (!resolved?.streamUrl) {
                pushToast({
                    message: t('EMBEDDED_MPV.PLAYER.PLAYBACK_FAILED'),
                    variant: 'danger',
                });
                return;
            }
            dispatchPlayback(resolved);
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const handleToggleFavorite = async (item: GlobalSearchResult) => {
        if (typeof item.contentId !== 'number') {
            return;
        }
        const key = `${item.playlistId}:${item.id}`;
        try {
            const nextState = await toggleFavorite(item.contentId, item.playlistId);
            setFavoritedKeys((prev) => ({ ...prev, [key]: nextState }));
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    const foldedQuery = foldSearchText(query.trim());

    return (
        <section className="h-full flex flex-col gap-4 p-5 overflow-y-auto">
            <header className="flex flex-col gap-3">
                <h1 className="m-0 text-[length:var(--app-text-2xl)] font-semibold text-[var(--app-heading-color)]">
                    {t('PORTALS.SEARCH_VIEW.INITIAL_TITLE')}
                </h1>

                <div className="relative">
                    <Search
                        className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-[var(--app-muted-color)]"
                        aria-hidden="true"
                    />
                    <input
                        type="search"
                        value={query}
                        aria-label={t('WORKSPACE.SHELL.SEARCH_GLOBAL_PLACEHOLDER')}
                        placeholder={t('WORKSPACE.SHELL.SEARCH_GLOBAL_PLACEHOLDER')}
                        onChange={(e) => {
                            setPage(0);
                            setQuery(e.target.value);
                            setNavSearchQuery(e.target.value);
                        }}
                        className="w-full h-10 pl-9 pr-3 rounded-[var(--app-radius-lg)] bg-[var(--app-search-bg)] border border-[var(--app-search-border)] text-[length:var(--app-text-md)] text-[var(--app-heading-color)] placeholder:text-[var(--app-muted-color)]"
                    />
                </div>

                <div className="flex flex-wrap items-center gap-3 text-[length:var(--app-text-xs)]">
                    <div className="flex items-center gap-1.5" role="group" aria-label="Source filters">
                        {ALL_SOURCES.map((src) => {
                            const active = sources.includes(src);
                            return (
                                <button
                                    key={src}
                                    type="button"
                                    aria-pressed={active}
                                    onClick={() => toggleSource(src)}
                                    className={[
                                        'h-7 px-2.5 rounded-[var(--app-radius-full)] uppercase font-semibold transition-colors cursor-pointer',
                                        active
                                            ? 'sv-selected-surface'
                                            : 'bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)] text-[var(--app-muted-color)]',
                                    ].join(' ')}
                                >
                                    {src}
                                </button>
                            );
                        })}
                    </div>

                    <span className="h-4 w-px bg-[var(--app-separator)]" aria-hidden="true" />

                    <div className="flex items-center gap-1.5" role="group" aria-label="Type filters">
                        {ALL_TYPES.map((tp) => {
                            const active = types.includes(tp);
                            return (
                                <button
                                    key={tp}
                                    type="button"
                                    aria-pressed={active}
                                    onClick={() => toggleType(tp)}
                                    className={[
                                        'h-7 px-2.5 rounded-[var(--app-radius-full)] capitalize font-semibold transition-colors cursor-pointer',
                                        active
                                            ? 'sv-selected-surface'
                                            : 'bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)] text-[var(--app-muted-color)]',
                                    ].join(' ')}
                                >
                                    {tp}
                                </button>
                            );
                        })}
                    </div>
                </div>
            </header>

            {loading ? (
                <StateView kind="loading" title={t('LOADING')} />
            ) : error ? (
                <StateView
                    kind="error"
                    title="Search failed"
                    description={error}
                    primaryAction={{
                        label: t('RETRY'),
                        onClick: () => void runSearch(query, page),
                    }}
                />
            ) : !hasSearched ? (
                <StateView
                    kind="empty"
                    icon={<Search className="w-5 h-5" />}
                    title={t('PORTALS.SEARCH_VIEW.INITIAL_TITLE')}
                    description="Search across Xtream, M3U, and Stalker catalogs with diacritic-tolerant matching."
                />
            ) : results.length === 0 ? (
                <StateView
                    kind="empty"
                    icon={<Search className="w-5 h-5" />}
                    title={t('PORTALS.SEARCH_VIEW.NO_RESULTS_FOR', { term: query })}
                    description={t('CHANNELS.TRY_DIFFERENT_SEARCH')}
                />
            ) : (
                <div className="flex flex-col gap-3 flex-1">
                    <div className="flex items-center justify-between text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        <span>
                            {t('PORTALS.SEARCH_VIEW.RESULTS_FOUND', {
                                count: results.length,
                            })}
                            {foldedQuery ? ` · "${foldedQuery}"` : ''}
                        </span>
                        <div className="flex items-center gap-2">
                            <Button
                                size="sm"
                                variant="secondary"
                                disabled={page === 0}
                                leftIcon={<ChevronLeft className="w-3.5 h-3.5" />}
                                onClick={() => setPage((p) => Math.max(0, p - 1))}
                            >
                                Previous
                            </Button>
                            <span className="sv-mono">Page {page + 1}</span>
                            <Button
                                size="sm"
                                variant="secondary"
                                disabled={results.length < PAGE_SIZE}
                                rightIcon={<ChevronRight className="w-3.5 h-3.5" />}
                                onClick={() => setPage((p) => p + 1)}
                            >
                                Next
                            </Button>
                        </div>
                    </div>

                    <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-2.5">
                        {results.map((item) => {
                            const key = `${item.playlistId}:${item.id}`;
                            return (
                                <SearchResultCard
                                    key={key}
                                    item={item}
                                    isFavorite={Boolean(favoritedKeys[key])}
                                    onPlay={(target) => void handlePlay(target)}
                                    onToggleFavorite={(target) =>
                                        void handleToggleFavorite(target)
                                    }
                                />
                            );
                        })}
                    </div>
                </div>
            )}
        </section>
    );
}
