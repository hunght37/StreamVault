use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CssBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhysicalBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MpvSessionStatus {
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
    Ended,
    Error,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MpvErrorOrigin {
    Playback,
    Engine,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvTrackInfo {
    pub id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    pub selected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_track: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forced: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvChapter {
    pub time_seconds: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvStreamStats {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_bitrate_bps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_bitrate_bps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_codec: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_codec: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_channels: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_sample_rate_hz: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buffered_ahead_seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dropped_frames: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvPictureAdjustments {
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub gamma: i32,
    pub hue: i32,
}

impl MpvPictureAdjustments {
    pub fn clamped(self) -> Self {
        Self {
            brightness: self.brightness.clamp(-100, 100),
            contrast: self.contrast.clamp(-100, 100),
            saturation: self.saturation.clamp(-100, 100),
            gamma: self.gamma.clamp(-100, 100),
            hue: self.hue.clamp(-100, 100),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvReconnectInfo {
    pub attempt: u32,
    pub max_attempts: u32,
    pub next_attempt_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvSessionSnapshot {
    pub session_id: String,
    pub title: String,
    pub stream_url: String,
    pub status: MpvSessionStatus,
    pub position_seconds: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<f64>,
    pub volume: f64,
    pub muted: bool,
    pub audio_tracks: Vec<MpvTrackInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_audio_track_id: Option<i64>,
    pub subtitle_tracks: Vec<MpvTrackInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_subtitle_track_id: Option<i64>,
    pub chapters: Vec<MpvChapter>,
    pub playback_speed: f64,
    pub aspect_override: String,
    pub deinterlace: bool,
    pub picture_adjustments: MpvPictureAdjustments,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<MpvStreamStats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_origin: Option<MpvErrorOrigin>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rejected_option_keys: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reconnect: Option<MpvReconnectInfo>,
}

impl MpvSessionSnapshot {
    pub fn initial(session_id: String, title: String, volume: f64) -> Self {
        Self {
            session_id,
            title,
            stream_url: String::new(),
            status: MpvSessionStatus::Idle,
            position_seconds: 0.0,
            duration_seconds: None,
            volume: volume.clamp(0.0, 100.0),
            muted: false,
            audio_tracks: Vec::new(),
            selected_audio_track_id: None,
            subtitle_tracks: Vec::new(),
            selected_subtitle_track_id: None,
            chapters: Vec::new(),
            playback_speed: 1.0,
            aspect_override: "no".to_string(),
            deinterlace: false,
            picture_adjustments: MpvPictureAdjustments::default(),
            video_width: None,
            video_height: None,
            stats: None,
            error: None,
            error_origin: None,
            rejected_option_keys: Vec::new(),
            reconnect: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum MpvCommand {
    Play,
    Pause,
    SetPaused { paused: bool },
    Seek { seconds: f64 },
    SeekBy { delta_seconds: f64 },
    SetVolume { volume: f64 },
    SetMuted { muted: bool },
    SetAudioTrack { track_id: i64 },
    SetSubtitleTrack { track_id: i64 },
    AddSubtitle { path: String },
    SetSubtitleDelay { seconds: f64 },
    SetSpeed { speed: f64 },
    SetAspect { aspect: String },
    SetVideoFit { mode: String },
    SetDeinterlace { enabled: bool },
    SetPictureAdjustments { values: MpvPictureAdjustments },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvSessionConfig {
    #[serde(default)]
    pub title: String,
    #[serde(default = "default_initial_volume")]
    pub initial_volume: f64,
    #[serde(default = "default_true")]
    pub auto_reconnect: bool,
    #[serde(default)]
    pub extra_options: Option<String>,
    #[serde(default)]
    pub trusted_insecure_tls_hosts: Vec<String>,
    #[serde(default)]
    pub cacert_override: Option<PathBuf>,
    #[serde(default)]
    pub hwdec: Option<String>,
}

fn default_initial_volume() -> f64 {
    100.0
}

fn default_true() -> bool {
    true
}

impl Default for MpvSessionConfig {
    fn default() -> Self {
        Self {
            title: String::new(),
            initial_volume: 100.0,
            auto_reconnect: true,
            extra_options: None,
            trusted_insecure_tls_hosts: Vec::new(),
            cacert_override: None,
            hwdec: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadStreamRequest {
    pub stream_url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub referer: Option<String>,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub is_live: Option<bool>,
    #[serde(default)]
    pub start_time_seconds: Option<f64>,
    #[serde(default)]
    pub trusted_insecure_tls_hosts: Vec<String>,
}
