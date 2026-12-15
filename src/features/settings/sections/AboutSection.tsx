import { ArrowUpCircle, CheckCircle2, RefreshCw, Tv } from 'lucide-react';
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../../components/ui';
import { useUpdaterStore } from '../../../state';
import { SectionHeader } from './SettingsField';

export function AboutSection() {
    const { t } = useTranslation();
    const appVersion = useUpdaterStore((s) => s.appVersion);
    const status = useUpdaterStore((s) => s.status);
    const availableUpdate = useUpdaterStore((s) => s.availableUpdate);
    const downloadedBytes = useUpdaterStore((s) => s.downloadedBytes);
    const totalBytes = useUpdaterStore((s) => s.totalBytes);
    const error = useUpdaterStore((s) => s.error);
    const initAppVersion = useUpdaterStore((s) => s.initAppVersion);
    const checkForUpdates = useUpdaterStore((s) => s.checkForUpdates);
    const setDialogOpen = useUpdaterStore((s) => s.setDialogOpen);

    useEffect(() => {
        void initAppVersion();
    }, [initAppVersion]);

    const busy =
        status === 'checking' ||
        status === 'downloading' ||
        status === 'installing';
    const percent =
        totalBytes && totalBytes > 0
            ? Math.min(100, Math.round((downloadedBytes / totalBytes) * 100))
            : 0;

    return (
        <div className="flex flex-col gap-5">
            <SectionHeader
                title={t('ABOUT.TITLE')}
                subtitle={t('ABOUT.DESCRIPTION')}
            />

            <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] p-4 flex items-start gap-4">
                <div className="w-12 h-12 rounded-[var(--app-radius-xl)] bg-[var(--app-selection-surface)] text-[var(--app-selection-text-color)] flex items-center justify-center shrink-0">
                    <Tv className="w-6 h-6" aria-hidden="true" />
                </div>
                <div className="flex flex-col gap-1">
                    <div className="text-[length:var(--app-text-lg)] font-bold text-[var(--app-heading-color)]">
                        StreamVault for Windows 10/11 (x64)
                    </div>
                    <div className="sv-mono text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        {t('ABOUT.VERSION')}: {appVersion} · com.streamvault.app
                    </div>
                    <p className="mt-2 mb-0 text-[length:var(--app-text-sm)] text-[var(--app-body-color)] leading-relaxed">
                        {t('ABOUT.LICENSE_NOTE')} StreamVault is an independent
                        clean-room Windows desktop rebuild inspired by
                        4gray/iptvnator (MIT License, Copyright (c) 2019-2026
                        4gray), adapted under the terms of the MIT License with
                        StreamVault branding and original artwork.
                    </p>
                </div>
            </div>

            <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] p-4 flex flex-wrap items-center justify-between gap-3">
                <div className="flex flex-col gap-1 min-w-0">
                    <div className="text-[length:var(--app-text-sm)] font-semibold text-[var(--app-heading-color)]">
                        {t('ABOUT.UPDATES_TITLE')}
                    </div>
                    <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                        {status === 'checking'
                            ? t('ABOUT.CHECKING')
                            : status === 'downloading'
                              ? t('ABOUT.DOWNLOADING', { percent })
                              : status === 'installing'
                                ? t('ABOUT.INSTALLING')
                                : availableUpdate
                                  ? t('ABOUT.UPDATE_AVAILABLE', {
                                        version: availableUpdate.version,
                                    })
                                  : status === 'up-to-date'
                                    ? t('ABOUT.UP_TO_DATE')
                                    : status === 'error' && error
                                      ? error
                                      : t('ABOUT.UPDATES_SUBTITLE')}
                    </div>
                </div>

                <div className="flex items-center gap-2 shrink-0">
                    {availableUpdate ? (
                        <Button
                            variant="primary"
                            size="sm"
                            leftIcon={<ArrowUpCircle className="w-3.5 h-3.5" />}
                            onClick={() => setDialogOpen(true)}
                        >
                            {t('ABOUT.UPDATE_NOW', {
                                version: availableUpdate.version,
                            })}
                        </Button>
                    ) : null}
                    <Button
                        variant="secondary"
                        size="sm"
                        disabled={busy}
                        leftIcon={
                            busy ? (
                                <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                            ) : status === 'up-to-date' ? (
                                <CheckCircle2 className="w-3.5 h-3.5 text-[var(--app-status-success)]" />
                            ) : (
                                <RefreshCw className="w-3.5 h-3.5" />
                            )
                        }
                        onClick={() => void checkForUpdates()}
                    >
                        {t('ABOUT.CHECK_UPDATES')}
                    </Button>
                </div>
            </div>

            <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] p-4 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)] leading-relaxed">
                <div className="font-semibold text-[var(--app-heading-color)] mb-1">
                    Third-party runtime components
                </div>
                <ul className="m-0 pl-4 flex flex-col gap-1">
                    <li>
                        libmpv (libmpv-2.dll): Pinned LGPL x86_64 Windows build
                        (dynamically linked at runtime).
                    </li>
                    <li>
                        Mozilla CA Certificate Bundle (cacert.pem): MPL-2.0 TLS
                        root store for libmpv.
                    </li>
                    <li>
                        Optional media tools: N_m3u8DL-RE.exe and ffmpeg.exe
                        resolved via Settings, sidecar directory, or PATH.
                    </li>
                </ul>
            </div>
        </div>
    );
}
