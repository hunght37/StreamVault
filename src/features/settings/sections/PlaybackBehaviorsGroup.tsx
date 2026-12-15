import { useTranslation } from 'react-i18next';
import type { SettingsSectionProps } from './GeneralSection';
import { ToggleRow } from './SettingsField';

export function PlaybackBehaviorsGroup({ draft, onChange }: SettingsSectionProps) {
    const { t } = useTranslation();

    return (
        <div className="pt-3 border-t border-[var(--app-separator)] flex flex-col gap-1">
            <ToggleRow
                label={t('SETTINGS.EMBEDDED_MPV_SCREEN_RESOLUTION')}
                checked={draft.embeddedMpvScreenResolution}
                onChange={(embeddedMpvScreenResolution) =>
                    onChange({ embeddedMpvScreenResolution })
                }
            />
            <ToggleRow
                label={t('SETTINGS.OPEN_EXTERNAL_PLAYER_ON_DOUBLE_CLICK')}
                description={t('SETTINGS.OPEN_EXTERNAL_PLAYER_ON_DOUBLE_CLICK_DESCRIPTION')}
                checked={draft.openStreamOnDoubleClick}
                onChange={(openStreamOnDoubleClick) =>
                    onChange({ openStreamOnDoubleClick })
                }
            />
            <ToggleRow
                label={t('SETTINGS.SERIES_AUTOPLAY')}
                checked={draft.seriesAutoplay}
                onChange={(seriesAutoplay) => onChange({ seriesAutoplay })}
            />
            <ToggleRow
                label={t('SETTINGS.PLAYER_UP_NEXT_RAIL')}
                checked={draft.playerUpNextRail}
                onChange={(playerUpNextRail) => onChange({ playerUpNextRail })}
            />
            <ToggleRow
                label={t('SETTINGS.PLAYER_UP_NEXT_CARD')}
                checked={draft.playerUpNextCard}
                onChange={(playerUpNextCard) => onChange({ playerUpNextCard })}
            />
            <ToggleRow
                label={t('SETTINGS.FULLSCREEN_CHANNEL_PANEL')}
                checked={draft.fullscreenChannelPanel}
                onChange={(fullscreenChannelPanel) =>
                    onChange({ fullscreenChannelPanel })
                }
            />
            <ToggleRow
                label={t('SETTINGS.VOD_AUTO_FAILOVER')}
                checked={draft.vodAutoFailover}
                onChange={(vodAutoFailover) => onChange({ vodAutoFailover })}
            />
            <ToggleRow
                label={t('SETTINGS.M3U_VOD_DETAILS')}
                checked={draft.m3uVodDetails}
                onChange={(m3uVodDetails) => onChange({ m3uVodDetails })}
            />
            <ToggleRow
                label={t('SETTINGS.DETAIL_TRAILER_BACKDROP')}
                checked={draft.detailTrailerBackdrop}
                onChange={(detailTrailerBackdrop) =>
                    onChange({ detailTrailerBackdrop })
                }
            />
            <ToggleRow
                label={t('SETTINGS.PLAYER_AMBIENT_MODE')}
                checked={draft.playerAmbientMode}
                onChange={(playerAmbientMode) => onChange({ playerAmbientMode })}
            />
            <ToggleRow
                label={t('SETTINGS.SHOW_EXTERNAL_PLAYBACK_BAR')}
                description={t('SETTINGS.SHOW_EXTERNAL_PLAYBACK_BAR_DESCRIPTION')}
                checked={draft.showExternalPlaybackBar}
                onChange={(showExternalPlaybackBar) =>
                    onChange({ showExternalPlaybackBar })
                }
            />
            <ToggleRow
                label={t('SETTINGS.ALLOW_PRIVATE_NETWORK_DVR')}
                description={t('SETTINGS.ALLOW_PRIVATE_NETWORK_DVR_DESCRIPTION')}
                checked={draft.allowPrivateNetworkDvr}
                onChange={(allowPrivateNetworkDvr) =>
                    onChange({ allowPrivateNetworkDvr })
                }
            />
        </div>
    );
}
