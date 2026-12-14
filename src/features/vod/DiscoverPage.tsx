import { Compass } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
    CoverGridCard,
    SegmentedControl,
    StateView,
} from '../../components/ui';
import {
    globalSearch,
    listFavorites,
    tmdbRecommendations,
    tmdbTrending,
} from '../../ipc/tauriBridge';
import { useNavigationStore, useSettingsStore } from '../../state';
import type { GlobalSearchResult, TmdbMediaType } from '../../types';
import { tmdbImageUrl } from './vodHelpers';

export interface DiscoverPageProps {
    seedTmdbId?: number;
    onSelectMatch?: (match: GlobalSearchResult) => void;
}

interface TmdbDiscoverEntry {
    id: number;
    title: string;
    year?: string;
    posterUrl?: string;
    rating?: string;
    localMatch?: GlobalSearchResult;
}

function normalizeTmdbItems(
    rows: Array<Record<string, unknown>>
): TmdbDiscoverEntry[] {
    return rows.map((row) => {
        const title = String(row.title ?? row.name ?? '').trim();
        const dateStr = String(row.release_date ?? row.first_air_date ?? '');
        const vote = Number(row.vote_average ?? 0);
        return {
            id: Number(row.id ?? 0),
            title,
            year: dateStr ? dateStr.slice(0, 4) : undefined,
            posterUrl: tmdbImageUrl(
                typeof row.poster_path === 'string' ? row.poster_path : undefined,
                'w342'
            ),
            rating: vote > 0 ? vote.toFixed(1) : undefined,
        };
    });
}

async function attachLocalMatches(
    entries: TmdbDiscoverEntry[],
    mediaType: TmdbMediaType
): Promise<TmdbDiscoverEntry[]> {
    const searchType = mediaType === 'tv' ? 'series' : 'movie';
    return Promise.all(
        entries.slice(0, 20).map(async (entry) => {
            if (!entry.title) return entry;
            try {
                const hits = await globalSearch({
                    searchTerm: entry.title,
                    types: [searchType],
                    limit: 1,
                });
                return { ...entry, localMatch: hits[0] };
            } catch {
                return entry;
            }
        })
    );
}

export function DiscoverPage({
    seedTmdbId,
    onSelectMatch,
}: DiscoverPageProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);
    const navigate = useNavigationStore((s) => s.navigate);

    const [mediaType, setMediaType] = useState<TmdbMediaType>('movie');
    const [trending, setTrending] = useState<TmdbDiscoverEntry[]>([]);
    const [recommendations, setRecommendations] = useState<TmdbDiscoverEntry[]>([]);
    const [loading, setLoading] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const loadDiscover = useCallback(async () => {
        if (!settings.tmdb.enabled) {
            return;
        }
        setLoading(true);
        setError(null);
        try {
            const rawTrending = await tmdbTrending({
                mediaType,
                language: settings.language,
            });
            const normalizedTrending = await attachLocalMatches(
                normalizeTmdbItems(rawTrending),
                mediaType
            );
            setTrending(normalizedTrending);

            let effectiveSeed = seedTmdbId;
            if (!effectiveSeed) {
                const favs = await listFavorites({
                    contentType: mediaType === 'tv' ? 'series' : 'movie',
                    limit: 10,
                }).catch(() => []);
                effectiveSeed = favs.find((f) => f.tmdbId && f.tmdbId > 0)?.tmdbId;
            }
            if (!effectiveSeed && normalizedTrending[0]?.id) {
                effectiveSeed = normalizedTrending[0].id;
            }

            if (effectiveSeed) {
                const rawRecs = await tmdbRecommendations({
                    mediaType,
                    tmdbId: effectiveSeed,
                    language: settings.language,
                });
                const normalizedRecs = await attachLocalMatches(
                    normalizeTmdbItems(rawRecs),
                    mediaType
                );
                setRecommendations(normalizedRecs);
            } else {
                setRecommendations([]);
            }
        } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
        } finally {
            setLoading(false);
        }
    }, [mediaType, seedTmdbId, settings.tmdb.enabled, settings.language]);

    useEffect(() => {
        void loadDiscover();
    }, [loadDiscover]);

    if (!settings.tmdb.enabled) {
        return (
            <StateView
                kind="empty"
                icon={<Compass className="w-6 h-6" />}
                title={t('SETTINGS.TMDB')}
                description={t('SETTINGS.TMDB_DESCRIPTION')}
                primaryAction={{
                    label: t('WORKSPACE.SHELL.RAIL_SETTINGS'),
                    onClick: () => navigate('settings', 'tmdb'),
                }}
            />
        );
    }

    return (
        <div className="h-full overflow-y-auto bg-[var(--app-content-bg)] text-[var(--app-heading-color)] p-6 space-y-8">
            <div className="flex flex-wrap items-center justify-between gap-3">
                <h1 className="m-0 text-[length:var(--app-text-2xl)] font-bold">
                    {t('WORKSPACE.SHELL.RAIL_DISCOVER')}
                </h1>
                <SegmentedControl<TmdbMediaType>
                    ariaLabel="Media type"
                    value={mediaType}
                    onChange={setMediaType}
                    options={[
                        { value: 'movie', label: t('PORTALS.MOVIES') },
                        { value: 'tv', label: t('PORTALS.SERIES') },
                    ]}
                />
            </div>

            {loading ? (
                <StateView kind="loading" title={t('LOADING')} />
            ) : error ? (
                <StateView
                    kind="error"
                    title={t('RETRY')}
                    description={error}
                    primaryAction={{
                        label: t('RETRY'),
                        onClick: () => void loadDiscover(),
                    }}
                />
            ) : (
                <>
                    <section>
                        <h2 className="m-0 mb-3 text-[length:var(--app-text-lg)] font-semibold">
                            {t('WORKSPACE.DASHBOARD.TMDB_TRENDING')}
                        </h2>
                        <div className="grid grid-cols-[repeat(auto-fill,minmax(156px,1fr))] gap-3.5">
                            {trending.map((entry) => (
                                <CoverGridCard
                                    key={`tr-${entry.id}`}
                                    title={entry.title}
                                    subtitle={[entry.year, entry.rating ? `★ ${entry.rating}` : null]
                                        .filter(Boolean)
                                        .join(' · ')}
                                    posterUrl={entry.posterUrl}
                                    coverSize={settings.coverSize}
                                    showTitle={settings.showCoverTitles}
                                    topRightBadge={
                                        entry.localMatch ? (
                                            <span className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] bg-[var(--app-selection-color)] text-[var(--app-selection-on-color)] text-[length:var(--app-text-2xs)] font-semibold">
                                                In Library
                                            </span>
                                        ) : undefined
                                    }
                                    onClick={() => {
                                        if (entry.localMatch) {
                                            onSelectMatch?.(entry.localMatch);
                                        }
                                    }}
                                />
                            ))}
                        </div>
                    </section>

                    {recommendations.length > 0 ? (
                        <section>
                            <h2 className="m-0 mb-3 text-[length:var(--app-text-lg)] font-semibold">
                                {t('WORKSPACE.DASHBOARD.TMDB_RECOMMENDED')}
                            </h2>
                            <div className="grid grid-cols-[repeat(auto-fill,minmax(156px,1fr))] gap-3.5">
                                {recommendations.map((entry) => (
                                    <CoverGridCard
                                        key={`rec-${entry.id}`}
                                        title={entry.title}
                                        subtitle={[entry.year, entry.rating ? `★ ${entry.rating}` : null]
                                            .filter(Boolean)
                                            .join(' · ')}
                                        posterUrl={entry.posterUrl}
                                        coverSize={settings.coverSize}
                                        showTitle={settings.showCoverTitles}
                                        topRightBadge={
                                            entry.localMatch ? (
                                                <span className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] bg-[var(--app-selection-color)] text-[var(--app-selection-on-color)] text-[length:var(--app-text-2xs)] font-semibold">
                                                    In Library
                                                </span>
                                            ) : undefined
                                        }
                                        onClick={() => {
                                            if (entry.localMatch) {
                                                onSelectMatch?.(entry.localMatch);
                                            }
                                        }}
                                    />
                                ))}
                            </div>
                        </section>
                    ) : null}
                </>
            )}
        </div>
    );
}
