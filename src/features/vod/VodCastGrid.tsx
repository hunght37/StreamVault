export interface TmdbCastItem {
    id: number;
    name: string;
    character?: string;
    profilePath?: string;
}

export interface VodCastGridProps {
    cast: TmdbCastItem[];
    onSelectActor?: (personId: number) => void;
}

export function VodCastGrid({ cast, onSelectActor }: VodCastGridProps) {
    if (cast.length === 0) {
        return null;
    }

    return (
        <section className="max-w-5xl mx-auto px-6 py-6">
            <h2 className="m-0 mb-3 text-[length:var(--app-text-lg)] font-semibold text-[var(--app-heading-color)]">
                Cast
            </h2>
            <div className="grid grid-cols-2 sm:grid-cols-4 md:grid-cols-5 gap-3">
                {cast.map((actor) => (
                    <button
                        key={actor.id}
                        type="button"
                        onClick={() => onSelectActor?.(actor.id)}
                        className="sv-no-drag flex items-center gap-2.5 p-2 rounded-[var(--app-radius-lg)] bg-[var(--app-widget-bg)] hover:bg-[var(--app-card-hover-bg)] text-left cursor-pointer transition-colors"
                    >
                        <div className="w-10 h-10 rounded-full overflow-hidden bg-[var(--app-content-bg)] shrink-0">
                            {actor.profilePath ? (
                                <img
                                    src={actor.profilePath}
                                    alt=""
                                    className="w-full h-full object-cover"
                                />
                            ) : null}
                        </div>
                        <div className="min-w-0">
                            <div className="text-[length:var(--app-text-xs)] font-semibold text-[var(--app-heading-color)] truncate">
                                {actor.name}
                            </div>
                            {actor.character ? (
                                <div className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)] truncate">
                                    {actor.character}
                                </div>
                            ) : null}
                        </div>
                    </button>
                ))}
            </div>
        </section>
    );
}
