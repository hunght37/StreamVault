import { Eye, EyeOff } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { addXtreamSource } from '../../ipc/tauriBridge';
import type { Playlist } from '../../types';
import { isValidHttpUrl } from './M3uImportForm';

export interface XtreamImportFormProps {
    onImported: (playlist: Playlist) => void;
    onCancel: () => void;
}

export function XtreamImportForm({
    onImported,
    onCancel,
}: XtreamImportFormProps) {
    const { t } = useTranslation();
    const [title, setTitle] = useState('');
    const [serverUrl, setServerUrl] = useState('');
    const [username, setUsername] = useState('');
    const [password, setPassword] = useState('');
    const [showPassword, setShowPassword] = useState(false);
    const [userAgent, setUserAgent] = useState('');
    const [origin, setOrigin] = useState('');
    const [referrer, setReferrer] = useState('');
    const [showHeaders, setShowHeaders] = useState(false);
    const [submitting, setSubmitting] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const handleSubmit = async (e: FormEvent) => {
        e.preventDefault();
        setError(null);

        if (!isValidHttpUrl(serverUrl)) {
            setError(t('HOME.XTREAM_PLAYLIST.URL_VALIDATION_ERROR'));
            return;
        }
        if (!username.trim()) {
            setError(t('HOME.XTREAM_PLAYLIST.USERNAME_REQUIRED'));
            return;
        }
        if (!password.trim()) {
            setError(t('HOME.XTREAM_PLAYLIST.PASSWORD_REQUIRED'));
            return;
        }

        setSubmitting(true);
        try {
            const playlist = await addXtreamSource({
                title: title.trim() || new URL(serverUrl.trim()).hostname,
                serverUrl: serverUrl.trim(),
                username: username.trim(),
                password: password.trim(),
                userAgent: userAgent.trim() || undefined,
                origin: origin.trim() || undefined,
                referrer: referrer.trim() || undefined,
            });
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
            <label className="flex flex-col gap-1">
                <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                    {t('HOME.XTREAM_PLAYLIST.TITLE')}
                </span>
                <input
                    type="text"
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    placeholder={t('HOME.PLAYLISTS.UNTITLED_PLAYLIST')}
                    className={inputClass}
                />
            </label>

            <div className="flex flex-col gap-1">
                <label className="flex flex-col gap-1">
                    <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                        {t('HOME.XTREAM_PLAYLIST.SERVER_URL')}
                    </span>
                    <input
                        type="url"
                        value={serverUrl}
                        onChange={(e) => setServerUrl(e.target.value)}
                        placeholder="http://xtream.local:8080"
                        className={inputClass}
                    />
                </label>
                <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                    {t('HOME.XTREAM_PLAYLIST.URL_HINT')}
                </span>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <label className="flex flex-col gap-1">
                    <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                        {t('HOME.XTREAM_PLAYLIST.USERNAME')}
                    </span>
                    <input
                        type="text"
                        value={username}
                        onChange={(e) => setUsername(e.target.value)}
                        className={inputClass}
                    />
                </label>
                <label className="flex flex-col gap-1">
                    <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                        {t('HOME.XTREAM_PLAYLIST.PASSWORD')}
                    </span>
                    <div className="relative flex items-center">
                        <input
                            type={showPassword ? 'text' : 'password'}
                            value={password}
                            onChange={(e) => setPassword(e.target.value)}
                            className={`${inputClass} pr-9`}
                        />
                        <button
                            type="button"
                            aria-label={t('HOME.SHOW_PASSWORD')}
                            onClick={() => setShowPassword((v) => !v)}
                            className="absolute right-2 bg-transparent border-0 p-1 text-[var(--app-muted-color)] cursor-pointer"
                        >
                            {showPassword ? (
                                <EyeOff className="w-4 h-4" />
                            ) : (
                                <Eye className="w-4 h-4" />
                            )}
                        </button>
                    </div>
                </label>
            </div>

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
                    {t('HOME.PLAYLISTS.SOURCE_XTREAM_ADD')}
                </Button>
            </div>
        </form>
    );
}
