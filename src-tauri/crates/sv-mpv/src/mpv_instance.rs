use std::ffi::{c_char, c_int, CString};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use sv_core::{redact_url, AppError};
use tokio::sync::broadcast;

use crate::ffi::{
    error_message, mpv_command, mpv_create, mpv_handle, mpv_initialize, mpv_request_log_messages,
    mpv_result, mpv_set_option, mpv_set_option_string, mpv_set_property,
    mpv_set_property_string, mpv_terminate_destroy, mpv_wakeup, MPV_FORMAT_DOUBLE,
    MPV_FORMAT_FLAG, MPV_FORMAT_INT64,
};
use crate::mpv_events::{observe_standard_properties, run_event_loop, HandlePtr};
use crate::options::{
    build_session_init_options_with_reconnect, build_tls_options, merge_and_format_http_headers,
    resolve_cacert_path,
};
use crate::power_save::PowerSaveGuard;
use crate::types::{
    LoadStreamRequest, MpvCommand, MpvSessionConfig, MpvSessionSnapshot, MpvSessionStatus,
};

pub struct MpvCore {
    handle: HandlePtr,
    snapshot: Arc<Mutex<MpvSessionSnapshot>>,
    tx: broadcast::Sender<MpvSessionSnapshot>,
    power_save: Option<Arc<PowerSaveGuard>>,
    cacert_path: Option<PathBuf>,
    trusted_hosts: Vec<String>,
    auto_reconnect: bool,
    stop_flag: Arc<AtomicBool>,
    event_thread: Option<JoinHandle<()>>,
}

impl MpvCore {
    pub fn create_hwnd(
        session_id: String,
        hwnd_raw: isize,
        config: &MpvSessionConfig,
        tx: broadcast::Sender<MpvSessionSnapshot>,
        power_save: Option<Arc<PowerSaveGuard>>,
    ) -> Result<Self, AppError> {
        let mut base = vec![
            ("vo".to_string(), "gpu".to_string()),
            ("wid".to_string(), hwnd_raw.to_string()),
            ("idle".to_string(), "yes".to_string()),
            ("keep-open".to_string(), "yes".to_string()),
            ("osc".to_string(), "no".to_string()),
            ("osd-level".to_string(), "0".to_string()),
            ("input-default-bindings".to_string(), "no".to_string()),
            ("input-vo-keyboard".to_string(), "no".to_string()),
        ];
        if !config.title.trim().is_empty() {
            base.push(("title".to_string(), config.title.clone()));
        }
        Self::create_with_base_options(session_id, base, config, tx, power_save)
    }

    pub fn create_libmpv_render(
        session_id: String,
        config: &MpvSessionConfig,
        tx: broadcast::Sender<MpvSessionSnapshot>,
        power_save: Option<Arc<PowerSaveGuard>>,
    ) -> Result<Self, AppError> {
        let base = vec![
            ("vo".to_string(), "libmpv".to_string()),
            ("idle".to_string(), "yes".to_string()),
            ("keep-open".to_string(), "yes".to_string()),
            ("osc".to_string(), "no".to_string()),
            ("osd-level".to_string(), "0".to_string()),
            ("video-timing-offset".to_string(), "0".to_string()),
        ];
        Self::create_with_base_options(session_id, base, config, tx, power_save)
    }

    fn create_with_base_options(
        session_id: String,
        base_options: Vec<(String, String)>,
        config: &MpvSessionConfig,
        tx: broadcast::Sender<MpvSessionSnapshot>,
        power_save: Option<Arc<PowerSaveGuard>>,
    ) -> Result<Self, AppError> {
        // SAFETY: `mpv_create` allocates an uninitialized mpv_handle.
        let raw = unsafe { mpv_create() };
        if raw.is_null() {
            return Err(AppError::internal(
                "mpv_create() failed (ensure LC_NUMERIC is C)",
            ));
        }

        let cacert_path = resolve_cacert_path(config.cacert_override.as_deref());
        let (init_opts, filtered) = build_session_init_options_with_reconnect(
            config.hwdec.as_deref(),
            cacert_path.as_deref(),
            config.extra_options.as_deref(),
            config.auto_reconnect,
        );

        let mut rejected_keys = filtered.rejected_forbidden;
        for (key, val) in base_options.into_iter().chain(init_opts.into_iter()) {
            if set_option_str(raw, &key, &val).is_err() && !rejected_keys.contains(&key) {
                rejected_keys.push(key);
            }
        }

        let init_vol = config.initial_volume.clamp(0.0, 100.0);
        let _ = set_option_f64(raw, "volume", init_vol);

        // SAFETY: `raw` is a valid uninitialized mpv_handle.
        let init_code = unsafe { mpv_initialize(raw) };
        if init_code < 0 {
            unsafe { mpv_terminate_destroy(raw) };
            return Err(AppError::internal(format!(
                "mpv_initialize() failed: {} ({init_code})",
                error_message(init_code)
            )));
        }

        let log_min = if config.auto_reconnect {
            "warn"
        } else {
            "error"
        };
        if let Ok(log_level) = CString::new(log_min) {
            unsafe { mpv_request_log_messages(raw, log_level.as_ptr()) };
        }
        observe_standard_properties(raw);

        let mut initial = MpvSessionSnapshot::initial(session_id, config.title.clone(), init_vol);
        initial.rejected_option_keys = rejected_keys;
        let snapshot = Arc::new(Mutex::new(initial));
        let stop_flag = Arc::new(AtomicBool::new(false));

        let thread_snap = Arc::clone(&snapshot);
        let thread_tx = tx.clone();
        let thread_stop = Arc::clone(&stop_flag);
        let thread_power = power_save.clone();
        let auto_reconnect = config.auto_reconnect;
        let event_handle = HandlePtr(raw);

        let event_thread = thread::Builder::new()
            .name("sv-mpv-events".to_string())
            .spawn(move || {
                run_event_loop(
                    event_handle,
                    thread_snap,
                    thread_tx,
                    thread_stop,
                    thread_power,
                    auto_reconnect,
                );
            })
            .map_err(|e| {
                unsafe { mpv_terminate_destroy(raw) };
                AppError::io(format!("Failed to spawn mpv event thread: {e}"))
            })?;

        Ok(Self {
            handle: HandlePtr(raw),
            snapshot,
            tx,
            power_save,
            cacert_path,
            trusted_hosts: config.trusted_insecure_tls_hosts.clone(),
            auto_reconnect,
            stop_flag,
            event_thread: Some(event_thread),
        })
    }

    pub fn raw_handle(&self) -> *mut mpv_handle {
        self.handle.0
    }

    pub fn auto_reconnect(&self) -> bool {
        self.auto_reconnect
    }

    pub fn load_stream(&self, req: &LoadStreamRequest) -> Result<(), AppError> {
        let trimmed = req.stream_url.trim();
        if trimmed.is_empty() {
            return Err(AppError::validation("Stream URL must not be empty"));
        }

        let mut merged_hosts = self.trusted_hosts.clone();
        for host in &req.trusted_insecure_tls_hosts {
            if !merged_hosts.iter().any(|h| h.eq_ignore_ascii_case(host)) {
                merged_hosts.push(host.clone());
            }
        }
        for (k, v) in build_tls_options(trimmed, &merged_hosts, self.cacert_path.as_deref()) {
            set_property_str(self.handle.0, k, &v)?;
        }

        let (merged_headers, header_fields) = merge_and_format_http_headers(
            req.user_agent.as_deref(),
            req.referer.as_deref(),
            req.origin.as_deref(),
            &req.headers,
        );
        if let Some(ua) = merged_headers.get("User-Agent") {
            let _ = set_property_str(self.handle.0, "user-agent", ua);
        }
        if let Some(ref_val) = merged_headers.get("Referer") {
            let _ = set_property_str(self.handle.0, "referrer", ref_val);
        }
        let _ = set_property_str(
            self.handle.0,
            "http-header-fields",
            &header_fields.unwrap_or_default(),
        );

        let start_str = req
            .start_time_seconds
            .filter(|s| s.is_finite() && *s > 0.0)
            .map(|s| format!("{s:.3}"))
            .unwrap_or_else(|| "none".to_string());
        let _ = set_property_str(self.handle.0, "start", &start_str);

        if let Ok(mut snap) = self.snapshot.lock() {
            snap.stream_url = redact_url(trimmed);
            if let Some(t) = &req.title {
                snap.title = t.clone();
            }
            snap.status = MpvSessionStatus::Loading;
            snap.error = None;
            snap.error_origin = None;
            snap.reconnect = None;
            let _ = self.tx.send(snap.clone());
        }

        run_command(self.handle.0, &["loadfile", trimmed, "replace"])?;
        let _ = set_property_flag(self.handle.0, "pause", false);
        Ok(())
    }

    pub fn execute_command(&self, cmd: &MpvCommand) -> Result<MpvSessionSnapshot, AppError> {
        let h = self.handle.0;
        match cmd {
            MpvCommand::Play => set_property_flag(h, "pause", false)?,
            MpvCommand::Pause => set_property_flag(h, "pause", true)?,
            MpvCommand::SetPaused { paused } => set_property_flag(h, "pause", *paused)?,
            MpvCommand::Seek { seconds } => {
                if !seconds.is_finite() {
                    return Err(AppError::validation("Seek target must be finite"));
                }
                run_command(h, &["seek", &format!("{:.3}", seconds.max(0.0)), "absolute"])?;
            }
            MpvCommand::SeekBy { delta_seconds } => {
                if !delta_seconds.is_finite() {
                    return Err(AppError::validation("Seek delta must be finite"));
                }
                run_command(h, &["seek", &format!("{delta_seconds:.3}"), "relative+exact"])?;
            }
            MpvCommand::SetVolume { volume } => {
                let clamped = volume.clamp(0.0, 100.0);
                set_property_f64(h, "volume", clamped)?;
                if let Ok(mut snap) = self.snapshot.lock() {
                    snap.volume = clamped;
                }
            }
            MpvCommand::SetMuted { muted } => {
                set_property_flag(h, "mute", *muted)?;
                if let Ok(mut snap) = self.snapshot.lock() {
                    snap.muted = *muted;
                }
            }
            MpvCommand::SetAudioTrack { track_id } => {
                let v = if *track_id <= 0 { "no".into() } else { track_id.to_string() };
                set_property_str(h, "aid", &v)?;
            }
            MpvCommand::SetSubtitleTrack { track_id } => {
                let v = if *track_id <= 0 { "no".into() } else { track_id.to_string() };
                set_property_str(h, "sid", &v)?;
            }
            MpvCommand::AddSubtitle { path } => {
                let trimmed = path.trim();
                if trimmed.is_empty() {
                    return Err(AppError::validation("Subtitle path must not be empty"));
                }
                run_command(h, &["sub-add", trimmed, "select"])?;
            }
            MpvCommand::SetSubtitleDelay { seconds } => {
                if !seconds.is_finite() {
                    return Err(AppError::validation("Subtitle delay must be finite"));
                }
                set_property_f64(h, "sub-delay", seconds.clamp(-600.0, 600.0))?;
            }
            MpvCommand::SetSpeed { speed } => {
                if !speed.is_finite() || *speed <= 0.0 {
                    return Err(AppError::validation("Speed must be positive"));
                }
                set_property_f64(h, "speed", speed.clamp(0.1, 8.0))?;
            }
            MpvCommand::SetAspect { aspect } => {
                let v = aspect.trim();
                set_property_str(h, "video-aspect-override", if v.is_empty() { "no" } else { v })?;
            }
            MpvCommand::SetVideoFit { mode } => {
                let panscan = if matches!(mode.trim(), "cover" | "fill") { 1.0 } else { 0.0 };
                set_property_f64(h, "panscan", panscan)?;
            }
            MpvCommand::SetDeinterlace { enabled } => set_property_flag(h, "deinterlace", *enabled)?,
            MpvCommand::SetPictureAdjustments { values } => {
                let c = values.clamped();
                set_property_i64(h, "brightness", i64::from(c.brightness))?;
                set_property_i64(h, "contrast", i64::from(c.contrast))?;
                set_property_i64(h, "saturation", i64::from(c.saturation))?;
                set_property_i64(h, "gamma", i64::from(c.gamma))?;
                set_property_i64(h, "hue", i64::from(c.hue))?;
            }
        }
        Ok(self.snapshot())
    }

    pub fn snapshot(&self) -> MpvSessionSnapshot {
        self.snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn shutdown(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if !self.handle.0.is_null() {
            unsafe { mpv_wakeup(self.handle.0) };
        }
        if let Some(join) = self.event_thread.take() {
            let _ = join.join();
        }
        if let Some(ps) = &self.power_save {
            ps.set_active(false);
        }
        if !self.handle.0.is_null() {
            unsafe { mpv_terminate_destroy(self.handle.0) };
            self.handle.0 = std::ptr::null_mut();
        }
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.status = MpvSessionStatus::Closed;
            let _ = self.tx.send(snap.clone());
        }
    }
}

impl Drop for MpvCore {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn set_option_str(h: *mut mpv_handle, key: &str, val: &str) -> Result<(), AppError> {
    let ck = CString::new(key).map_err(|_| AppError::validation("Invalid option key"))?;
    let cv = CString::new(val).map_err(|_| AppError::validation("Invalid option value"))?;
    mpv_result(unsafe { mpv_set_option_string(h, ck.as_ptr(), cv.as_ptr()) }, key)
}

fn set_option_f64(h: *mut mpv_handle, key: &str, mut val: f64) -> Result<(), AppError> {
    let ck = CString::new(key).map_err(|_| AppError::validation("Invalid option key"))?;
    let code = unsafe { mpv_set_option(h, ck.as_ptr(), MPV_FORMAT_DOUBLE, (&raw mut val).cast()) };
    mpv_result(code, key)
}

fn set_property_str(h: *mut mpv_handle, key: &str, val: &str) -> Result<(), AppError> {
    let ck = CString::new(key).map_err(|_| AppError::validation("Invalid property key"))?;
    let cv = CString::new(val).map_err(|_| AppError::validation("Invalid property value"))?;
    mpv_result(unsafe { mpv_set_property_string(h, ck.as_ptr(), cv.as_ptr()) }, key)
}

fn set_property_flag(h: *mut mpv_handle, key: &str, val: bool) -> Result<(), AppError> {
    let ck = CString::new(key).map_err(|_| AppError::validation("Invalid property key"))?;
    let mut flag: c_int = if val { 1 } else { 0 };
    let code = unsafe { mpv_set_property(h, ck.as_ptr(), MPV_FORMAT_FLAG, (&raw mut flag).cast()) };
    mpv_result(code, key)
}

fn set_property_f64(h: *mut mpv_handle, key: &str, mut val: f64) -> Result<(), AppError> {
    let ck = CString::new(key).map_err(|_| AppError::validation("Invalid property key"))?;
    let code = unsafe { mpv_set_property(h, ck.as_ptr(), MPV_FORMAT_DOUBLE, (&raw mut val).cast()) };
    mpv_result(code, key)
}

fn set_property_i64(h: *mut mpv_handle, key: &str, mut val: i64) -> Result<(), AppError> {
    let ck = CString::new(key).map_err(|_| AppError::validation("Invalid property key"))?;
    let code = unsafe { mpv_set_property(h, ck.as_ptr(), MPV_FORMAT_INT64, (&raw mut val).cast()) };
    mpv_result(code, key)
}

fn run_command(h: *mut mpv_handle, args: &[&str]) -> Result<(), AppError> {
    let cstrings: Vec<CString> = args
        .iter()
        .map(|s| CString::new(*s))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| AppError::validation("Command argument contains interior NUL byte"))?;
    let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|c| c.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    mpv_result(unsafe { mpv_command(h, ptrs.as_ptr()) }, "mpv_command")
}
