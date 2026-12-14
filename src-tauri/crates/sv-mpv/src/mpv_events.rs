use std::ffi::{c_char, c_int};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sv_core::redact_error;
use tokio::sync::broadcast;

use crate::ffi::{
    cstr_opt, error_message, mpv_event, mpv_event_end_file, mpv_event_log_message,
    mpv_event_property, mpv_handle, mpv_node, mpv_observe_property, mpv_wait_event,
    MPV_END_FILE_REASON_EOF, MPV_END_FILE_REASON_ERROR, MPV_END_FILE_REASON_STOP,
    MPV_EVENT_END_FILE, MPV_EVENT_FILE_LOADED, MPV_EVENT_LOG_MESSAGE, MPV_EVENT_NONE,
    MPV_EVENT_PROPERTY_CHANGE, MPV_EVENT_SHUTDOWN, MPV_EVENT_START_FILE,
    MPV_EVENT_VIDEO_RECONFIG, MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG, MPV_FORMAT_INT64,
    MPV_FORMAT_NODE, MPV_FORMAT_STRING, MPV_LOG_LEVEL_FATAL,
};
use crate::mpv_node::{parse_chapter_list, parse_track_list};
use crate::power_save::PowerSaveGuard;
use crate::types::{
    MpvErrorOrigin, MpvReconnectInfo, MpvSessionSnapshot, MpvSessionStatus, MpvStreamStats,
};

const SNAPSHOT_THROTTLE: Duration = Duration::from_millis(120);

pub struct HandlePtr(pub *mut mpv_handle);
unsafe impl Send for HandlePtr {}
unsafe impl Sync for HandlePtr {}

pub fn observe_standard_properties(h: *mut mpv_handle) {
    let props: [(&str, c_int); 29] = [
        ("pause", MPV_FORMAT_FLAG),
        ("core-idle", MPV_FORMAT_FLAG),
        ("idle-active", MPV_FORMAT_FLAG),
        ("eof-reached", MPV_FORMAT_FLAG),
        ("time-pos", MPV_FORMAT_DOUBLE),
        ("duration", MPV_FORMAT_DOUBLE),
        ("volume", MPV_FORMAT_DOUBLE),
        ("mute", MPV_FORMAT_FLAG),
        ("speed", MPV_FORMAT_DOUBLE),
        ("video-aspect-override", MPV_FORMAT_STRING),
        ("deinterlace", MPV_FORMAT_FLAG),
        ("brightness", MPV_FORMAT_INT64),
        ("contrast", MPV_FORMAT_INT64),
        ("saturation", MPV_FORMAT_INT64),
        ("gamma", MPV_FORMAT_INT64),
        ("hue", MPV_FORMAT_INT64),
        ("track-list", MPV_FORMAT_NODE),
        ("chapter-list", MPV_FORMAT_NODE),
        ("estimated-vf-fps", MPV_FORMAT_DOUBLE),
        ("video-bitrate", MPV_FORMAT_DOUBLE),
        ("audio-bitrate", MPV_FORMAT_DOUBLE),
        ("video-format", MPV_FORMAT_STRING),
        ("audio-codec-name", MPV_FORMAT_STRING),
        ("audio-params/channels", MPV_FORMAT_STRING),
        ("audio-params/samplerate", MPV_FORMAT_INT64),
        ("file-format", MPV_FORMAT_STRING),
        ("demuxer-cache-duration", MPV_FORMAT_DOUBLE),
        ("frame-drop-count", MPV_FORMAT_INT64),
        ("decoder-frame-drop-count", MPV_FORMAT_INT64),
    ];
    for (name, fmt) in props {
        if let Ok(c) = std::ffi::CString::new(name) {
            // SAFETY: `h` is initialized and `c` is NUL-terminated.
            unsafe { mpv_observe_property(h, 0, c.as_ptr(), fmt) };
        }
    }
}

pub fn run_event_loop(
    handle: HandlePtr,
    snapshot: Arc<Mutex<MpvSessionSnapshot>>,
    tx: broadcast::Sender<MpvSessionSnapshot>,
    stop_flag: Arc<AtomicBool>,
    power_save: Option<Arc<PowerSaveGuard>>,
    auto_reconnect: bool,
) {
    let mut last_emit = Instant::now() - SNAPSHOT_THROTTLE;
    let mut dirty = false;
    let mut frame_drops: i64 = 0;
    let mut decoder_drops: i64 = 0;
    let mut reconnect_attempt: u32 = 0;

    while !stop_flag.load(Ordering::Acquire) {
        // SAFETY: Single dedicated event-loop thread calling `mpv_wait_event`.
        let ev_ptr: *mut mpv_event = unsafe { mpv_wait_event(handle.0, 0.1) };
        if ev_ptr.is_null() {
            continue;
        }
        let ev = unsafe { &*ev_ptr };
        match ev.event_id {
            MPV_EVENT_NONE => {}
            MPV_EVENT_SHUTDOWN => break,
            MPV_EVENT_START_FILE => {
                if let Ok(mut snap) = snapshot.lock() {
                    snap.status = MpvSessionStatus::Loading;
                    snap.error = None;
                    snap.error_origin = None;
                    if !auto_reconnect {
                        reconnect_attempt = 0;
                        snap.reconnect = None;
                    }
                    dirty = true;
                }
            }
            MPV_EVENT_FILE_LOADED | MPV_EVENT_VIDEO_RECONFIG => {
                if let Ok(mut snap) = snapshot.lock() {
                    if snap.status == MpvSessionStatus::Loading {
                        snap.status = MpvSessionStatus::Playing;
                    }
                    reconnect_attempt = 0;
                    snap.reconnect = None;
                    dirty = true;
                }
            }
            MPV_EVENT_END_FILE if !ev.data.is_null() => {
                let end = unsafe { &*(ev.data as *const mpv_event_end_file) };
                if let Ok(mut snap) = snapshot.lock() {
                    reconnect_attempt = 0;
                    snap.reconnect = None;
                    match end.reason {
                        MPV_END_FILE_REASON_EOF => snap.status = MpvSessionStatus::Ended,
                        MPV_END_FILE_REASON_STOP => snap.status = MpvSessionStatus::Idle,
                        MPV_END_FILE_REASON_ERROR => {
                            snap.status = MpvSessionStatus::Error;
                            snap.error = Some(redact_error(&error_message(end.error)));
                            snap.error_origin = Some(MpvErrorOrigin::Playback);
                        }
                        _ => {}
                    }
                    dirty = true;
                }
            }
            MPV_EVENT_LOG_MESSAGE if !ev.data.is_null() => {
                let msg = unsafe { &*(ev.data as *const mpv_event_log_message) };
                if msg.log_level <= MPV_LOG_LEVEL_FATAL {
                    if let (Ok(mut snap), Some(txt)) =
                        (snapshot.lock(), unsafe { cstr_opt(msg.text) })
                    {
                        snap.error = Some(redact_error(&txt));
                        snap.error_origin = Some(MpvErrorOrigin::Engine);
                        dirty = true;
                    }
                } else if auto_reconnect {
                    if let Some(txt) = unsafe { cstr_opt(msg.text) } {
                        if let Some(delay_ms) = parse_lavf_reconnect_delay_ms(&txt) {
                            reconnect_attempt = reconnect_attempt.saturating_add(1);
                            let now_ms = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(0);
                            if let Ok(mut snap) = snapshot.lock() {
                                snap.reconnect = Some(MpvReconnectInfo {
                                    attempt: reconnect_attempt,
                                    max_attempts: 5,
                                    next_attempt_at_ms: now_ms.saturating_add(delay_ms),
                                });
                                dirty = true;
                            }
                        }
                    }
                }
            }
            MPV_EVENT_PROPERTY_CHANGE if !ev.data.is_null() => {
                let prop = unsafe { &*(ev.data as *const mpv_event_property) };
                if let Some(name) = unsafe { cstr_opt(prop.name) } {
                    if let Ok(mut snap) = snapshot.lock() {
                        // SAFETY: `prop` is valid for the duration of this event iteration.
                        unsafe {
                            apply_property_change(
                                &mut snap,
                                &name,
                                prop,
                                &mut frame_drops,
                                &mut decoder_drops,
                            );
                        }
                        dirty = true;
                    }
                }
            }
            _ => {}
        }

        if let Some(ps) = &power_save {
            if let Ok(snap) = snapshot.lock() {
                ps.set_active(snap.status == MpvSessionStatus::Playing);
            }
        }

        if dirty && last_emit.elapsed() >= SNAPSHOT_THROTTLE {
            if let Ok(snap) = snapshot.lock() {
                let _ = tx.send(snap.clone());
                last_emit = Instant::now();
                dirty = false;
            }
        }
    }
}

unsafe fn apply_property_change(
    snap: &mut MpvSessionSnapshot,
    name: &str,
    prop: &mpv_event_property,
    frame_drops: &mut i64,
    decoder_drops: &mut i64,
) {
    let data = prop.data;
    if data.is_null() {
        return;
    }
    match (name, prop.format) {
        ("pause", MPV_FORMAT_FLAG) => {
            let paused = *(data as *const c_int) != 0;
            if paused && snap.status == MpvSessionStatus::Playing {
                snap.status = MpvSessionStatus::Paused;
            } else if !paused && snap.status == MpvSessionStatus::Paused {
                snap.status = MpvSessionStatus::Playing;
            }
        }
        ("idle-active", MPV_FORMAT_FLAG) => {
            let idle = *(data as *const c_int) != 0;
            if idle
                && snap.status != MpvSessionStatus::Error
                && snap.status != MpvSessionStatus::Ended
            {
                snap.status = MpvSessionStatus::Idle;
            }
        }
        ("eof-reached", MPV_FORMAT_FLAG) if *(data as *const c_int) != 0 => {
            snap.status = MpvSessionStatus::Ended;
        }
        ("time-pos", MPV_FORMAT_DOUBLE) => {
            let val = *(data as *const f64);
            if val.is_finite() && val >= 0.0 {
                snap.position_seconds = val;
            }
        }
        ("duration", MPV_FORMAT_DOUBLE) => {
            let val = *(data as *const f64);
            snap.duration_seconds = (val.is_finite() && val >= 0.0).then_some(val);
        }
        ("volume", MPV_FORMAT_DOUBLE) => {
            snap.volume = (*(data as *const f64)).clamp(0.0, 100.0);
        }
        ("mute", MPV_FORMAT_FLAG) => snap.muted = *(data as *const c_int) != 0,
        ("speed", MPV_FORMAT_DOUBLE) => snap.playback_speed = *(data as *const f64),
        ("video-aspect-override", MPV_FORMAT_STRING) => {
            if let Some(s) = cstr_opt(*(data as *const *const c_char)) {
                snap.aspect_override = s;
            }
        }
        ("deinterlace", MPV_FORMAT_FLAG) => snap.deinterlace = *(data as *const c_int) != 0,
        ("brightness", MPV_FORMAT_INT64) => {
            snap.picture_adjustments.brightness = *(data as *const i64) as i32;
        }
        ("contrast", MPV_FORMAT_INT64) => {
            snap.picture_adjustments.contrast = *(data as *const i64) as i32;
        }
        ("saturation", MPV_FORMAT_INT64) => {
            snap.picture_adjustments.saturation = *(data as *const i64) as i32;
        }
        ("gamma", MPV_FORMAT_INT64) => {
            snap.picture_adjustments.gamma = *(data as *const i64) as i32;
        }
        ("hue", MPV_FORMAT_INT64) => {
            snap.picture_adjustments.hue = *(data as *const i64) as i32;
        }
        ("track-list", MPV_FORMAT_NODE) => {
            let (audio, sel_a, subs, sel_s) = parse_track_list(&*(data as *const mpv_node));
            snap.audio_tracks = audio;
            snap.selected_audio_track_id = sel_a;
            snap.subtitle_tracks = subs;
            snap.selected_subtitle_track_id = sel_s;
        }
        ("chapter-list", MPV_FORMAT_NODE) => {
            snap.chapters = parse_chapter_list(&*(data as *const mpv_node));
        }
        _ => apply_stat_property(snap, name, prop, frame_drops, decoder_drops),
    }
}

unsafe fn apply_stat_property(
    snap: &mut MpvSessionSnapshot,
    name: &str,
    prop: &mpv_event_property,
    frame_drops: &mut i64,
    decoder_drops: &mut i64,
) {
    let stats = snap.stats.get_or_insert_with(MpvStreamStats::default);
    let data = prop.data;
    match (name, prop.format) {
        ("estimated-vf-fps", MPV_FORMAT_DOUBLE) => {
            let v = *(data as *const f64);
            stats.fps = v.is_finite().then_some(v);
        }
        ("video-bitrate", MPV_FORMAT_DOUBLE) => {
            let v = *(data as *const f64);
            stats.video_bitrate_bps = v.is_finite().then_some(v);
        }
        ("audio-bitrate", MPV_FORMAT_DOUBLE) => {
            let v = *(data as *const f64);
            stats.audio_bitrate_bps = v.is_finite().then_some(v);
        }
        ("video-format", MPV_FORMAT_STRING) => {
            stats.video_codec = cstr_opt(*(data as *const *const c_char));
        }
        ("audio-codec-name", MPV_FORMAT_STRING) => {
            stats.audio_codec = cstr_opt(*(data as *const *const c_char));
        }
        ("audio-params/channels", MPV_FORMAT_STRING) => {
            stats.audio_channels = cstr_opt(*(data as *const *const c_char));
        }
        ("audio-params/samplerate", MPV_FORMAT_INT64) => {
            stats.audio_sample_rate_hz = Some(*(data as *const i64));
        }
        ("file-format", MPV_FORMAT_STRING) => {
            stats.container = cstr_opt(*(data as *const *const c_char));
        }
        ("demuxer-cache-duration", MPV_FORMAT_DOUBLE) => {
            let v = *(data as *const f64);
            stats.buffered_ahead_seconds = v.is_finite().then_some(v);
        }
        ("frame-drop-count", MPV_FORMAT_INT64) => {
            *frame_drops = *(data as *const i64);
            stats.dropped_frames = Some(*frame_drops + *decoder_drops);
        }
        ("decoder-frame-drop-count", MPV_FORMAT_INT64) => {
            *decoder_drops = *(data as *const i64);
            stats.dropped_frames = Some(*frame_drops + *decoder_drops);
        }
        _ => {}
    }
}

fn parse_lavf_reconnect_delay_ms(msg: &str) -> Option<u64> {
    let lower = msg.to_ascii_lowercase();
    if !lower.contains("will reconnect") {
        return None;
    }
    let seconds = lower
        .split(" in ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|num| num.parse::<u64>().ok())
        .unwrap_or(1)
        .min(5);
    Some(seconds.saturating_mul(1000))
}
