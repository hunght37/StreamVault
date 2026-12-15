use serde::{Deserialize, Serialize};

pub use crate::models::backup::{
    BackupManifest, BackupPlaylistEntry, BackupSettings, BACKUP_MANIFEST_KIND,
    BACKUP_MANIFEST_VERSION,
};

pub const DEFAULT_REMOTE_CONTROL_PORT: u16 = 8765;
pub const DEFAULT_PARENTAL_LOCK_RELOCK_MINUTES: u32 = 15;
pub const PARENTAL_LOCK_RELOCK_OPTIONS: [u32; 5] = [0, 5, 15, 30, 60];

pub fn normalize_parental_lock_relock_minutes(value: u32) -> u32 {
    if PARENTAL_LOCK_RELOCK_OPTIONS.contains(&value) {
        value
    } else {
        DEFAULT_PARENTAL_LOCK_RELOCK_MINUTES
    }
}

pub fn clamp_epg_offset_minutes(value: i32) -> i32 {
    value.clamp(-720, 720)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreset {
    Light,
    #[default]
    Dark,
    Cream,
    Mocha,
    NightOwl,
    BlackOled,
    HighContrast,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Vi,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlayerBackend {
    #[default]
    EmbeddedMpv,
    ShakaWeb,
    Mpv,
    Vlc,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EpgViewMode {
    #[default]
    Timeline,
    List,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CoverSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CollectionScopeSetting {
    #[default]
    All,
    Switch,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartupBehavior {
    #[default]
    FirstView,
    RestoreLastView,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartupWindowMode {
    #[default]
    Normal,
    Maximized,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamFormat {
    #[default]
    Auto,
    Ts,
    M3u8,
    Rtmp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DashboardRailsSettings {
    pub hero: bool,
    pub continue_watching: bool,
    pub live_favorites: bool,
    pub recently_watched_live: bool,
    pub favorite_movies_and_series: bool,
    pub recent_sources: bool,
    pub xtream_recently_added: bool,
    pub tmdb_trending: bool,
    pub tmdb_recommendations: bool,
}

impl Default for DashboardRailsSettings {
    fn default() -> Self {
        Self {
            hero: true,
            continue_watching: true,
            live_favorites: true,
            recently_watched_live: true,
            favorite_movies_and_series: true,
            recent_sources: true,
            xtream_recently_added: true,
            tmdb_trending: true,
            tmdb_recommendations: true,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TmdbSettings {
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub player: PlayerBackend,
    pub embedded_mpv_frame_copy: bool,
    pub embedded_mpv_screen_resolution: bool,
    pub embedded_mpv_auto_reconnect: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embedded_mpv_extra_options: Option<String>,
    #[serde(rename = "nM3u8dlRePath", skip_serializing_if = "Option::is_none")]
    pub n_m3u8dl_re_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ffmpeg_path: Option<String>,
    pub mpv_player_path: String,
    pub mpv_player_arguments: String,
    pub mpv_reuse_instance: bool,
    pub vlc_player_path: String,
    pub vlc_player_arguments: String,
    pub vlc_reuse_instance: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_folder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recording_folder: Option<String>,
    pub theme: ThemePreset,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme_accent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_light_theme: Option<ThemePreset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_dark_theme: Option<ThemePreset>,
    pub language: Language,
    pub dashboard_rails: DashboardRailsSettings,
    pub epg_enabled: bool,
    pub epg_url: Vec<String>,
    pub epg_view_mode: EpgViewMode,
    pub epg_offset_minutes: i32,
    pub prefer_uploaded_epg_over_xtream: bool,
    pub trusted_private_network_epg_urls: Vec<String>,
    pub allow_private_network_dvr: bool,
    pub trusted_insecure_tls_hosts: Vec<String>,
    pub portal_connectivity_guard: bool,
    pub parental_lock_enabled: bool,
    pub parental_lock_relock_minutes: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age_rating_country: Option<String>,
    pub tmdb: TmdbSettings,
    pub remote_control: bool,
    pub remote_control_port: u16,
    pub cover_size: CoverSize,
    pub show_cover_titles: bool,
    pub collection_scope: CollectionScopeSetting,
    pub strip_country_prefix: bool,
    pub show_captions: bool,
    pub show_dashboard: bool,
    pub startup_behavior: StartupBehavior,
    pub startup_window_mode: StartupWindowMode,
    pub stream_format: StreamFormat,
    pub open_stream_on_double_click: bool,
    pub series_autoplay: bool,
    pub player_up_next_rail: bool,
    pub player_up_next_card: bool,
    pub fullscreen_channel_panel: bool,
    pub vod_auto_failover: bool,
    pub m3u_vod_details: bool,
    pub detail_trailer_backdrop: bool,
    pub player_ambient_mode: bool,
    pub show_external_playback_bar: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            player: PlayerBackend::EmbeddedMpv,
            embedded_mpv_frame_copy: false,
            embedded_mpv_screen_resolution: false,
            embedded_mpv_auto_reconnect: true,
            embedded_mpv_extra_options: None,
            n_m3u8dl_re_path: None,
            ffmpeg_path: None,
            mpv_player_path: String::new(),
            mpv_player_arguments: String::new(),
            mpv_reuse_instance: false,
            vlc_player_path: String::new(),
            vlc_player_arguments: String::new(),
            vlc_reuse_instance: false,
            download_folder: None,
            recording_folder: None,
            theme: ThemePreset::Dark,
            theme_accent: None,
            system_light_theme: Some(ThemePreset::Light),
            system_dark_theme: Some(ThemePreset::Dark),
            language: Language::En,
            dashboard_rails: DashboardRailsSettings::default(),
            epg_enabled: true,
            epg_url: Vec::new(),
            epg_view_mode: EpgViewMode::Timeline,
            epg_offset_minutes: 0,
            prefer_uploaded_epg_over_xtream: false,
            trusted_private_network_epg_urls: Vec::new(),
            allow_private_network_dvr: false,
            trusted_insecure_tls_hosts: Vec::new(),
            portal_connectivity_guard: true,
            parental_lock_enabled: false,
            parental_lock_relock_minutes: DEFAULT_PARENTAL_LOCK_RELOCK_MINUTES,
            age_rating_country: None,
            tmdb: TmdbSettings::default(),
            remote_control: false,
            remote_control_port: DEFAULT_REMOTE_CONTROL_PORT,
            cover_size: CoverSize::Medium,
            show_cover_titles: true,
            collection_scope: CollectionScopeSetting::All,
            strip_country_prefix: false,
            show_captions: false,
            show_dashboard: true,
            startup_behavior: StartupBehavior::FirstView,
            startup_window_mode: StartupWindowMode::Normal,
            stream_format: StreamFormat::Auto,
            open_stream_on_double_click: false,
            series_autoplay: true,
            player_up_next_rail: true,
            player_up_next_card: true,
            fullscreen_channel_panel: true,
            vod_auto_failover: false,
            m3u_vod_details: true,
            detail_trailer_backdrop: false,
            player_ambient_mode: false,
            show_external_playback_bar: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allow_private_network_dvr_defaults_false_and_roundtrips_camel_case() {
        let defaults = Settings::default();
        assert!(!defaults.allow_private_network_dvr);

        let encoded = serde_json::to_value(&defaults).expect("serialize defaults");
        assert_eq!(encoded["allowPrivateNetworkDvr"], false);

        let decoded_empty: Settings = serde_json::from_str("{}").expect("deserialize empty");
        assert!(!decoded_empty.allow_private_network_dvr);

        let decoded_true: Settings =
            serde_json::from_str(r#"{"allowPrivateNetworkDvr":true}"#).expect("deserialize true");
        assert!(decoded_true.allow_private_network_dvr);
    }
}
