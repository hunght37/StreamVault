import { RefreshCw, Trash2 } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../../components/ui';
import { getStorageUsage, resetAppData } from '../../../ipc/tauriBridge';
import {
    DEFAULT_SETTINGS,
    useSettingsStore,
    useSourcesStore,
    useToastStore,
} from '../../../state';
import type { Settings, StorageUsage } from '../../../types';
import { formatBytes } from '../../downloads/DownloadLibraryGrid';
import { SectionHeader } from './SettingsField';

export interface ResetSectionProps {
    onResetComplete: (defaults: Settings) => void;
}

export function ResetSection({ onResetComplete }: ResetSectionProps) {
    const { t } = useTranslation();
    const loadSettings = useSettingsStore((s) => s.loadSettings);
    const loadPlaylists = useSourcesStore((s) => s.loadPlaylists);
    const pushToast = useToastStore((s) => s.pushToast);

    const [usage, setUsage] = useState<StorageUsage | null>(null);
    const [loadingUsage, setLoadingUsage] = useState(false);
    const [confirmText, setConfirmText] = useState('');
    const [resetting, setResetting] = useState(false);

    const refreshUsage = useCallback(async () => {
        setLoadingUsage(true);
        try {
            const data = await getStorageUsage();
            setUsage(data);
        } catch {
            // Non-fatal
        } finally {
            setLoadingUsage(false);
        }
    }, []);

    useEffect(() => {
        void refreshUsage();
    }, [refreshUsage]);

    const handleReset = async () => {
        if (confirmText.trim().toUpperCase() !== 'RESET') {
            return;
        }
        setResetting(true);
        try {
            await resetAppData();
            await loadSettings();
            await loadPlaylists();
            await refreshUsage();
            onResetComplete({ ...DEFAULT_SETTINGS });
            setConfirmText('');
            pushToast({ message: 'All application data cleared.', variant: 'success' });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setResetting(false);
        }
    };

    return (
        <div className="flex flex-col gap-5">
            <SectionHeader
                title={t('SETTINGS.RESET')}
                subtitle={t('SETTINGS.RESET_DESCRIPTION')}
            />

            <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] p-4 flex flex-col gap-3">
                <div className="flex items-center justify-between gap-2">
                    <div>
                        <div className="text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)]">
                            Storage breakdown
                        </div>
                        <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                            {t('SETTINGS.STORAGE.SUBTITLE')}
                        </div>
                    </div>
                    <Button
                        size="sm"
                        variant="secondary"
                        loading={loadingUsage}
                        leftIcon={<RefreshCw className="w-3.5 h-3.5" />}
                        onClick={() => void refreshUsage()}
                    >
                        {t('SETTINGS.STORAGE.RECALCULATE')}
                    </Button>
                </div>

                {usage ? (
                    <div className="flex flex-col gap-2">
                        <div className="flex flex-wrap items-center justify-between text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] sv-mono">
                            <span>Database: {formatBytes(usage.databaseBytes)}</span>
                            {typeof usage.freeDiskBytes === 'number' ? (
                                <span>
                                    {t('SETTINGS.STORAGE.FREE_ON_DISK', {
                                        size: formatBytes(usage.freeDiskBytes),
                                    })}
                                </span>
                            ) : null}
                        </div>

                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                            {usage.parts.map((part) => (
                                <div
                                    key={part.kind}
                                    className="px-3 py-2 rounded-[var(--app-radius-md)] bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)] flex items-center justify-between text-[length:var(--app-text-xs)]"
                                >
                                    <span className="capitalize text-[var(--app-heading-color)]">
                                        {part.kind.replace('-', ' ')}
                                    </span>
                                    <span className="sv-mono text-[var(--app-muted-color)]">
                                        {formatBytes(part.bytes)}
                                    </span>
                                </div>
                            ))}
                        </div>
                    </div>
                ) : null}
            </div>

            <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-danger-surface)] p-4 flex flex-col gap-3">
                <div className="text-[length:var(--app-text-md)] font-semibold text-[var(--app-danger-text)]">
                    {t('SETTINGS.REMOVE_ALL')}
                </div>
                <div className="text-[length:var(--app-text-xs)] text-[var(--app-heading-color)]">
                    Type <code className="sv-mono font-bold">RESET</code> below to confirm
                    deleting all sources, favorites, EPG data, downloads, recordings, and
                    settings.
                </div>
                <div className="flex flex-wrap items-center gap-2">
                    <input
                        type="text"
                        aria-label="Type RESET to confirm"
                        value={confirmText}
                        placeholder="RESET"
                        onChange={(e) => setConfirmText(e.target.value)}
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                    />
                    <Button
                        variant="danger"
                        loading={resetting}
                        disabled={confirmText.trim().toUpperCase() !== 'RESET'}
                        leftIcon={<Trash2 className="w-4 h-4" />}
                        onClick={() => void handleReset()}
                    >
                        {t('SETTINGS.REMOVE_ALL_BUTTON')}
                    </Button>
                </div>
            </div>
        </div>
    );
}
