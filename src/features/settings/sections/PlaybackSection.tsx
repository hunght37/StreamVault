import { FolderOpen } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../../components/ui';
import type { PlayerBackend, Settings, StreamFormat } from '../../../types';
import type { SettingsSectionProps } from './GeneralSection';
import { MediaToolsCard } from './MediaToolsCard';
import { PlaybackBehaviorsGroup } from './PlaybackBehaviorsGroup';
import { SectionHeader, SettingsRow, ToggleRow } from './SettingsField';

async function pickPath(directory: boolean): Promise<string | null> {
    if (
        typeof window === 'undefined' ||
        !(window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__
    ) {
        return null;
    }
    try {
        const { open } = await import('@tauri-apps/plugin-dialog');
        const res = await open({ directory, multiple: false });
        return typeof res === 'string' ? res : null;
    } catch {
        return null;
    }
}

export function PlaybackSection({ draft, onChange }: SettingsSectionProps) {
    const { t } = useTranslation();

    const handleBrowse = async (
        field: keyof Pick<
            Settings,
            | 'nM3u8dlRePath'
            | 'ffmpegPath'
            | 'mpvPlayerPath'
            | 'vlcPlayerPath'
            | 'downloadFolder'
            | 'recordingFolder'
        >,
        directory: boolean
    ) => {
        const selected = await pickPath(directory);
        if (selected) {
            onChange({ [field]: selected } as Partial<Settings>);
        }
    };

    const pathInput = (
        label: string,
        value: string,
        field: keyof Pick<
            Settings,
            | 'nM3u8dlRePath'
            | 'ffmpegPath'
            | 'mpvPlayerPath'
            | 'vlcPlayerPath'
            | 'downloadFolder'
            | 'recordingFolder'
        >,
        directory: boolean,
        placeholder: string
    ) => (
        <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
            <span>{label}</span>
            <div className="flex items-center gap-1.5">
                <input
                    type="text"
                    value={value}
                    placeholder={placeholder}
                    onChange={(e) =>
                        onChange({ [field]: e.target.value } as Partial<Settings>)
                    }
                    className="flex-1 min-w-0 h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                />
                <Button
                    size="icon"
                    variant="secondary"
                    aria-label={`Browse ${label}`}
                    onClick={() => void handleBrowse(field, directory)}
                >
                    <FolderOpen className="w-4 h-4" />
                </Button>
            </div>
        </label>
    );

    return (
        <div className="flex flex-col gap-5">
            <SectionHeader
                title={t('SETTINGS.PLAYBACK')}
                subtitle={t('SETTINGS.PLAYBACK_SUBTITLE')}
            />

            <SettingsRow
                label={t('SETTINGS.VIDEO_PLAYER_LABEL')}
                description={t('SETTINGS.VIDEO_PLAYER_DESCRIPTION')}
            >
                <select
                    aria-label={t('SETTINGS.VIDEO_PLAYER_LABEL')}
                    value={draft.player}
                    onChange={(e) =>
                        onChange({ player: e.target.value as PlayerBackend })
                    }
                    className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                >
                    <option value="embedded-mpv">{t('SETTINGS.PLAYER_EMBEDDED_MPV')}</option>
                    <option value="shaka-web">{t('SETTINGS.PLAYER_SHAKA_WEB')}</option>
                    <option value="mpv">{t('SETTINGS.PLAYER_MPV')}</option>
                    <option value="vlc">{t('SETTINGS.PLAYER_VLC')}</option>
                </select>
            </SettingsRow>

            <SettingsRow
                label={t('SETTINGS.STREAM_FORMAT')}
                description={t('SETTINGS.STREAM_FORMAT_DESCRIPTION')}
            >
                <select
                    aria-label={t('SETTINGS.STREAM_FORMAT')}
                    value={draft.streamFormat}
                    onChange={(e) =>
                        onChange({ streamFormat: e.target.value as StreamFormat })
                    }
                    className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]"
                >
                    <option value="auto">Auto</option>
                    <option value="m3u8">HLS (.m3u8)</option>
                    <option value="ts">MPEG-TS (.ts)</option>
                    <option value="rtmp">RTMP</option>
                </select>
            </SettingsRow>

            <ToggleRow
                label={t('SETTINGS.EMBEDDED_MPV_FRAME_COPY')}
                description={t('SETTINGS.EMBEDDED_MPV_FRAME_COPY_DESCRIPTION')}
                checked={draft.embeddedMpvFrameCopy}
                onChange={(embeddedMpvFrameCopy) => onChange({ embeddedMpvFrameCopy })}
            />
            <ToggleRow
                label={t('SETTINGS.EMBEDDED_MPV_AUTO_RECONNECT')}
                description={t('SETTINGS.EMBEDDED_MPV_AUTO_RECONNECT_DESCRIPTION')}
                checked={draft.embeddedMpvAutoReconnect}
                onChange={(embeddedMpvAutoReconnect) =>
                    onChange({ embeddedMpvAutoReconnect })
                }
            />

            <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                <span>{t('SETTINGS.EMBEDDED_MPV_EXTRA_OPTIONS')}</span>
                <textarea
                    rows={3}
                    value={draft.embeddedMpvExtraOptions ?? ''}
                    placeholder="hwdec=auto-safe"
                    onChange={(e) =>
                        onChange({ embeddedMpvExtraOptions: e.target.value })
                    }
                    className="p-2.5 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                />
            </label>

            <MediaToolsCard />

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                {pathInput(
                    t('SETTINGS.N_M3U8DL_RE_PATH_LABEL'),
                    draft.nM3u8dlRePath ?? '',
                    'nM3u8dlRePath',
                    false,
                    'N_m3u8DL-RE.exe'
                )}
                {pathInput(
                    t('SETTINGS.FFMPEG_PATH_LABEL'),
                    draft.ffmpegPath ?? '',
                    'ffmpegPath',
                    false,
                    'ffmpeg.exe'
                )}
                {pathInput(
                    t('SETTINGS.DOWNLOAD_FOLDER_LABEL'),
                    draft.downloadFolder ?? '',
                    'downloadFolder',
                    true,
                    'Default Downloads directory'
                )}
                {pathInput(
                    t('SETTINGS.RECORDING_FOLDER_LABEL'),
                    draft.recordingFolder ?? '',
                    'recordingFolder',
                    true,
                    'Default Recordings directory'
                )}
                {pathInput(
                    t('SETTINGS.MPV_PLAYER_PATH_LABEL'),
                    draft.mpvPlayerPath,
                    'mpvPlayerPath',
                    false,
                    'mpv.exe'
                )}
                {pathInput(
                    t('SETTINGS.VLC_PLAYER_PATH_LABEL'),
                    draft.vlcPlayerPath,
                    'vlcPlayerPath',
                    false,
                    'vlc.exe'
                )}
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>{t('SETTINGS.MPV_PLAYER_ARGUMENTS_LABEL')}</span>
                    <input
                        type="text"
                        value={draft.mpvPlayerArguments}
                        onChange={(e) => onChange({ mpvPlayerArguments: e.target.value })}
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                    />
                </label>
                <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                    <span>{t('SETTINGS.VLC_PLAYER_ARGUMENTS_LABEL')}</span>
                    <input
                        type="text"
                        value={draft.vlcPlayerArguments}
                        onChange={(e) => onChange({ vlcPlayerArguments: e.target.value })}
                        className="h-9 px-3 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                    />
                </label>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <ToggleRow
                    label={t('SETTINGS.MPV_REUSE_INSTANCE_LABEL')}
                    checked={draft.mpvReuseInstance}
                    onChange={(mpvReuseInstance) => onChange({ mpvReuseInstance })}
                />
                <ToggleRow
                    label={t('SETTINGS.VLC_REUSE_INSTANCE_LABEL')}
                    checked={draft.vlcReuseInstance}
                    onChange={(vlcReuseInstance) => onChange({ vlcReuseInstance })}
                />
            </div>

            <ToggleRow
                label={t('SETTINGS.PORTAL_CONNECTIVITY_GUARD')}
                description={t('SETTINGS.PORTAL_CONNECTIVITY_GUARD_DESCRIPTION')}
                checked={draft.portalConnectivityGuard}
                onChange={(portalConnectivityGuard) =>
                    onChange({ portalConnectivityGuard })
                }
            />

            <label className="flex flex-col gap-1 text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">
                <span>Trusted insecure TLS hosts (one host per line)</span>
                <textarea
                    rows={2}
                    value={draft.trustedInsecureTlsHosts.join('\n')}
                    onChange={(e) =>
                        onChange({
                            trustedInsecureTlsHosts: e.target.value
                                .split(/\r?\n/)
                                .map((s) => s.trim())
                                .filter(Boolean),
                        })
                    }
                    className="p-2.5 rounded-[var(--app-radius-md)] bg-[var(--app-content-bg)] border border-[var(--app-line-strong)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)] sv-mono"
                />
            </label>

            <PlaybackBehaviorsGroup draft={draft} onChange={onChange} />
        </div>
    );
}
