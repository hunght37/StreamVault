import { Plus, RefreshCw, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, SegmentedControl } from '../../../components/ui';
import { importXmltv } from '../../../ipc/tauriBridge';
import { useToastStore } from '../../../state';
import type { EpgViewMode } from '../../../types';
import { EpgImportControls } from '../../epg/EpgImportControls';
import type { SettingsSectionProps } from './GeneralSection';
import { SectionHeader, SettingsRow, ToggleRow } from './SettingsField';

export function EpgSection({ draft, onChange }: SettingsSectionProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const [newEpgUrl, setNewEpgUrl] = useState('');
    const [importingUrl, setImportingUrl] = useState<string | null>(null);

    const handleAddUrl = (e: React.FormEvent) => {
        e.preventDefault();
        const trimmed = newEpgUrl.trim();
        if (!trimmed || draft.epgUrl.includes(trimmed)) {
            return;
        }
        onChange({ epgUrl: [...draft.epgUrl, trimmed] });
        setNewEpgUrl('');
    };

    const handleRemoveUrl = (url: string) => {
        onChange({ epgUrl: draft.epgUrl.filter((u) => u !== url) });
    };

    const handleImportNow = async (url: string) => {
        setImportingUrl(url);
        try {
            const res = await importXmltv(url);
            pushToast({
                message: `Imported ${res.totalChannels} channels and ${res.totalPrograms} programmes.`,
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setImportingUrl(null);
        }
    };

    return (
        <div className="flex flex-col gap-5">
            <SectionHeader
                title={t('SETTINGS.NAV_EPG')}
                subtitle={t('SETTINGS.EPG_SUBTITLE')}
            />

            <ToggleRow
                label={t('SETTINGS.EPG_ENABLED')}
                checked={draft.epgEnabled}
                onChange={(epgEnabled) => onChange({ epgEnabled })}
            />

            <SettingsRow label={t('SETTINGS.EPG_VIEW_MODE')}>
                <SegmentedControl<EpgViewMode>
                    value={draft.epgViewMode}
                    onChange={(epgViewMode) => onChange({ epgViewMode })}
                    ariaLabel={t('SETTINGS.EPG_VIEW_MODE')}
                    options={[
                        { value: 'timeline', label: t('SETTINGS.EPG_VIEW_MODE_TIMELINE') },
                        { value: 'list', label: t('SETTINGS.EPG_VIEW_MODE_LIST') },
                    ]}
                />
            </SettingsRow>

            <SettingsRow label={t('SETTINGS.EPG_OFFSET_TITLE')}>
                <div className="flex items-center gap-2">
                    <input
                        type="number"
                        min={-720}
                        max={720}
                        step={15}
                        aria-label={t('SETTINGS.EPG_OFFSET_TITLE')}
                        value={draft.epgOffsetMinutes}
                        onChange={(e) => {
                            const val = Number.parseInt(e.target.value || '0', 10);
                            const clamped = Math.max(-720, Math.min(720, val));
                            onChange({ epgOffsetMinutes: clamped });
                        }}
                        className="w-24 h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                    />
                    <span className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        {t('SETTINGS.EPG_OFFSET_UNIT')}
                    </span>
                </div>
            </SettingsRow>

            <ToggleRow
                label={t('SETTINGS.PREFER_UPLOADED_EPG_TITLE')}
                checked={draft.preferUploadedEpgOverXtream}
                onChange={(preferUploadedEpgOverXtream) =>
                    onChange({ preferUploadedEpgOverXtream })
                }
            />

            <div className="flex flex-col gap-2">
                <div className="text-[length:var(--app-text-md)] font-medium text-[var(--app-heading-color)]">
                    {t('SETTINGS.EPG_SOURCES')}
                </div>
                <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    {t('SETTINGS.EPG_SOURCES_DESCRIPTION')}
                </div>

                <form onSubmit={handleAddUrl} className="flex items-center gap-2 pt-1">
                    <input
                        type="text"
                        value={newEpgUrl}
                        onChange={(e) => setNewEpgUrl(e.target.value)}
                        placeholder="http://127.0.0.1:8080/epg.xml.gz"
                        aria-label="Add XMLTV URL"
                        className="flex-1 min-w-0 h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                    />
                    <Button
                        type="submit"
                        size="sm"
                        variant="secondary"
                        leftIcon={<Plus className="w-3.5 h-3.5" />}
                        disabled={!newEpgUrl.trim()}
                    >
                        Add
                    </Button>
                </form>

                {draft.epgUrl.length > 0 ? (
                    <div className="flex flex-col gap-1.5 pt-1">
                        {draft.epgUrl.map((url) => (
                            <div
                                key={url}
                                className="flex items-center justify-between gap-2 px-3 py-2 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)]"
                            >
                                <span className="sv-mono text-[length:var(--app-text-xs)] text-[var(--app-heading-color)] truncate">
                                    {url}
                                </span>
                                <div className="flex items-center gap-1 shrink-0">
                                    <Button
                                        size="icon"
                                        variant="ghost"
                                        loading={importingUrl === url}
                                        aria-label={`Import XMLTV from ${url}`}
                                        onClick={() => void handleImportNow(url)}
                                    >
                                        <RefreshCw className="w-3.5 h-3.5" />
                                    </Button>
                                    <Button
                                        size="icon"
                                        variant="ghost"
                                        aria-label={`Remove ${url}`}
                                        onClick={() => handleRemoveUrl(url)}
                                    >
                                        <Trash2 className="w-3.5 h-3.5 text-[var(--app-danger-text)]" />
                                    </Button>
                                </div>
                            </div>
                        ))}
                    </div>
                ) : null}

                <div className="pt-2 border-t border-[var(--app-separator)]">
                    <EpgImportControls compact initialUrl={draft.epgUrl[0] ?? ''} />
                </div>
            </div>

            <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                <span>Trusted private-network EPG URLs (one per line)</span>
                <textarea
                    rows={2}
                    value={draft.trustedPrivateNetworkEpgUrls.join('\n')}
                    onChange={(e) =>
                        onChange({
                            trustedPrivateNetworkEpgUrls: e.target.value
                                .split(/\r?\n/)
                                .map((s) => s.trim())
                                .filter(Boolean),
                        })
                    }
                    className="p-2.5 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                />
            </label>
        </div>
    );
}
