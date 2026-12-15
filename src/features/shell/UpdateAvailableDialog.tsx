import { ArrowRight, Download, RefreshCw } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell } from '../../components/ui';
import { useUpdaterStore } from '../../state';

function formatBytesProgress(
    downloaded: number,
    total: number | null
): number {
    if (!total || total <= 0) {
        return 0;
    }
    return Math.min(100, Math.round((downloaded / total) * 100));
}

export function UpdateAvailableDialog() {
    const { t } = useTranslation();
    const dialogOpen = useUpdaterStore((s) => s.dialogOpen);
    const setDialogOpen = useUpdaterStore((s) => s.setDialogOpen);
    const availableUpdate = useUpdaterStore((s) => s.availableUpdate);
    const status = useUpdaterStore((s) => s.status);
    const downloadedBytes = useUpdaterStore((s) => s.downloadedBytes);
    const totalBytes = useUpdaterStore((s) => s.totalBytes);
    const error = useUpdaterStore((s) => s.error);
    const installUpdate = useUpdaterStore((s) => s.installUpdate);

    if (!availableUpdate) {
        return null;
    }

    const busy = status === 'downloading' || status === 'installing';
    const percent = formatBytesProgress(downloadedBytes, totalBytes);

    return (
        <DialogShell
            open={dialogOpen}
            onClose={() => {
                if (!busy) {
                    setDialogOpen(false);
                }
            }}
            disableBackdropClose={busy}
            title={t('ABOUT.UPDATE_AVAILABLE', {
                version: availableUpdate.version,
            })}
            subtitle={t('ABOUT.UPDATES_SUBTITLE')}
            size="md"
            footer={
                <>
                    <Button
                        variant="ghost"
                        size="sm"
                        disabled={busy}
                        onClick={() => setDialogOpen(false)}
                    >
                        {t('ABOUT.LATER')}
                    </Button>
                    <Button
                        variant="primary"
                        size="sm"
                        disabled={busy}
                        leftIcon={
                            busy ? (
                                <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                            ) : (
                                <Download className="w-3.5 h-3.5" />
                            )
                        }
                        onClick={() => void installUpdate()}
                    >
                        {status === 'installing'
                            ? t('ABOUT.INSTALLING')
                            : status === 'downloading'
                              ? t('ABOUT.DOWNLOADING', { percent })
                              : t('ABOUT.DOWNLOAD_AND_INSTALL')}
                    </Button>
                </>
            }
        >
            <div className="flex flex-col gap-3">
                <div className="flex items-center gap-2 rounded-[var(--app-radius-lg)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] px-3 py-2 text-[length:var(--app-text-sm)]">
                    <span className="sv-mono text-[var(--app-muted-color)]">
                        {t('ABOUT.CURRENT_LABEL')}: v
                        {availableUpdate.currentVersion}
                    </span>
                    <ArrowRight
                        className="w-3.5 h-3.5 text-[var(--app-muted-color)]"
                        aria-hidden="true"
                    />
                    <span className="sv-mono font-semibold text-[var(--app-selection-text-color)]">
                        {t('ABOUT.NEW_VERSION_LABEL')}: v
                        {availableUpdate.version}
                    </span>
                </div>

                <div>
                    <div className="text-[length:var(--app-text-xs)] font-semibold uppercase tracking-wide text-[var(--app-muted-color)] mb-1">
                        {t('ABOUT.RELEASE_NOTES')}
                    </div>
                    <div className="max-h-48 overflow-y-auto whitespace-pre-wrap rounded-[var(--app-radius-lg)] border border-[var(--app-line)] bg-[var(--app-content-bg)] p-3 text-[length:var(--app-text-xs)] text-[var(--app-body-color)] leading-relaxed">
                        {availableUpdate.body?.trim() || t('ABOUT.NO_NOTES')}
                    </div>
                </div>

                {status === 'downloading' ? (
                    <div className="flex flex-col gap-1">
                        <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--app-line)]">
                            <div
                                className="h-full bg-[var(--app-selection-border)] transition-all"
                                style={{ width: `${percent}%` }}
                            />
                        </div>
                        <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                            {t('ABOUT.DOWNLOADING', { percent })}
                        </div>
                    </div>
                ) : null}

                {status === 'error' && error ? (
                    <div
                        role="alert"
                        className="rounded-[var(--app-radius-md)] border border-[var(--app-status-danger)] bg-[var(--app-content-bg)] px-3 py-2 text-[length:var(--app-text-xs)] text-[var(--app-status-danger)]"
                    >
                        {error}
                    </div>
                ) : null}
            </div>
        </DialogShell>
    );
}
