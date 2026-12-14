import { Download, Upload } from 'lucide-react';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../../components/ui';
import { exportBackupJson, importBackupJson } from '../../../ipc/tauriBridge';
import { useSourcesStore, useToastStore } from '../../../state';
import type { BackupManifest } from '../../../types';
import { SectionHeader, ToggleRow } from './SettingsField';

export function BackupSection() {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);
    const loadPlaylists = useSourcesStore((s) => s.loadPlaylists);
    const fileInputRef = useRef<HTMLInputElement>(null);

    const [includeSecrets, setIncludeSecrets] = useState(false);
    const [exporting, setExporting] = useState(false);
    const [importing, setImporting] = useState(false);
    const [lastSummary, setLastSummary] = useState<string | null>(null);

    const handleExport = async () => {
        setExporting(true);
        try {
            const manifest = await exportBackupJson(includeSecrets);
            const blob = new Blob([JSON.stringify(manifest, null, 2)], {
                type: 'application/json',
            });
            const url = URL.createObjectURL(blob);
            const anchor = document.createElement('a');
            anchor.href = url;
            anchor.download = `streamvault-backup-${new Date()
                .toISOString()
                .slice(0, 10)}.json`;
            anchor.click();
            URL.revokeObjectURL(url);
            pushToast({
                message: t('SETTINGS.BACKUP_EXPORTED'),
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message:
                    err instanceof Error
                        ? err.message
                        : t('SETTINGS.BACKUP_EXPORT_FAILED'),
                variant: 'danger',
            });
        } finally {
            setExporting(false);
        }
    };

    const handleImportFile = async (file: File | undefined) => {
        if (!file) {
            return;
        }
        setImporting(true);
        try {
            const text = await file.text();
            const manifest = JSON.parse(text) as BackupManifest;
            const summary = await importBackupJson(manifest);
            const message = t('SETTINGS.BACKUP_IMPORT_SUMMARY', {
                imported: summary.importedPlaylists,
                skipped: summary.skippedPlaylists,
            });
            setLastSummary(message);
            await loadPlaylists();
            pushToast({ message, variant: 'success' });
        } catch (err) {
            pushToast({
                message:
                    err instanceof Error
                        ? err.message
                        : t('SETTINGS.BACKUP_IMPORT_FAILED'),
                variant: 'danger',
            });
        } finally {
            setImporting(false);
            if (fileInputRef.current) {
                fileInputRef.current.value = '';
            }
        }
    };

    return (
        <div className="flex flex-col gap-5">
            <SectionHeader
                title={t('SETTINGS.IMPORT_EXPORT_DATA')}
                subtitle={t('SETTINGS.IMPORT_EXPORT_DATA_DESCRIPTION')}
            />

            <ToggleRow
                label="Include portal passwords & secrets in export"
                description="Leave off when sharing backups; turn on only for personal encrypted storage."
                checked={includeSecrets}
                onChange={setIncludeSecrets}
            />

            <div className="flex flex-wrap items-center gap-3">
                <Button
                    variant="primary"
                    loading={exporting}
                    leftIcon={<Download className="w-4 h-4" />}
                    onClick={() => void handleExport()}
                >
                    {t('SETTINGS.EXPORT_DATA')}
                </Button>

                <input
                    ref={fileInputRef}
                    type="file"
                    accept="application/json,.json"
                    aria-label={t('SETTINGS.IMPORT_DATA')}
                    className="hidden"
                    onChange={(e) => void handleImportFile(e.target.files?.[0])}
                />
                <Button
                    variant="secondary"
                    loading={importing}
                    leftIcon={<Upload className="w-4 h-4" />}
                    onClick={() => fileInputRef.current?.click()}
                >
                    {t('SETTINGS.IMPORT_DATA')}
                </Button>
            </div>

            {lastSummary ? (
                <div className="rounded-[var(--app-radius-lg)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] px-3.5 py-2.5 text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]">
                    {lastSummary}
                </div>
            ) : null}
        </div>
    );
}
