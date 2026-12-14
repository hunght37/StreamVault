import { RefreshCw } from 'lucide-react';
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../../components/ui';
import { useDownloadsStore } from '../../../state';

export function MediaToolsCard() {
    const { t } = useTranslation();
    const toolsStatus = useDownloadsStore((s) => s.toolsStatus);
    const refreshToolsStatus = useDownloadsStore((s) => s.refreshToolsStatus);

    useEffect(() => {
        void refreshToolsStatus();
    }, [refreshToolsStatus]);

    return (
        <div className="rounded-[var(--app-radius-xl)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] p-3.5 flex flex-col gap-3">
            <div className="flex items-center justify-between gap-2">
                <div className="text-[length:var(--app-text-sm)] font-semibold text-[var(--app-heading-color)]">
                    {t('SETTINGS.MEDIA_TOOLS_STATUS_TITLE')}
                </div>
                <Button
                    size="sm"
                    variant="secondary"
                    leftIcon={<RefreshCw className="w-3.5 h-3.5" />}
                    onClick={() => void refreshToolsStatus()}
                >
                    {t('SETTINGS.MEDIA_TOOLS_CHECK')}
                </Button>
            </div>
            {toolsStatus ? (
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 text-[length:var(--app-text-xs)]">
                    <div>
                        N_m3u8DL-RE.exe:{' '}
                        <span
                            className={
                                toolsStatus.nM3u8dlRe.available
                                    ? 'text-[var(--app-status-success)]'
                                    : 'text-[var(--app-status-warning)]'
                            }
                        >
                            {toolsStatus.nM3u8dlRe.available
                                ? t('SETTINGS.MEDIA_TOOLS_FOUND', {
                                      source: toolsStatus.nM3u8dlRe.source ?? 'path',
                                  })
                                : t('SETTINGS.MEDIA_TOOLS_MISSING')}
                        </span>
                    </div>
                    <div>
                        ffmpeg.exe:{' '}
                        <span
                            className={
                                toolsStatus.ffmpeg.available
                                    ? 'text-[var(--app-status-success)]'
                                    : 'text-[var(--app-status-warning)]'
                            }
                        >
                            {toolsStatus.ffmpeg.available
                                ? t('SETTINGS.MEDIA_TOOLS_FOUND', {
                                      source: toolsStatus.ffmpeg.source ?? 'path',
                                  })
                                : t('SETTINGS.MEDIA_TOOLS_MISSING')}
                        </span>
                    </div>
                </div>
            ) : null}
        </div>
    );
}
