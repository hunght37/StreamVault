import { Play, RefreshCw, Square } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../../components/ui';
import {
    remoteGetStatus,
    remoteStartServer,
    remoteStopServer,
} from '../../../ipc/tauriBridge';
import { useToastStore } from '../../../state';
import type { RemoteServerState } from '../../../types';
import type { SettingsSectionProps } from './GeneralSection';
import { SectionHeader, SettingsRow, ToggleRow } from './SettingsField';

export function RemoteControlSection({ draft, onChange }: SettingsSectionProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const [serverState, setServerState] = useState<RemoteServerState | null>(null);
    const [busy, setBusy] = useState(false);

    const refresh = useCallback(async () => {
        try {
            const status = await remoteGetStatus();
            setServerState(status);
        } catch {
            // Non-fatal in test/browser mode
        }
    }, []);

    useEffect(() => {
        void refresh();
    }, [refresh]);

    const handleStart = async () => {
        setBusy(true);
        try {
            const port = await remoteStartServer(draft.remoteControlPort);
            onChange({ remoteControl: true, remoteControlPort: port });
            await refresh();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusy(false);
        }
    };

    const handleStop = async () => {
        setBusy(true);
        try {
            await remoteStopServer();
            onChange({ remoteControl: false });
            await refresh();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setBusy(false);
        }
    };

    const isRunning = serverState?.running ?? false;
    const activePort = serverState?.port ?? draft.remoteControlPort;

    return (
        <div className="flex flex-col gap-5">
            <SectionHeader
                title={t('SETTINGS.REMOTE_CONTROL')}
                subtitle={t('SETTINGS.REMOTE_CONTROL_DESCRIPTION')}
            />

            <ToggleRow
                label={t('SETTINGS.REMOTE_CONTROL')}
                description={t('SETTINGS.REMOTE_CONTROL_DESCRIPTION')}
                checked={draft.remoteControl}
                onChange={(remoteControl) => onChange({ remoteControl })}
            />

            <SettingsRow label={t('SETTINGS.REMOTE_CONTROL_PORT')}>
                <input
                    type="number"
                    min={1024}
                    max={65535}
                    aria-label={t('SETTINGS.REMOTE_CONTROL_PORT')}
                    value={draft.remoteControlPort}
                    onChange={(e) => {
                        const next = Number.parseInt(e.target.value || '8765', 10);
                        if (Number.isFinite(next)) {
                            onChange({
                                remoteControlPort: Math.max(1024, Math.min(65535, next)),
                            });
                        }
                    }}
                    className="w-28 h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                />
            </SettingsRow>

            <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] p-4 flex flex-wrap items-center justify-between gap-3">
                <div>
                    <div className="text-[length:var(--app-text-sm)] font-semibold text-[var(--app-heading-color)]">
                        {isRunning ? 'Server running' : 'Server stopped'}
                    </div>
                    <div className="mt-0.5 sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        {t('SETTINGS.REMOTE_CONTROL_URL')}: http://&lt;lan-ip&gt;:{activePort}
                    </div>
                </div>

                <div className="flex items-center gap-2">
                    <Button
                        size="sm"
                        variant="ghost"
                        leftIcon={<RefreshCw className="w-3.5 h-3.5" />}
                        onClick={() => void refresh()}
                    >
                        {t('REFRESH')}
                    </Button>
                    {isRunning ? (
                        <Button
                            size="sm"
                            variant="danger"
                            loading={busy}
                            leftIcon={<Square className="w-3.5 h-3.5" />}
                            onClick={() => void handleStop()}
                        >
                            Stop
                        </Button>
                    ) : (
                        <Button
                            size="sm"
                            variant="primary"
                            loading={busy}
                            leftIcon={<Play className="w-3.5 h-3.5" />}
                            onClick={() => void handleStart()}
                        >
                            Start
                        </Button>
                    )}
                </div>
            </div>
        </div>
    );
}
