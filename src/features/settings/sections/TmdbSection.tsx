import { CheckCircle2, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../../components/ui';
import { tmdbClearCache, tmdbValidateKey } from '../../../ipc/tauriBridge';
import { useToastStore } from '../../../state';
import type { SettingsSectionProps } from './GeneralSection';
import { SectionHeader, ToggleRow } from './SettingsField';

export function TmdbSection({ draft, onChange }: SettingsSectionProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const [validating, setValidating] = useState(false);
    const [validationState, setValidationState] = useState<'idle' | 'valid' | 'invalid'>(
        'idle'
    );
    const [clearing, setClearing] = useState(false);

    const handleValidate = async () => {
        setValidating(true);
        try {
            const ok = await tmdbValidateKey(draft.tmdb.apiKey);
            setValidationState(ok ? 'valid' : 'invalid');
            pushToast({
                message: ok ? 'TMDB API key is valid.' : 'TMDB API key is invalid.',
                variant: ok ? 'success' : 'warning',
            });
        } catch (err) {
            setValidationState('invalid');
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setValidating(false);
        }
    };

    const handleClearCache = async () => {
        setClearing(true);
        try {
            const removed = await tmdbClearCache();
            pushToast({
                message: `Cleared ${removed} cached TMDB entries.`,
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setClearing(false);
        }
    };

    return (
        <div className="flex flex-col gap-5">
            <SectionHeader
                title={t('SETTINGS.TMDB')}
                subtitle={t('SETTINGS.TMDB_DESCRIPTION')}
            />

            <ToggleRow
                label={t('SETTINGS.TMDB_ENABLE')}
                checked={draft.tmdb.enabled}
                onChange={(enabled) =>
                    onChange({ tmdb: { ...draft.tmdb, enabled } })
                }
            />

            <label className="flex flex-col gap-1.5 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                <span>{t('SETTINGS.TMDB_API_KEY')}</span>
                <div className="flex items-center gap-2">
                    <input
                        type="password"
                        value={draft.tmdb.apiKey ?? ''}
                        placeholder="Optional custom TMDB v3 API key"
                        onChange={(e) => {
                            setValidationState('idle');
                            onChange({
                                tmdb: { ...draft.tmdb, apiKey: e.target.value },
                            });
                        }}
                        className="flex-1 min-w-0 h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                    />
                    <Button
                        size="sm"
                        variant="secondary"
                        loading={validating}
                        leftIcon={<CheckCircle2 className="w-3.5 h-3.5" />}
                        onClick={() => void handleValidate()}
                    >
                        Validate key
                    </Button>
                </div>
                {validationState !== 'idle' ? (
                    <span
                        className={
                            validationState === 'valid'
                                ? 'text-[var(--app-status-success)]'
                                : 'text-[var(--app-danger-text)]'
                        }
                    >
                        {validationState === 'valid'
                            ? 'Key verified with TMDB.'
                            : 'Key rejected by TMDB.'}
                    </span>
                ) : null}
            </label>

            <div className="flex items-center justify-between gap-3 pt-2 border-t border-[var(--app-separator)]">
                <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    {t('SETTINGS.TMDB_ATTRIBUTION')}
                </div>
                <Button
                    size="sm"
                    variant="secondary"
                    loading={clearing}
                    leftIcon={<Trash2 className="w-3.5 h-3.5" />}
                    onClick={() => void handleClearCache()}
                >
                    {t('SETTINGS.TMDB_CACHE_CLEAR')}
                </Button>
            </div>
        </div>
    );
}
