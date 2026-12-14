import {
    Download,
    ExternalLink,
    Lock,
    LockOpen,
    Radio,
    X,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { closeExternalPlayer } from '../../ipc/tauriBridge';
import {
    useDownloadsStore,
    useDvrStore,
    useNavigationStore,
    useParentalStore,
    usePlayerStore,
    useSettingsStore,
    useSourcesStore,
} from '../../state';

export function ContextPanel() {
    const { t } = useTranslation();
    const contextPanelOpen = useNavigationStore((s) => s.contextPanelOpen);
    const toggleContextPanel = useNavigationStore((s) => s.toggleContextPanel);
    const navigate = useNavigationStore((s) => s.navigate);

    const playlists = useSourcesStore((s) => s.playlists);
    const activePlaylistId = useSourcesStore((s) => s.activePlaylistId);
    const operationProgress = useSourcesStore((s) => s.operationProgress);

    const parentalStatus = useParentalStore((s) => s.status);
    const setPinDialogOpen = useParentalStore((s) => s.setPinDialogOpen);
    const lockNow = useParentalStore((s) => s.lockNow);

    const externalSession = usePlayerStore((s) => s.externalSession);
    const setExternalSession = usePlayerStore((s) => s.setExternalSession);
    const showExternalPlaybackBar = useSettingsStore(
        (s) => s.settings.showExternalPlaybackBar
    );

    const activeDownloadsCount = useDownloadsStore(
        (s) =>
            s.items.filter(
                (item) =>
                    item.status === 'downloading' || item.status === 'queued'
            ).length
    );
    const activeRecordingsCount = useDvrStore(
        (s) =>
            s.recordings.filter(
                (rec) => rec.status === 'recording' || rec.status === 'scheduled'
            ).length
    );

    if (!contextPanelOpen) {
        return null;
    }

    const activePlaylist = playlists.find((p) => p._id === activePlaylistId);
    const activeOps = Object.values(operationProgress);

    return (
        <aside
            aria-label={t('INFORMATION')}
            className="w-72 shrink-0 h-full flex flex-col bg-[var(--app-rail-bg)] border-l border-[var(--app-separator)] overflow-y-auto"
        >
            <div className="flex items-center justify-between px-4 py-3 border-b border-[var(--app-separator)]">
                <h2 className="m-0 text-[length:var(--app-text-sm)] font-semibold text-[var(--app-heading-color)]">
                    {t('INFORMATION')}
                </h2>
                <Button
                    variant="ghost"
                    size="icon"
                    aria-label={t('CLOSE')}
                    onClick={toggleContextPanel}
                >
                    <X className="w-3.5 h-3.5" />
                </Button>
            </div>

            <div className="flex-1 p-4 flex flex-col gap-4">
                <section className="p-3 rounded-[var(--app-radius-xl)] bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)]">
                    <div className="text-[length:var(--app-text-2xs)] font-semibold uppercase tracking-wider text-[var(--app-eyebrow-color)]">
                        {t('HOME.PLAYLISTS.MY_PLAYLISTS')}
                    </div>
                    {activePlaylist ? (
                        <div className="mt-1.5">
                            <div className="text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)] truncate">
                                {activePlaylist.title}
                            </div>
                            <div className="mt-0.5 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                                {t('HOME.PLAYLISTS.CHANNELS_COUNT', {
                                    count: activePlaylist.count,
                                })}
                            </div>
                        </div>
                    ) : (
                        <div className="mt-1.5 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                            {t('HOME.PLAYLISTS.SOURCES_WELCOME_BODY')}
                        </div>
                    )}
                </section>

                {parentalStatus.enabled ? (
                    <section className="p-3 rounded-[var(--app-radius-xl)] bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)]">
                        <div className="flex items-center gap-2 text-[length:var(--app-text-sm)] font-semibold text-[var(--app-heading-color)]">
                            {parentalStatus.unlocked ? (
                                <LockOpen className="w-4 h-4 text-[var(--app-status-success)]" />
                            ) : (
                                <Lock className="w-4 h-4 text-[var(--app-status-warning)]" />
                            )}
                            <span>{t('SETTINGS.PARENTAL_LOCK.TITLE')}</span>
                        </div>
                        <p className="mt-1 mb-2.5 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                            {parentalStatus.unlocked
                                ? t('SETTINGS.PARENTAL_LOCK.STATUS_UNLOCKED')
                                : t('SETTINGS.PARENTAL_LOCK.STATUS_LOCKED')}
                        </p>
                        <Button
                            variant="secondary"
                            size="sm"
                            onClick={() => {
                                if (parentalStatus.unlocked) {
                                    void lockNow().catch(() => {});
                                } else {
                                    setPinDialogOpen(true);
                                }
                            }}
                        >
                            {parentalStatus.unlocked
                                ? t('SETTINGS.PARENTAL_LOCK.LOCK_NOW')
                                : t('SETTINGS.PARENTAL_LOCK.UNLOCK')}
                        </Button>
                    </section>
                ) : null}

                {activeOps.length > 0 ? (
                    <section className="p-3 rounded-[var(--app-radius-xl)] bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)]">
                        <div className="text-[length:var(--app-text-2xs)] font-semibold uppercase tracking-wider text-[var(--app-eyebrow-color)]">
                            {t('LOADING')}
                        </div>
                        <div className="mt-2 flex flex-col gap-2">
                            {activeOps.map((op) => {
                                const pct =
                                    op.total && op.total > 0
                                        ? Math.min(
                                              100,
                                              Math.round(
                                                  (op.processed / op.total) *
                                                      100
                                              )
                                          )
                                        : null;
                                return (
                                    <div key={op.operationId}>
                                        <div className="flex justify-between text-[length:var(--app-text-xs)] text-[var(--app-body-color)]">
                                            <span className="truncate">
                                                {op.phase}
                                            </span>
                                            <span>
                                                {pct !== null
                                                    ? `${pct}%`
                                                    : op.processed}
                                            </span>
                                        </div>
                                        {pct !== null ? (
                                            <div className="mt-1 h-1.5 rounded-full bg-[var(--app-hover-overlay)] overflow-hidden">
                                                <div
                                                    className="h-full bg-[var(--app-progress-color)]"
                                                    style={{ width: `${pct}%` }}
                                                />
                                            </div>
                                        ) : null}
                                    </div>
                                );
                            })}
                        </div>
                    </section>
                ) : null}

                <section className="p-3 rounded-[var(--app-radius-xl)] bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)] flex flex-col gap-2">
                    <button
                        type="button"
                        onClick={() => navigate('downloads')}
                        className="flex items-center justify-between text-left text-[length:var(--app-text-xs)] text-[var(--app-body-color)] hover:text-[var(--app-heading-color)] cursor-pointer"
                    >
                        <span className="inline-flex items-center gap-2">
                            <Download className="w-3.5 h-3.5" />
                            {t('DOWNLOADS.TITLE')}
                        </span>
                        <span className="sv-mono font-semibold">
                            {activeDownloadsCount}
                        </span>
                    </button>
                    <button
                        type="button"
                        onClick={() => navigate('dvr')}
                        className="flex items-center justify-between text-left text-[length:var(--app-text-xs)] text-[var(--app-body-color)] hover:text-[var(--app-heading-color)] cursor-pointer"
                    >
                        <span className="inline-flex items-center gap-2">
                            <Radio className="w-3.5 h-3.5" />
                            {t('RECORDINGS.TITLE')}
                        </span>
                        <span className="sv-mono font-semibold">
                            {activeRecordingsCount}
                        </span>
                    </button>
                </section>

                {showExternalPlaybackBar && externalSession ? (
                    <section className="p-3 rounded-[var(--app-radius-xl)] bg-[var(--app-widget-bg)] border border-[var(--app-selection-border)]">
                        <div className="flex items-center gap-2 text-[length:var(--app-text-2xs)] font-semibold uppercase tracking-wider text-[var(--app-selection-text-color)]">
                            <ExternalLink className="w-3.5 h-3.5" />
                            <span>{t('REMOTE_CONTROL.NOW_PLAYING')}</span>
                        </div>
                        <div className="mt-1 text-[length:var(--app-text-sm)] font-medium text-[var(--app-heading-color)] truncate">
                            {externalSession.title}
                        </div>
                        <div className="mt-2 flex items-center justify-between gap-2">
                            <span className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                                {externalSession.player}.exe
                            </span>
                            <Button
                                variant="danger"
                                size="sm"
                                onClick={() => {
                                    void closeExternalPlayer(
                                        externalSession.sessionId
                                    ).finally(() => setExternalSession(null));
                                }}
                            >
                                {t('CLOSE')}
                            </Button>
                        </div>
                    </section>
                ) : null}
            </div>
        </aside>
    );
}
