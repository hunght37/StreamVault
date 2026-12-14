import { Play, Sparkles } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { useArtworkUrl } from './useArtworkUrl';

export interface HeroBannerItem {
    title: string;
    subtitle?: string;
    description?: string;
    backdropUrl?: string;
    posterUrl?: string;
    badge?: string;
    onPlay: () => void;
    onSecondaryAction?: () => void;
    secondaryLabel?: string;
}

export interface HeroBannerProps {
    item: HeroBannerItem | null;
}

export function HeroBanner({ item }: HeroBannerProps) {
    const { t } = useTranslation();
    const resolvedArtwork = useArtworkUrl(item?.backdropUrl ?? item?.posterUrl);

    if (!item) {
        return (
            <section
                data-rail="hero"
                className="relative overflow-hidden rounded-[var(--app-radius-3xl)] border border-[var(--app-line-subtle)] bg-[var(--app-widget-bg)] px-6 py-7"
            >
                <div className="max-w-2xl">
                    <div className="inline-flex items-center gap-1.5 text-[length:var(--app-text-2xs)] font-semibold uppercase tracking-wider text-[var(--app-selection-text-color)]">
                        <Sparkles className="w-3.5 h-3.5" aria-hidden="true" />
                        <span>{t('HOME.TITLE')}</span>
                    </div>
                    <h2 className="mt-2 mb-0 text-[length:var(--app-text-display-sm)] font-bold text-[var(--app-heading-color)]">
                        {t('HOME.PLAYLISTS.DASHBOARD_WELCOME_TAGLINE')}
                    </h2>
                    <p className="mt-2 mb-0 text-[length:var(--app-text-sm)] text-[var(--app-muted-color)] leading-relaxed">
                        {t('HOME.PLAYLISTS.DASHBOARD_WELCOME_DESCRIPTION')}
                    </p>
                </div>
            </section>
        );
    }

    return (
        <section
            data-rail="hero"
            className="relative overflow-hidden rounded-[var(--app-radius-3xl)] border border-[var(--app-line-subtle)] bg-[var(--app-widget-bg)] min-h-[220px] flex items-end"
        >
            {resolvedArtwork ? (
                <img
                    src={resolvedArtwork}
                    alt=""
                    className="absolute inset-0 w-full h-full object-cover opacity-35"
                />
            ) : null}
            <div
                aria-hidden="true"
                className="absolute inset-0 bg-gradient-to-r from-[var(--app-shell-bg)] via-[var(--app-shell-bg)]/80 to-transparent"
            />
            <div className="relative z-10 max-w-2xl p-6 flex flex-col gap-2">
                {item.badge ? (
                    <span className="self-start px-2 py-0.5 rounded-[var(--app-radius-xs)] text-[length:var(--app-text-2xs)] font-semibold bg-[var(--app-selection-surface)] text-[var(--app-selection-text-color)] border border-[var(--app-selection-border)]">
                        {item.badge}
                    </span>
                ) : null}
                <h2 className="m-0 text-[length:var(--app-text-display-sm)] font-bold text-[var(--app-heading-color)]">
                    {item.title}
                </h2>
                {item.subtitle ? (
                    <p className="m-0 text-[length:var(--app-text-sm)] font-medium text-[var(--app-body-color)]">
                        {item.subtitle}
                    </p>
                ) : null}
                {item.description ? (
                    <p className="m-0 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] line-clamp-2">
                        {item.description}
                    </p>
                ) : null}
                <div className="mt-2 flex items-center gap-2">
                    <Button
                        variant="primary"
                        size="sm"
                        leftIcon={<Play className="w-3.5 h-3.5" />}
                        onClick={item.onPlay}
                    >
                        {t('EMBEDDED_MPV.PLAYER.PLAY')}
                    </Button>
                    {item.onSecondaryAction && item.secondaryLabel ? (
                        <Button
                            variant="secondary"
                            size="sm"
                            onClick={item.onSecondaryAction}
                        >
                            {item.secondaryLabel}
                        </Button>
                    ) : null}
                </div>
            </div>
        </section>
    );
}
