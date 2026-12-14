import { open } from '@tauri-apps/plugin-dialog';
import { FolderOpen } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, SegmentedControl } from '../../components/ui';
import { importM3uFile, importM3uText, importM3uUrl } from '../../ipc/tauriBridge';
import type { Playlist } from '../../types';

export type M3uImportMode = 'url' | 'file' | 'text';

export interface M3uImportFormProps {
    initialMode?: M3uImportMode;
    onImported: (playlist: Playlist) => void;
    onCancel: () => void;
}

export function isValidHttpUrl(raw: string): boolean {
    try {
        const parsed = new URL(raw.trim());
        return parsed.protocol === 'http:' || parsed.protocol === 'https:';
    } catch {
        return false;
    }
}

export function M3uImportForm({
    initialMode = 'url',
    onImported,
    onCancel,
}: M3uImportFormProps) {
    const { t } = useTranslation();
    const [mode, setMode] = useState<M3uImportMode>(initialMode);
    const [title, setTitle] = useState('');
    const [url, setUrl] = useState('');
    const [filePath, setFilePath] = useState('');
    const [rawText, setRawText] = useState('');
    const [userAgent, setUserAgent] = useState('');
    const [origin, setOrigin] = useState('');
    const [referrer, setReferrer] = useState('');
    const [showHeaders, setShowHeaders] = useState(false);
    const [submitting, setSubmitting] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const handleBrowseFile = async () => {
        try {
            const selected = await open({
                multiple: false,
                filters: [
                    { name: 'M3U Playlists', extensions: ['m3u', 'm3u8'] },
                ],
            });
            if (typeof selected === 'string' && selected.trim()) {
                setFilePath(selected);
                setError(null);
            }
        } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
        }
    };

    const handleSubmit = async (e: FormEvent) => {
        e.preventDefault();
        setError(null);

        if (mode === 'url') {
            if (!isValidHttpUrl(url)) {
                setError(t('HOME.URL_UPLOAD.URL_VALIDATION_ERROR'));
                return;
            }
        } else if (mode === 'file') {
            if (!filePath.trim()) {
                setError(t('HOME.FILE_UPLOAD.CHOOSE_PLAYLIST'));
                return;
            }
        } else if (!rawText.trim()) {
            setError(t('HOME.TEXT_IMPORT.LABEL'));
            return;
        }

        setSubmitting(true);
        try {
            let playlist: Playlist;
            const trimmedTitle = title.trim() || undefined;
            if (mode === 'url') {
                playlist = await importM3uUrl({
                    url: url.trim(),
                    title: trimmedTitle,
                    userAgent: userAgent.trim() || undefined,
                    origin: origin.trim() || undefined,
                    referrer: referrer.trim() || undefined,
                });
            } else if (mode === 'file') {
                playlist = await importM3uFile({
                    filePath: filePath.trim(),
                    title: trimmedTitle,
                });
            } else {
                playlist = await importM3uText({
                    text: rawText,
                    title: trimmedTitle,
                });
            }
            onImported(playlist);
        } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
        } finally {
            setSubmitting(false);
        }
    };

    const inputClass =
        'w-full h-9 px-3 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]';

    return (
        <form onSubmit={(e) => void handleSubmit(e)} className="flex flex-col gap-3">
            <SegmentedControl
                ariaLabel={t('HOME.ADD_PLAYLIST.PICK_METHOD')}
                value={mode}
                onChange={(v) => {
                    setMode(v);
                    setError(null);
                }}
                options={[
                    { value: 'url', label: t('HOME.ADD_PLAYLIST.METHOD_URL_LABEL') },
                    { value: 'file', label: t('HOME.ADD_PLAYLIST.METHOD_FILE_LABEL') },
                    { value: 'text', label: t('HOME.ADD_PLAYLIST.METHOD_TEXT_LABEL') },
                ]}
            />

            <label className="flex flex-col gap-1">
                <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                    {t('HOME.PLAYLISTS.INFO_DIALOG.TITLE')}
                </span>
                <input
                    type="text"
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    placeholder={t('HOME.PLAYLISTS.UNTITLED_PLAYLIST')}
                    className={inputClass}
                />
            </label>

            {mode === 'url' ? (
                <>
                    <label className="flex flex-col gap-1">
                        <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                            {t('HOME.URL_UPLOAD.PLAYLIST_URL')}
                        </span>
                        <input
                            type="url"
                            value={url}
                            onChange={(e) => setUrl(e.target.value)}
                            placeholder="https://example.invalid/playlist.m3u8"
                            className={inputClass}
                        />
                    </label>
                    <button
                        type="button"
                        onClick={() => setShowHeaders((v) => !v)}
                        className="self-start text-[length:var(--app-text-xs)] text-[var(--app-selection-text-color)] bg-transparent border-0 p-0 cursor-pointer"
                    >
                        {t('HOME.ADD_PLAYLIST.ADDITIONAL_SETTINGS')}
                    </button>
                    {showHeaders ? (
                        <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                            <label className="flex flex-col gap-1">
                                <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.USER_AGENT')}
                                </span>
                                <input
                                    type="text"
                                    value={userAgent}
                                    onChange={(e) => setUserAgent(e.target.value)}
                                    className={inputClass}
                                />
                            </label>
                            <label className="flex flex-col gap-1">
                                <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.ORIGIN')}
                                </span>
                                <input
                                    type="text"
                                    value={origin}
                                    onChange={(e) => setOrigin(e.target.value)}
                                    className={inputClass}
                                />
                            </label>
                            <label className="flex flex-col gap-1">
                                <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.REFERRER')}
                                </span>
                                <input
                                    type="text"
                                    value={referrer}
                                    onChange={(e) => setReferrer(e.target.value)}
                                    className={inputClass}
                                />
                            </label>
                        </div>
                    ) : null}
                </>
            ) : null}

            {mode === 'file' ? (
                <div className="flex flex-col gap-1">
                    <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                        {t('HOME.PLAYLISTS.INFO_DIALOG.FILE_PATH')}
                    </span>
                    <div className="flex items-center gap-2">
                        <input
                            type="text"
                            value={filePath}
                            onChange={(e) => setFilePath(e.target.value)}
                            placeholder="C:\Playlists\channels.m3u"
                            aria-label={t('HOME.PLAYLISTS.INFO_DIALOG.FILE_PATH')}
                            className={inputClass}
                        />
                        <Button
                            variant="secondary"
                            size="sm"
                            leftIcon={<FolderOpen className="w-3.5 h-3.5" />}
                            onClick={() => void handleBrowseFile()}
                        >
                            {t('HOME.FILE_UPLOAD.BROWSE')}
                        </Button>
                    </div>
                </div>
            ) : null}

            {mode === 'text' ? (
                <label className="flex flex-col gap-1">
                    <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                        {t('HOME.TEXT_IMPORT.LABEL')}
                    </span>
                    <textarea
                        rows={6}
                        value={rawText}
                        onChange={(e) => setRawText(e.target.value)}
                        placeholder="#EXTM3U"
                        className="w-full p-2.5 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-xs)] sv-mono text-[var(--app-heading-color)]"
                    />
                </label>
            ) : null}

            {error ? (
                <div
                    role="alert"
                    className="text-[length:var(--app-text-xs)] text-[var(--app-danger-text)] bg-[var(--app-danger-surface)] rounded-[var(--app-radius-md)] px-3 py-2"
                >
                    {error}
                </div>
            ) : null}

            <div className="flex items-center justify-end gap-2 pt-2">
                <Button variant="ghost" size="sm" onClick={onCancel}>
                    {t('CANCEL')}
                </Button>
                <Button type="submit" variant="primary" size="sm" loading={submitting}>
                    {t('HOME.PLAYLISTS.SOURCE_M3U_ADD')}
                </Button>
            </div>
        </form>
    );
}
