import { Lock } from 'lucide-react';
import { useEffect, useRef, useState, type FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell } from '../../components/ui';
import { useParentalStore } from '../../state';
import { isValidParentalPin } from '../../utils';

export function ParentalLockModal() {
    const { t } = useTranslation();
    const open = useParentalStore((s) => s.pinDialogOpen);
    const setPinDialogOpen = useParentalStore((s) => s.setPinDialogOpen);
    const unlockWithPin = useParentalStore((s) => s.unlockWithPin);

    const [pin, setPin] = useState('');
    const [errorMessage, setErrorMessage] = useState<string | null>(null);
    const [submitting, setSubmitting] = useState(false);
    const inputRef = useRef<HTMLInputElement>(null);

    useEffect(() => {
        if (open) {
            setPin('');
            setErrorMessage(null);
            setSubmitting(false);
            window.setTimeout(() => inputRef.current?.focus(), 0);
        }
    }, [open]);

    const handleClose = () => {
        if (!submitting) {
            setPinDialogOpen(false);
        }
    };

    const handleSubmit = async (event: FormEvent) => {
        event.preventDefault();
        if (submitting) {
            return;
        }
        if (!isValidParentalPin(pin)) {
            setErrorMessage(t('PARENTAL_LOCK.PIN_DIALOG.WRONG_PIN'));
            return;
        }
        setSubmitting(true);
        setErrorMessage(null);
        try {
            const ok = await unlockWithPin(pin);
            if (!ok) {
                setErrorMessage(t('PARENTAL_LOCK.PIN_DIALOG.WRONG_PIN'));
                setPin('');
            }
        } catch {
            setErrorMessage(t('PARENTAL_LOCK.PIN_DIALOG.WRONG_PIN'));
        } finally {
            setSubmitting(false);
        }
    };

    return (
        <DialogShell
            open={open}
            onClose={handleClose}
            title={t('PARENTAL_LOCK.PIN_DIALOG.UNLOCK_TITLE')}
            subtitle={t('PARENTAL_LOCK.PIN_DIALOG.UNLOCK_DESCRIPTION')}
            size="sm"
            footer={
                <>
                    <Button
                        variant="secondary"
                        size="sm"
                        disabled={submitting}
                        onClick={handleClose}
                    >
                        {t('CANCEL')}
                    </Button>
                    <Button
                        type="submit"
                        form="sv-parental-unlock-form"
                        variant="primary"
                        size="sm"
                        loading={submitting}
                    >
                        {t('PARENTAL_LOCK.PIN_DIALOG.UNLOCK')}
                    </Button>
                </>
            }
        >
            <form
                id="sv-parental-unlock-form"
                onSubmit={(e) => void handleSubmit(e)}
                className="flex flex-col gap-3"
            >
                <label className="flex flex-col gap-1.5">
                    <span className="text-[length:var(--app-text-xs)] font-semibold text-[var(--app-heading-color)] inline-flex items-center gap-1.5">
                        <Lock className="w-3.5 h-3.5 text-[var(--app-muted-color)]" />
                        {t('PARENTAL_LOCK.PIN_DIALOG.PIN_LABEL')}
                    </span>
                    <input
                        ref={inputRef}
                        type="password"
                        inputMode="numeric"
                        autoComplete="off"
                        maxLength={8}
                        value={pin}
                        aria-label={t('PARENTAL_LOCK.PIN_DIALOG.PIN_LABEL')}
                        onChange={(e) => {
                            setPin(e.target.value.replace(/\D/g, ''));
                            if (errorMessage) {
                                setErrorMessage(null);
                            }
                        }}
                        className="h-10 px-3 rounded-[var(--app-radius-lg)] bg-[var(--app-search-bg)] border border-[var(--app-search-border)] text-[length:var(--app-text-md)] text-[var(--app-heading-color)] tracking-widest focus:outline-none focus:border-[var(--app-selection-border)]"
                    />
                </label>

                {errorMessage ? (
                    <div
                        role="alert"
                        className="px-3 py-2 rounded-[var(--app-radius-md)] bg-[var(--app-danger-surface)] text-[var(--app-danger-text)] text-[length:var(--app-text-xs)] font-medium"
                    >
                        {errorMessage}
                    </div>
                ) : null}
            </form>
        </DialogShell>
    );
}
