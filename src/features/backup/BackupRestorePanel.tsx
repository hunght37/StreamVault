import { Download, Upload } from 'lucide-react';
import { useRef, useState, type ChangeEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { exportBackupJson, importBackupJson } from '../../ipc/tauriBridge';
import { useSourcesStore, useToastStore } from '../../state';
import type { BackupImportSummary, BackupManifest } from '../../types';

export interface BackupRestorePanelProps {
    onImported?: (summary: BackupImportSummary) => void;
    onExported?: (manifest: BackupManifest) => void;
}

function triggerJsonDownload(filename: string, payload: string): void {
    if (typeof document === 'undefined' || typeof URL.createObjectURL !== 'function') {
        return;
    }
    const blob = new Blob([payload], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
}

export function BackupRestorePanel({
    onImported,
    onExported,
}: BackupRestorePanelProps) {
    const { t } = useTranslation();
    const loadPlaylists = useSourcesStore((s) => s.loadPlaylists);
    const pushToast = useToastStore((s) => s.pushToast);

    const fileInputRef = useRef<HTMLInputElement>(null);
    const [includeSecrets, setIncludeSecrets] = useState(false);
    const [busyExport, setBusyExport] = useState(false);
    const [busyImport, setBusyImport] = useState(false);
    const [lastSummary, setLastSummary] = useState<BackupImportSummary | null>(null);
    const [errorText, setErrorText] = useState<string | null>(null);

    const handleExport = async () => {
        setBusyExport(true);
        setErrorText(null);
        try {
            const manifest = await exportBackupJson(includeSecrets);
            const dateTag = new Date().toISOString().slice(0, 10);
            triggerJsonDownload(
                `streamvault-backup-${dateTag}.json`,
                JSON.stringify(manifest, null, 2)
            );
            pushToast({ message: t('SETTINGS.BACKUP_EXPORTED'), variant: 'success' });
            onExported?.(manifest);
        } catch (err) {
            const msg =
                err instanceof Error ? err.message : t('SETTINGS.BACKUP_EXPORT_FAILED');
            setErrorText(msg);
            pushToast({ message: msg, variant: 'danger' });
        } finally {
            setBusyExport(false);
        }
    };

    const importManifest = async (rawText: string) => {
        setBusyImport(true);
        setErrorText(null);
        try {
            const parsed = JSON.parse(rawText) as BackupManifest;
            if (
                !parsed ||
                parsed.kind !== 'streamvault-playlist-backup' ||
                !Array.isArray(parsed.playlists)
            ) {
                throw new Error(t('SETTINGS.BACKUP_IMPORT_FAILED'));
            }
            const summary = await importBackupJson(parsed);
            setLastSummary(summary);
            await loadPlaylists();
            pushToast({
                message: t('SETTINGS.BACKUP_IMPORT_SUMMARY', {
                    imported: summary.importedPlaylists,
                    skipped: summary.skippedPlaylists,
                }),
                variant: 'success',
            });
            onImported?.(summary);
        } catch (err) {
            const msg =
                err instanceof Error ? err.message : t('SETTINGS.BACKUP_IMPORT_FAILED');
            setErrorText(msg);
            pushToast({ message: msg, variant: 'danger' });
        } finally {
            setBusyImport(false);
        }
    };

    const handleFileSelected = async (event: ChangeEvent<HTMLInputElement>) => {
        const file = event.target.files?.[0];
        event.target.value = '';
        if (!file) {
            return;
        }
        const text = await file.text();
        await importManifest(text);
    };

    return (
        <section
            aria-label={t('SETTINGS.IMPORT_EXPORT_DATA')}
            className="rounded-[var(--app-radius-2xl)] border border-[var(--app-line-subtle)] bg-[var(--app-widget-bg)] p-4 flex flex-col gap-3"
        >
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                    <h3 className="m-0 text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)]">
                        {t('SETTINGS.IMPORT_EXPORT_DATA')}
                    </h3>
                    <p className="mt-1 mb-0 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        {t('SETTINGS.IMPORT_EXPORT_DATA_DESCRIPTION')}
                    </p>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                    <Button
                        variant="secondary"
                        size="sm"
                        loading={busyExport}
                        leftIcon={<Download className="w-3.5 h-3.5" />}
                        onClick={() => void handleExport()}
                    >
                        {t('SETTINGS.EXPORT_DATA')}
                    </Button>
                    <Button
                        variant="primary"
                        size="sm"
                        loading={busyImport}
                        leftIcon={<Upload className="w-3.5 h-3.5" />}
                        onClick={() => fileInputRef.current?.click()}
                    >
                        {t('SETTINGS.IMPORT_DATA')}
                    </Button>
                    <input
                        ref={fileInputRef}
                        type="file"
                        accept=".json,application/json"
                        aria-label={t('SETTINGS.IMPORT_DATA')}
                        onChange={(e) => void handleFileSelected(e)}
                        className="hidden"
                    />
                </div>
            </div>

            <label className="inline-flex items-center gap-2 text-[length:var(--app-text-xs)] text-[var(--app-body-color)] cursor-pointer self-start">
                <input
                    type="checkbox"
                    checked={includeSecrets}
                    onChange={(e) => setIncludeSecrets(e.target.checked)}
                    className="w-4 h-4 accent-[var(--app-selection-color)]"
                />
                <span>
                    {t('HOME.PLAYLISTS.INFO_DIALOG.PASSWORD')} /{' '}
                    {t('HOME.PLAYLISTS.INFO_DIALOG.MAC_ADDRESS')}
                </span>
            </label>

            {lastSummary ? (
                <div
                    role="status"
                    className="text-[length:var(--app-text-xs)] text-[var(--app-status-ok)] bg-[var(--app-hover-overlay)] rounded-[var(--app-radius-md)] px-3 py-2"
                >
                    {t('SETTINGS.BACKUP_IMPORT_SUMMARY', {
                        imported: lastSummary.importedPlaylists,
                        skipped: lastSummary.skippedPlaylists,
                    })}
                </div>
            ) : null}

            {errorText ? (
                <div
                    role="alert"
                    className="text-[length:var(--app-text-xs)] text-[var(--app-danger-text)] bg-[var(--app-danger-surface)] rounded-[var(--app-radius-md)] px-3 py-2"
                >
                    {errorText}
                </div>
            ) : null}
        </section>
    );
}
