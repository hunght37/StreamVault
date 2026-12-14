import { Link2, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell, StateView } from '../../components/ui';
import {
    deleteEpgMapping,
    getEpgChannels,
    saveEpgMapping,
} from '../../ipc/tauriBridge';
import { useToastStore } from '../../state';
import type { EpgChannel } from '../../types';

export interface EpgMappingDialogProps {
    open: boolean;
    channelName: string;
    channelKey: string;
    playlistId?: string;
    onClose: () => void;
    onSaved?: (epgChannelId: string | null) => void;
}

export function EpgMappingDialog({
    open,
    channelName,
    channelKey,
    playlistId,
    onClose,
    onSaved,
}: EpgMappingDialogProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const [search, setSearch] = useState('');
    const [channels, setChannels] = useState<EpgChannel[]>([]);
    const [selectedId, setSelectedId] = useState<string>('');
    const [loading, setLoading] = useState(false);
    const [saving, setSaving] = useState(false);

    useEffect(() => {
        if (!open) {
            return;
        }
        let cancelled = false;
        setLoading(true);
        void getEpgChannels({
            search: search.trim() || undefined,
            limit: 100,
        })
            .then((rows) => {
                if (!cancelled) {
                    setChannels(rows);
                }
            })
            .catch(() => {
                if (!cancelled) {
                    setChannels([]);
                }
            })
            .finally(() => {
                if (!cancelled) {
                    setLoading(false);
                }
            });
        return () => {
            cancelled = true;
        };
    }, [open, search]);

    const handleSave = async () => {
        if (!selectedId) {
            return;
        }
        setSaving(true);
        try {
            await saveEpgMapping({
                channelKey,
                epgChannelId: selectedId,
                playlistId,
            });
            pushToast({
                message: t('EPG_MAPPING_DIALOG.SAVE'),
                variant: 'success',
            });
            onSaved?.(selectedId);
            onClose();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setSaving(false);
        }
    };

    const handleDelete = async () => {
        setSaving(true);
        try {
            await deleteEpgMapping(channelKey);
            onSaved?.(null);
            onClose();
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setSaving(false);
        }
    };

    return (
        <DialogShell
            open={open}
            onClose={onClose}
            title={t('EPG_MAPPING_DIALOG.TITLE')}
            subtitle={t('EPG_MAPPING_DIALOG.SUBTITLE', { channelName })}
            size="md"
            footer={
                <div className="flex items-center justify-between w-full gap-2">
                    <Button
                        variant="danger"
                        size="sm"
                        disabled={saving}
                        leftIcon={<Trash2 className="w-3.5 h-3.5" />}
                        onClick={() => void handleDelete()}
                    >
                        {t('EPG_MAPPING_DIALOG.REMOVE')}
                    </Button>
                    <div className="flex items-center gap-2">
                        <Button variant="ghost" size="sm" onClick={onClose}>
                            {t('CANCEL')}
                        </Button>
                        <Button
                            variant="primary"
                            size="sm"
                            loading={saving}
                            disabled={!selectedId}
                            leftIcon={<Link2 className="w-3.5 h-3.5" />}
                            onClick={() => void handleSave()}
                        >
                            {t('EPG_MAPPING_DIALOG.SAVE')}
                        </Button>
                    </div>
                </div>
            }
        >
            <div className="flex flex-col gap-3">
                <input
                    type="search"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder={t('EPG_MAPPING_DIALOG.SEARCH_PLACEHOLDER')}
                    aria-label={t('EPG_MAPPING_DIALOG.SEARCH_PLACEHOLDER')}
                    className="w-full h-9 px-3 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                />

                {loading ? (
                    <StateView kind="loading" title={t('LOADING')} />
                ) : channels.length === 0 ? (
                    <StateView
                        kind="empty"
                        title={t('EPG_MAPPING_DIALOG.NO_RESULTS')}
                    />
                ) : (
                    <div className="flex flex-col gap-1 max-h-[300px] overflow-y-auto">
                        {channels.map((epg) => {
                            const display = epg.displayName[0]?.value || epg.id;
                            const isSelected = selectedId === epg.id;
                            return (
                                <button
                                    key={epg.id}
                                    type="button"
                                    onClick={() => setSelectedId(epg.id)}
                                    className={[
                                        'w-full px-3 py-2 rounded-[var(--app-radius-lg)] text-left flex items-center justify-between gap-2 cursor-pointer transition-colors',
                                        isSelected
                                            ? 'sv-selected-surface'
                                            : 'border border-transparent bg-[var(--app-content-bg)] hover:bg-[var(--app-card-hover-bg)]',
                                    ].join(' ')}
                                >
                                    <span className="text-[length:var(--app-text-sm)] font-medium truncate">
                                        {display}
                                    </span>
                                    <span className="sv-mono text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)] shrink-0">
                                        {epg.id}
                                    </span>
                                </button>
                            );
                        })}
                    </div>
                )}
            </div>
        </DialogShell>
    );
}
