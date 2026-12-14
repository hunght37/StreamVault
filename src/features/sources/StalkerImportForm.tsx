import { SearchCheck } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { addStalkerSource, stalkerDiscover } from '../../ipc/tauriBridge';
import type { Playlist, StalkerDiscoveryResult } from '../../types';
import { hasInfomirMacOui, normalizeMacAddress } from '../../utils';
import { isValidHttpUrl } from './M3uImportForm';

export interface StalkerImportFormProps {
    onImported: (playlist: Playlist) => void;
    onCancel: () => void;
}

export function StalkerImportForm({
    onImported,
    onCancel,
}: StalkerImportFormProps) {
    const { t } = useTranslation();
    const [title, setTitle] = useState('');
    const [portalUrl, setPortalUrl] = useState('');
    const [macAddress, setMacAddress] = useState('');
    const [username, setUsername] = useState('');
    const [password, setPassword] = useState('');
    const [serialNumber, setSerialNumber] = useState('');
    const [deviceId1, setDeviceId1] = useState('');
    const [deviceId2, setDeviceId2] = useState('');
    const [signature1, setSignature1] = useState('');
    const [signature2, setSignature2] = useState('');
    const [userAgent, setUserAgent] = useState('');
    const [showAdvanced, setShowAdvanced] = useState(false);
    const [probing, setProbing] = useState(false);
    const [probeResult, setProbeResult] = useState<StalkerDiscoveryResult | null>(null);
    const [submitting, setSubmitting] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const normalizedMac = normalizeMacAddress(macAddress);
    const showNonInfomirHint =
        normalizedMac !== null && !hasInfomirMacOui(normalizedMac);

    const handleMacBlur = () => {
        if (normalizedMac) {
            setMacAddress(normalizedMac);
        }
    };

    const handleProbe = async () => {
        setError(null);
        setProbeResult(null);
        if (!isValidHttpUrl(portalUrl)) {
            setError(t('HOME.STALKER_PORTAL.URL_VALIDATION_ERROR'));
            return;
        }
        if (!normalizedMac) {
            setError(t('HOME.STALKER_PORTAL.MAC_ADDRESS_ERROR'));
            return;
        }
        setMacAddress(normalizedMac);
        setProbing(true);
        try {
            const result = await stalkerDiscover({
                portalUrl: portalUrl.trim(),
                macAddress: normalizedMac,
                username: username.trim() || undefined,
                password: password.trim() || undefined,
                userAgent: userAgent.trim() || undefined,
            });
            setProbeResult(result);
            setPortalUrl(result.portalUrl);
        } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
        } finally {
            setProbing(false);
        }
    };

    const handleSubmit = async (e: FormEvent) => {
        e.preventDefault();
        setError(null);
        if (!isValidHttpUrl(portalUrl)) {
            setError(t('HOME.STALKER_PORTAL.URL_VALIDATION_ERROR'));
            return;
        }
        if (!normalizedMac) {
            setError(t('HOME.STALKER_PORTAL.MAC_ADDRESS_ERROR'));
            return;
        }
        setMacAddress(normalizedMac);
        setSubmitting(true);
        try {
            const playlist = await addStalkerSource({
                title: title.trim() || new URL(portalUrl.trim()).hostname,
                portalUrl: portalUrl.trim(),
                macAddress: normalizedMac,
                username: username.trim() || undefined,
                password: password.trim() || undefined,
                userAgent: userAgent.trim() || undefined,
                serialNumber: serialNumber.trim() || undefined,
                deviceId1: deviceId1.trim() || undefined,
                deviceId2: deviceId2.trim() || undefined,
                signature1: signature1.trim() || undefined,
                signature2: signature2.trim() || undefined,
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

            <div className="flex flex-col gap-1">
                <label className="flex flex-col gap-1">
                    <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                        {t('HOME.STALKER_PORTAL.SERVER_URL')}
                    </span>
                    <input
                        type="url"
                        value={portalUrl}
                        onChange={(e) => setPortalUrl(e.target.value)}
                        placeholder="http://portal.local/c"
                        className={inputClass}
                    />
                </label>
                <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                    {t('HOME.STALKER_PORTAL.URL_HINT')}
                </span>
            </div>

            <div className="flex flex-col gap-1">
                <label className="flex flex-col gap-1">
                    <span className="text-[length:var(--app-text-xs)] font-medium text-[var(--app-body-color)]">
                        {t('HOME.STALKER_PORTAL.MAC_ADDRESS')}
                    </span>
                    <div className="flex items-center gap-2">
                        <input
                            type="text"
                            value={macAddress}
                            onChange={(e) => setMacAddress(e.target.value)}
                            onBlur={handleMacBlur}
                            placeholder="00:1A:79:12:34:56"
                            className={`${inputClass} sv-mono`}
                        />
                        <Button
                            variant="secondary"
                            size="sm"
                            loading={probing}
                            leftIcon={<SearchCheck className="w-3.5 h-3.5" />}
                            onClick={() => void handleProbe()}
                        >
                            {t('HOME.XTREAM_PLAYLIST.TEST_CREDENTIALS')}
                        </Button>
                    </div>
                </label>
                <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                    {t('HOME.STALKER_PORTAL.MAC_ADDRESS_HINT')}
                </span>
                {showNonInfomirHint ? (
                    <div
                        role="note"
                        className="text-[length:var(--app-text-2xs)] text-[var(--app-status-warn)] bg-[var(--app-hover-overlay)] rounded-[var(--app-radius-sm)] px-2.5 py-1.5"
                    >
                        {t('HOME.STALKER_PORTAL.MAC_ADDRESS_OUI_HINT')}
                    </div>
                ) : null}
            </div>

            {probeResult ? (
                <div
                    role="status"
                    className="text-[length:var(--app-text-xs)] text-[var(--app-status-ok)] bg-[var(--app-hover-overlay)] rounded-[var(--app-radius-md)] px-3 py-2"
                >
                    {probeResult.portalUrl} (
                    {probeResult.isFullPortal
                        ? t('HOME.STALKER_PORTAL.PORTAL_MODE_FULL')
                        : t('HOME.STALKER_PORTAL.PORTAL_MODE_SIMPLE')}
                    )
                </div>
            ) : null}

            <button
                type="button"
                onClick={() => setShowAdvanced((v) => !v)}
                className="self-start text-[length:var(--app-text-xs)] text-[var(--app-selection-text-color)] bg-transparent border-0 p-0 cursor-pointer"
            >
                {t('HOME.STALKER_PORTAL.ADDITIONAL_SETTINGS')}
            </button>

            {showAdvanced ? (
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                    <label className="flex flex-col gap-1">
                        <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                            {t('HOME.PLAYLISTS.INFO_DIALOG.USERNAME')}
                        </span>
                        <input
                            type="text"
                            value={username}
                            onChange={(e) => setUsername(e.target.value)}
                            className={inputClass}
                        />
                    </label>
                    <label className="flex flex-col gap-1">
                        <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                            {t('HOME.PLAYLISTS.INFO_DIALOG.PASSWORD')}
                        </span>
                        <input
                            type="password"
                            value={password}
                            onChange={(e) => setPassword(e.target.value)}
                            className={inputClass}
                        />
                    </label>
                    <label className="flex flex-col gap-1">
                        <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                            {t('HOME.STALKER_PORTAL.SERIAL_NUMBER')}
                        </span>
                        <input
                            type="text"
                            value={serialNumber}
                            onChange={(e) => setSerialNumber(e.target.value)}
                            className={inputClass}
                        />
                    </label>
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
                            {t('HOME.STALKER_PORTAL.DEVICE_ID_1')}
                        </span>
                        <input
                            type="text"
                            value={deviceId1}
                            onChange={(e) => setDeviceId1(e.target.value)}
                            className={inputClass}
                        />
                    </label>
                    <label className="flex flex-col gap-1">
                        <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                            {t('HOME.STALKER_PORTAL.DEVICE_ID_2')}
                        </span>
                        <input
                            type="text"
                            value={deviceId2}
                            onChange={(e) => setDeviceId2(e.target.value)}
                            className={inputClass}
                        />
                    </label>
                    <label className="flex flex-col gap-1">
                        <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                            {t('HOME.STALKER_PORTAL.SIGNATURE_1')}
                        </span>
                        <input
                            type="text"
                            value={signature1}
                            onChange={(e) => setSignature1(e.target.value)}
                            className={inputClass}
                        />
                    </label>
                    <label className="flex flex-col gap-1">
                        <span className="text-[length:var(--app-text-2xs)] text-[var(--app-muted-color)]">
                            {t('HOME.STALKER_PORTAL.SIGNATURE_2')}
                        </span>
                        <input
                            type="text"
                            value={signature2}
                            onChange={(e) => setSignature2(e.target.value)}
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
                    {t('HOME.PLAYLISTS.SOURCE_STALKER_ADD')}
                </Button>
            </div>
        </form>
    );
}
