import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { DialogShell, SegmentedControl } from '../../components/ui';
import { useSourcesStore, useToastStore } from '../../state';
import type { Playlist } from '../../types';
import { M3uImportForm } from './M3uImportForm';
import { StalkerImportForm } from './StalkerImportForm';
import { XtreamImportForm } from './XtreamImportForm';

export type AddSourceTab = 'm3u' | 'xtream' | 'stalker';

export interface AddSourceDialogProps {
    open: boolean;
    initialTab?: AddSourceTab;
    onClose: () => void;
    onAdded?: (playlist: Playlist) => void;
}

export function AddSourceDialog({
    open,
    initialTab = 'm3u',
    onClose,
    onAdded,
}: AddSourceDialogProps) {
    const { t } = useTranslation();
    const upsertPlaylistLocal = useSourcesStore((s) => s.upsertPlaylistLocal);
    const setActivePlaylist = useSourcesStore((s) => s.setActivePlaylist);
    const pushToast = useToastStore((s) => s.pushToast);
    const [tab, setTab] = useState<AddSourceTab>(initialTab);

    useEffect(() => {
        if (open) {
            setTab(initialTab);
        }
    }, [open, initialTab]);

    const handleImported = (playlist: Playlist) => {
        upsertPlaylistLocal(playlist);
        setActivePlaylist(playlist._id);
        pushToast({
            message: t('HOME.PLAYLISTS.PLAYLIST_UPDATE_SUCCESS'),
            variant: 'success',
        });
        onAdded?.(playlist);
        onClose();
    };

    return (
        <DialogShell
            open={open}
            onClose={onClose}
            title={t('HOME.PLAYLISTS.SOURCES_WELCOME_TITLE')}
            subtitle={t('HOME.ADD_PLAYLIST.PICK_METHOD')}
            size="md"
        >
            <div className="flex flex-col gap-4">
                <SegmentedControl
                    ariaLabel={t('HOME.ADD_PLAYLIST.PICK_METHOD')}
                    value={tab}
                    onChange={setTab}
                    options={[
                        { value: 'm3u', label: t('HOME.PLAYLISTS.FEATURE_M3U') },
                        { value: 'xtream', label: t('HOME.PLAYLISTS.FEATURE_XTREAM') },
                        { value: 'stalker', label: t('HOME.ADD_PLAYLIST.METHOD_STALKER_LABEL') },
                    ]}
                />

                {tab === 'm3u' ? (
                    <M3uImportForm onImported={handleImported} onCancel={onClose} />
                ) : null}
                {tab === 'xtream' ? (
                    <XtreamImportForm onImported={handleImported} onCancel={onClose} />
                ) : null}
                {tab === 'stalker' ? (
                    <StalkerImportForm onImported={handleImported} onCancel={onClose} />
                ) : null}
            </div>
        </DialogShell>
    );
}
