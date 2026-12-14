use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RemotePortal {
    M3u,
    Xtream,
    Stalker,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteControlStatus {
    pub portal: RemotePortal,
    pub is_live_view: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_number: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epg_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epg_time_range: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epg_start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epg_end: Option<String>,
    #[serde(default)]
    pub supports_volume: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

impl Default for RemoteControlStatus {
    fn default() -> Self {
        Self {
            portal: RemotePortal::Unknown,
            is_live_view: false,
            channel_name: None,
            channel_number: None,
            epg_title: None,
            epg_time_range: None,
            epg_start: None,
            epg_end: None,
            supports_volume: false,
            volume: None,
            muted: None,
            updated_at: Some(now_iso8601_utc()),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteControlStatusUpdate {
    #[serde(default)]
    pub portal: Option<RemotePortal>,
    #[serde(default)]
    pub is_live_view: Option<bool>,
    #[serde(default)]
    pub channel_name: Option<String>,
    #[serde(default)]
    pub channel_number: Option<u32>,
    #[serde(default)]
    pub epg_title: Option<String>,
    #[serde(default)]
    pub epg_time_range: Option<String>,
    #[serde(default)]
    pub epg_start: Option<String>,
    #[serde(default)]
    pub epg_end: Option<String>,
    #[serde(default)]
    pub supports_volume: Option<bool>,
    #[serde(default)]
    pub volume: Option<f64>,
    #[serde(default)]
    pub muted: Option<bool>,
}

impl From<RemoteControlStatus> for RemoteControlStatusUpdate {
    fn from(status: RemoteControlStatus) -> Self {
        Self {
            portal: Some(status.portal),
            is_live_view: Some(status.is_live_view),
            channel_name: status.channel_name,
            channel_number: status.channel_number,
            epg_title: status.epg_title,
            epg_time_range: status.epg_time_range,
            epg_start: status.epg_start,
            epg_end: status.epg_end,
            supports_volume: Some(status.supports_volume),
            volume: status.volume,
            muted: status.muted,
        }
    }
}

impl RemoteControlStatus {
    /// Applies a status update. When `is_live_view` is `false`, authoritatively
    /// resets all live playback metadata (channel, EPG, volume) so stale fields
    /// never leak into non-live views.
    pub fn apply_update(&mut self, update: RemoteControlStatusUpdate) {
        let next_portal = update.portal.unwrap_or(self.portal);
        let next_is_live = update.is_live_view.unwrap_or(self.is_live_view);

        if !next_is_live {
            *self = Self {
                portal: next_portal,
                is_live_view: false,
                channel_name: None,
                channel_number: None,
                epg_title: None,
                epg_time_range: None,
                epg_start: None,
                epg_end: None,
                supports_volume: false,
                volume: None,
                muted: None,
                updated_at: Some(now_iso8601_utc()),
            };
            return;
        }

        self.portal = next_portal;
        self.is_live_view = true;
        if let Some(name) = update.channel_name {
            self.channel_name = Some(name);
        }
        if let Some(num) = update.channel_number {
            self.channel_number = Some(num);
        }
        if let Some(title) = update.epg_title {
            self.epg_title = Some(title);
        }
        if let Some(range) = update.epg_time_range {
            self.epg_time_range = Some(range);
        }
        if let Some(start) = update.epg_start {
            self.epg_start = Some(start);
        }
        if let Some(end) = update.epg_end {
            self.epg_end = Some(end);
        }
        if let Some(supports) = update.supports_volume {
            self.supports_volume = supports;
        }
        if let Some(vol) = update.volume {
            self.volume = Some(vol);
        }
        if let Some(muted) = update.muted {
            self.muted = Some(muted);
        }
        self.updated_at = Some(now_iso8601_utc());
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum RemoteCommand {
    ChannelUp,
    ChannelDown,
    ChannelSelectNumber { number: u32 },
    VolumeUp,
    VolumeDown,
    VolumeToggleMute,
}

pub(crate) fn now_iso8601_utc() -> String {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let total_secs = dur.as_secs();
    let millis = dur.subsec_millis();
    let days = (total_secs / 86_400) as i64;
    let rem = (total_secs % 86_400) as u32;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

// Howard Hinnant's civil-from-days algorithm (UTC epoch 1970-01-01).
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}
