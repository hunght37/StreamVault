import { KeyRound, Lock } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../../components/ui';
import { setParentalPin } from '../../../ipc/tauriBridge';
import { useParentalStore, useToastStore } from '../../../state';
import { isValidParentalPin } from '../../../utils';
import type { SettingsSectionProps } from './GeneralSection';
import { SectionHeader, SettingsRow, ToggleRow } from './SettingsField';

const RELOCK_OPTIONS = [0, 5, 15, 30, 60] as const;

export function ParentalSection({ draft, onChange }: SettingsSectionProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const status = useParentalStore((s) => s.status);
    const refreshStatus = useParentalStore((s) => s.refreshStatus);
    const lockNow = useParentalStore((s) => s.lockNow);

    const [currentPin, setCurrentPin] = useState('');
    const [newPin, setNewPin] = useState('');
    const [confirmPin, setConfirmPin] = useState('');
    const [pinError, setPinError] = useState<string | null>(null);
    const [savingPin, setSavingPin] = useState(false);

    useEffect(() => {
        void refreshStatus();
    }, [refreshStatus]);

    const handleSavePin = async (e: React.FormEvent) => {
        e.preventDefault();
        setPinError(null);
        if (!isValidParentalPin(newPin)) {
            setPinError('PIN must be 4 to 8 digits.');
            return;
        }
        if (newPin !== confirmPin) {
            setPinError(t('PARENTAL_LOCK.PIN_DIALOG.MISMATCH'));
            return;
        }
        setSavingPin(true);
        try {
            await setParentalPin(newPin, status.hasPin ? currentPin : undefined);
            await refreshStatus();
            setCurrentPin('');
            setNewPin('');
            setConfirmPin('');
            pushToast({ message: 'Parental PIN updated.', variant: 'success' });
        } catch (err) {
            setPinError(err instanceof Error ? err.message : String(err));
        } finally {
            setSavingPin(false);
        }
    };

    const handleLockNow = async () => {
        try {
            await lockNow();
            pushToast({
                message: t('SETTINGS.PARENTAL_LOCK.STATUS_LOCKED'),
                variant: 'info',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        }
    };

    return (
        <div className="flex flex-col gap-5">
            <SectionHeader
                title={t('SETTINGS.PARENTAL_LOCK.TITLE')}
                subtitle={t('SETTINGS.PARENTAL_LOCK.DESCRIPTION')}
            />

            <ToggleRow
                label={t('SETTINGS.PARENTAL_LOCK.ENABLE')}
                checked={draft.parentalLockEnabled}
                onChange={(parentalLockEnabled) => onChange({ parentalLockEnabled })}
            />

            <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] p-3.5 flex flex-wrap items-center justify-between gap-3">
                <div className="text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]">
                    {status.active
                        ? t('SETTINGS.PARENTAL_LOCK.STATUS_LOCKED')
                        : t('SETTINGS.PARENTAL_LOCK.STATUS_UNLOCKED')}
                </div>
                <Button
                    size="sm"
                    variant="secondary"
                    leftIcon={<Lock className="w-3.5 h-3.5" />}
                    disabled={!status.hasPin}
                    onClick={() => void handleLockNow()}
                >
                    {t('SETTINGS.PARENTAL_LOCK.LOCK_NOW')}
                </Button>
            </div>

            <SettingsRow label={t('SETTINGS.PARENTAL_LOCK.RELOCK')}>
                <select
                    aria-label={t('SETTINGS.PARENTAL_LOCK.RELOCK')}
                    value={draft.parentalLockRelockMinutes}
                    onChange={(e) =>
                        onChange({
                            parentalLockRelockMinutes: Number.parseInt(e.target.value, 10),
                        })
                    }
                    className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                >
                    {RELOCK_OPTIONS.map((mins) => (
                        <option key={mins} value={mins}>
                            {mins === 0
                                ? t('SETTINGS.PARENTAL_LOCK.RELOCK_NEVER')
                                : t('SETTINGS.PARENTAL_LOCK.RELOCK_MINUTES', {
                                      minutes: mins,
                                  })}
                        </option>
                    ))}
                </select>
            </SettingsRow>

            <SettingsRow label={t('SETTINGS.AGE_RATING_COUNTRY_LABEL')}>
                <input
                    type="text"
                    maxLength={4}
                    aria-label={t('SETTINGS.AGE_RATING_COUNTRY_LABEL')}
                    value={draft.ageRatingCountry ?? ''}
                    placeholder="US"
                    onChange={(e) =>
                        onChange({ ageRatingCountry: e.target.value.toUpperCase() })
                    }
                    className="w-24 h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                />
            </SettingsRow>

            <form
                onSubmit={(e) => void handleSavePin(e)}
                className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] p-4 flex flex-col gap-3"
            >
                <div className="flex items-center gap-2 text-[length:var(--app-text-md)] font-semibold text-[var(--app-heading-color)]">
                    <KeyRound className="w-4 h-4" aria-hidden="true" />
                    <span>{t('SETTINGS.PARENTAL_LOCK.CHANGE_PIN')}</span>
                </div>

                <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                    {status.hasPin ? (
                        <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                            <span>Current PIN</span>
                            <input
                                type="password"
                                inputMode="numeric"
                                value={currentPin}
                                onChange={(e) => setCurrentPin(e.target.value)}
                                className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                            />
                        </label>
                    ) : null}

                    <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        <span>{t('PARENTAL_LOCK.PIN_DIALOG.PIN_LABEL')}</span>
                        <input
                            type="password"
                            inputMode="numeric"
                            value={newPin}
                            onChange={(e) => setNewPin(e.target.value)}
                            placeholder="4–8 digits"
                            className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                        />
                    </label>

                    <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        <span>{t('PARENTAL_LOCK.PIN_DIALOG.CONFIRM_LABEL')}</span>
                        <input
                            type="password"
                            inputMode="numeric"
                            value={confirmPin}
                            onChange={(e) => setConfirmPin(e.target.value)}
                            placeholder="Repeat PIN"
                            className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-widget-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                        />
                    </label>
                </div>

                {pinError ? (
                    <div className="text-[length:var(--app-text-xs)] text-[var(--app-danger-text)]">
                        {pinError}
                    </div>
                ) : null}

                <div className="flex justify-end">
                    <Button type="submit" size="sm" variant="primary" loading={savingPin}>
                        {t('PARENTAL_LOCK.PIN_DIALOG.SAVE')}
                    </Button>
                </div>
            </form>
        </div>
    );
}
