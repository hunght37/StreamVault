import { RefreshCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DialogShell, StateView } from '../../components/ui';
import {
    resetHostConnectivityGuard,
    stalkerGetAccountInfo,
    xtreamGetAccountInfo,
} from '../../ipc/tauriBridge';
import { useToastStore } from '../../state';
import type {
    Playlist,
    StalkerAccountInfo,
    XtreamAccountResponse,
} from '../../types';

export interface SourceInfoModalProps {
    open: boolean;
    playlist: Playlist | null;
    onClose: () => void;
}

export function SourceInfoModal({
    open,
    playlist,
    onClose,
}: SourceInfoModalProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const [loading, setLoading] = useState(false);
    const [xtreamInfo, setXtreamInfo] = useState<XtreamAccountResponse | null>(null);
    const [stalkerInfo, setStalkerInfo] = useState<StalkerAccountInfo | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [resettingGuard, setResettingGuard] = useState(false);

    useEffect(() => {
        if (!open || !playlist) {
            return;
        }
        let cancelled = false;
        setXtreamInfo(null);
        setStalkerInfo(playlist.stalkerAccountInfo ?? null);
        setError(null);

        if (playlist.type === 'xtream') {
            setLoading(true);
            void xtreamGetAccountInfo(playlist._id)
                .then((info) => {
                    if (!cancelled) {
                        setXtreamInfo(info);
                    }
                })
                .catch((err) => {
                    if (!cancelled) {
                        setError(err instanceof Error ? err.message : String(err));
                    }
                })
                .finally(() => {
                    if (!cancelled) {
                        setLoading(false);
                    }
                });
        } else if (playlist.type === 'stalker') {
            setLoading(true);
            void stalkerGetAccountInfo(playlist._id)
                .then((info) => {
                    if (!cancelled && info) {
                        setStalkerInfo(info);
                    }
                })
                .catch((err) => {
                    if (!cancelled) {
                        setError(err instanceof Error ? err.message : String(err));
                    }
                })
                .finally(() => {
                    if (!cancelled) {
                        setLoading(false);
                    }
                });
        }

        return () => {
            cancelled = true;
        };
    }, [open, playlist]);

    const handleResetGuard = async () => {
        if (!playlist) {
            return;
        }
        setResettingGuard(true);
        try {
            const targetUrl =
                playlist.serverUrl ?? playlist.portalUrl ?? playlist.url;
            await resetHostConnectivityGuard(targetUrl);
            pushToast({
                message: t('HOME.PLAYLISTS.PLAYLIST_UPDATE_SUCCESS'),
                variant: 'success',
            });
        } catch (err) {
            pushToast({
                message: err instanceof Error ? err.message : String(err),
                variant: 'danger',
            });
        } finally {
            setResettingGuard(false);
        }
    };

    return (
        <DialogShell
            open={open && Boolean(playlist)}
            onClose={onClose}
            title={t('HOME.PLAYLISTS.INFO_DIALOG.PLAYLIST_DETAILS')}
            subtitle={playlist?.title}
            size="md"
            footer={
                <div className="flex items-center justify-between w-full gap-2">
                    <Button
                        variant="secondary"
                        size="sm"
                        loading={resettingGuard}
                        leftIcon={<RefreshCw className="w-3.5 h-3.5" />}
                        onClick={() => void handleResetGuard()}
                    >
                        {t('RETRY')}
                    </Button>
                    <Button variant="primary" size="sm" onClick={onClose}>
                        {t('HOME.PLAYLISTS.INFO_DIALOG.CLOSE')}
                    </Button>
                </div>
            }
        >
            {playlist ? (
                <div className="flex flex-col gap-4">
                    <dl className="grid grid-cols-2 gap-x-4 gap-y-2 m-0 text-[length:var(--app-text-xs)]">
                        <dt className="text-[var(--app-muted-color)]">
                            {t('HOME.PLAYLISTS.INFO_DIALOG.TITLE')}
                        </dt>
                        <dd className="m-0 font-medium text-[var(--app-heading-color)]">
                            {playlist.title}
                        </dd>

                        <dt className="text-[var(--app-muted-color)]">
                            {t('HOME.PLAYLISTS.INFO_DIALOG.CHANNELS')}
                        </dt>
                        <dd className="m-0 sv-mono text-[var(--app-heading-color)]">
                            {playlist.count}
                        </dd>

                        {playlist.url ? (
                            <>
                                <dt className="text-[var(--app-muted-color)]">
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.FROM_URL')}
                                </dt>
                                <dd className="m-0 sv-mono break-all text-[var(--app-body-color)]">
                                    {playlist.url}
                                </dd>
                            </>
                        ) : null}

                        {playlist.serverUrl ? (
                            <>
                                <dt className="text-[var(--app-muted-color)]">
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.SERVER_URL')}
                                </dt>
                                <dd className="m-0 sv-mono break-all text-[var(--app-body-color)]">
                                    {playlist.serverUrl}
                                </dd>
                            </>
                        ) : null}

                        {playlist.portalUrl ? (
                            <>
                                <dt className="text-[var(--app-muted-color)]">
                                    {t('HOME.STALKER_PORTAL.SERVER_URL')}
                                </dt>
                                <dd className="m-0 sv-mono break-all text-[var(--app-body-color)]">
                                    {playlist.portalUrl}
                                </dd>
                            </>
                        ) : null}

                        {playlist.macAddress ? (
                            <>
                                <dt className="text-[var(--app-muted-color)]">
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.MAC_ADDRESS')}
                                </dt>
                                <dd className="m-0 sv-mono text-[var(--app-heading-color)]">
                                    {playlist.macAddress}
                                </dd>
                            </>
                        ) : null}

                        {playlist.filePath ? (
                            <>
                                <dt className="text-[var(--app-muted-color)]">
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.FILE_PATH')}
                                </dt>
                                <dd className="m-0 sv-mono break-all text-[var(--app-body-color)]">
                                    {playlist.filePath}
                                </dd>
                            </>
                        ) : null}
                    </dl>

                    {loading ? (
                        <StateView kind="loading" title={t('LOADING')} />
                    ) : null}

                    {error ? (
                        <div
                            role="alert"
                            className="text-[length:var(--app-text-xs)] text-[var(--app-danger-text)] bg-[var(--app-danger-surface)] rounded-[var(--app-radius-md)] px-3 py-2"
                        >
                            {error}
                        </div>
                    ) : null}

                    {xtreamInfo?.user_info ? (
                        <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-subtle)] bg-[var(--app-content-bg)] p-3 text-[length:var(--app-text-xs)] flex flex-col gap-1">
                            <div>
                                {t('HOME.PLAYLISTS.PORTAL_STATUS', {
                                    status:
                                        xtreamInfo.user_info.status ??
                                        t('HOME.PLAYLISTS.PORTAL_STATUS_UNAVAILABLE'),
                                })}
                            </div>
                            {xtreamInfo.user_info.active_cons !== undefined ? (
                                <div>
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.CONNECTIONS', {
                                        active: String(xtreamInfo.user_info.active_cons),
                                        max: String(
                                            xtreamInfo.user_info.max_connections ?? '∞'
                                        ),
                                    })}
                                </div>
                            ) : null}
                            {xtreamInfo.server_info?.timezone ? (
                                <div>
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.TIMEZONE', {
                                        timezone: xtreamInfo.server_info.timezone,
                                    })}
                                </div>
                            ) : null}
                        </div>
                    ) : null}

                    {stalkerInfo ? (
                        <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-subtle)] bg-[var(--app-content-bg)] p-3 text-[length:var(--app-text-xs)] flex flex-col gap-1">
                            {stalkerInfo.login ? (
                                <div>
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.LOGIN', {
                                        login: stalkerInfo.login,
                                    })}
                                </div>
                            ) : null}
                            {stalkerInfo.tariffPlanName ? (
                                <div>
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.PLAN', {
                                        plan: stalkerInfo.tariffPlanName,
                                    })}
                                </div>
                            ) : null}
                            {typeof stalkerInfo.expireDate === 'number' ? (
                                <div>
                                    {t('HOME.PLAYLISTS.INFO_DIALOG.EXPIRES', {
                                        date: new Date(
                                            stalkerInfo.expireDate * 1000
                                        ).toLocaleDateString(),
                                    })}
                                </div>
                            ) : null}
                        </div>
                    ) : null}
                </div>
            ) : null}
        </DialogShell>
    );
}
