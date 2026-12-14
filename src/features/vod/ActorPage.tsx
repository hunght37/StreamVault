import { ArrowLeft, User } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, CoverGridCard, StateView } from '../../components/ui';
import { globalSearch, tmdbPerson } from '../../ipc/tauriBridge';
import { useSettingsStore } from '../../state';
import type { GlobalSearchResult } from '../../types';
import { tmdbImageUrl } from './vodHelpers';

export interface ActorPageProps {
    personId: number;
    onBack?: () => void;
    onSelectLocalMatch?: (match: GlobalSearchResult) => void;
}

interface CreditEntry {
    id: number;
    title: string;
    mediaType: 'movie' | 'tv';
    character?: string;
    year?: string;
    posterPath?: string;
}

export function ActorPage({
    personId,
    onBack,
    onSelectLocalMatch,
}: ActorPageProps) {
    const { t } = useTranslation();
    const settings = useSettingsStore((s) => s.settings);

    const [person, setPerson] = useState<Record<string, unknown> | null>(null);
    const [localMatches, setLocalMatches] = useState<
        Record<string, GlobalSearchResult>
    >({});
    const [loading, setLoading] = useState(true);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        let cancelled = false;
        setLoading(true);
        setError(null);
        void tmdbPerson({ personId, language: settings.language })
            .then((data) => {
                if (!cancelled) {
                    setPerson(data);
                    setLoading(false);
                }
            })
            .catch((err) => {
                if (!cancelled) {
                    setError(err instanceof Error ? err.message : String(err));
                    setLoading(false);
                }
            });
        return () => {
            cancelled = true;
        };
    }, [personId, settings.language]);

    const credits: CreditEntry[] = useMemo(() => {
        const combined = person?.combined_credits as
            | { cast?: Array<Record<string, unknown>> }
            | undefined;
        if (!Array.isArray(combined?.cast)) return [];
        const seen = new Set<string>();
        const list: CreditEntry[] = [];
        for (const item of combined.cast) {
            const mediaType = item.media_type === 'tv' ? 'tv' : 'movie';
            const id = Number(item.id ?? 0);
            const title = String(item.title ?? item.name ?? '').trim();
            if (!id || !title) continue;
            const key = `${mediaType}:${id}`;
            if (seen.has(key)) continue;
            seen.add(key);
            const dateStr = String(
                item.release_date ?? item.first_air_date ?? ''
            );
            list.push({
                id,
                title,
                mediaType,
                character:
                    typeof item.character === 'string' ? item.character : undefined,
                year: dateStr ? dateStr.slice(0, 4) : undefined,
                posterPath: tmdbImageUrl(
                    typeof item.poster_path === 'string'
                        ? item.poster_path
                        : undefined,
                    'w342'
                ),
            });
        }
        return list.slice(0, 30);
    }, [person]);

    useEffect(() => {
        if (credits.length === 0) return;
        let cancelled = false;
        const matchLocal = async () => {
            const entries = await Promise.all(
                credits.slice(0, 12).map(async (c) => {
                    try {
                        const hits = await globalSearch({
                            searchTerm: c.title,
                            types: [c.mediaType === 'tv' ? 'series' : 'movie'],
                            limit: 1,
                        });
                        return hits[0] ? ([c.title.toLowerCase(), hits[0]] as const) : null;
                    } catch {
                        return null;
                    }
                })
            );
            if (!cancelled) {
                const map: Record<string, GlobalSearchResult> = {};
                for (const entry of entries) {
                    if (entry) map[entry[0]] = entry[1];
                }
                setLocalMatches(map);
            }
        };
        void matchLocal();
        return () => {
            cancelled = true;
        };
    }, [credits]);

    if (loading) {
        return <StateView kind="loading" title={t('LOADING')} />;
    }

    if (error || !person) {
        return (
            <StateView
                kind="error"
                icon={<User className="w-6 h-6" />}
                title={t('RETRY')}
                description={error ?? undefined}
            />
        );
    }

    const name = String(person.name ?? '');
    const biography = typeof person.biography === 'string' ? person.biography : '';
    const profileUrl = tmdbImageUrl(
        typeof person.profile_path === 'string' ? person.profile_path : undefined,
        'w342'
    );

    return (
        <div className="h-full overflow-y-auto bg-[var(--app-content-bg)] text-[var(--app-heading-color)] p-6">
            <div className="max-w-5xl mx-auto">
                {onBack ? (
                    <Button
                        variant="ghost"
                        size="sm"
                        leftIcon={<ArrowLeft className="w-4 h-4" />}
                        onClick={onBack}
                        className="mb-4"
                    >
                        {t('BACK')}
                    </Button>
                ) : null}

                <div className="flex flex-col sm:flex-row gap-6 items-start pb-6 border-b border-[var(--app-separator)]">
                    <div className="w-36 aspect-[2/3] rounded-[var(--app-radius-xl)] overflow-hidden bg-[var(--app-widget-bg)] shrink-0">
                        {profileUrl ? (
                            <img
                                src={profileUrl}
                                alt={name}
                                className="w-full h-full object-cover"
                            />
                        ) : (
                            <div className="w-full h-full flex items-center justify-center text-[var(--app-muted-color)]">
                                <User className="w-10 h-10" />
                            </div>
                        )}
                    </div>
                    <div className="min-w-0 flex-1">
                        <h1 className="m-0 text-[length:var(--app-text-display-sm)] font-bold">
                            {name}
                        </h1>
                        <div className="mt-1.5 flex flex-wrap gap-3 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                            {typeof person.known_for_department === 'string' ? (
                                <span>{person.known_for_department}</span>
                            ) : null}
                            {typeof person.birthday === 'string' ? (
                                <span>{person.birthday}</span>
                            ) : null}
                            {typeof person.place_of_birth === 'string' ? (
                                <span>{person.place_of_birth}</span>
                            ) : null}
                        </div>
                        {biography ? (
                            <p className="mt-3 text-[length:var(--app-text-sm)] text-[var(--app-body-color)] leading-relaxed">
                                {biography}
                            </p>
                        ) : null}
                    </div>
                </div>

                {credits.length > 0 ? (
                    <div className="mt-6">
                        <h2 className="m-0 mb-3 text-[length:var(--app-text-lg)] font-semibold">
                            Credits
                        </h2>
                        <div className="grid grid-cols-[repeat(auto-fill,minmax(148px,1fr))] gap-3.5">
                            {credits.map((c) => {
                                const match = localMatches[c.title.toLowerCase()];
                                return (
                                    <CoverGridCard
                                        key={`${c.mediaType}-${c.id}`}
                                        title={c.title}
                                        subtitle={[c.year, c.character]
                                            .filter(Boolean)
                                            .join(' · ')}
                                        posterUrl={c.posterPath}
                                        coverSize={settings.coverSize}
                                        showTitle={settings.showCoverTitles}
                                        topRightBadge={
                                            match ? (
                                                <span className="px-1.5 py-0.5 rounded-[var(--app-radius-xs)] bg-[var(--app-selection-color)] text-[var(--app-selection-on-color)] text-[length:var(--app-text-2xs)] font-semibold">
                                                    In Library
                                                </span>
                                            ) : undefined
                                        }
                                        onClick={() => {
                                            if (match) {
                                                onSelectLocalMatch?.(match);
                                            }
                                        }}
                                    />
                                );
                            })}
                        </div>
                    </div>
                ) : null}
            </div>
        </div>
    );
}
