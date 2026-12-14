use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sv_core::AppError;
use tokio::sync::broadcast;

use crate::bounds::bounds_to_physical;
use crate::hwnd_host::{NativeHwndHost, ParentHwnd};
use crate::mpv_instance::MpvCore;
use crate::power_save::PowerSaveGuard;
use crate::types::{
    CssBounds, LoadStreamRequest, MpvCommand, MpvSessionConfig, MpvSessionSnapshot,
};

struct HwndSession {
    host: NativeHwndHost,
    core: MpvCore,
}

pub struct MpvManager {
    sessions: Mutex<HashMap<String, HwndSession>>,
    power_save: Arc<PowerSaveGuard>,
    tx: broadcast::Sender<MpvSessionSnapshot>,
    next_id: AtomicU64,
}

impl MpvManager {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(64);
        Self {
            sessions: Mutex::new(HashMap::new()),
            power_save: Arc::new(PowerSaveGuard::new()),
            tx,
            next_id: AtomicU64::new(1),
        }
    }

    pub fn subscribe_snapshots(&self) -> broadcast::Receiver<MpvSessionSnapshot> {
        self.tx.subscribe()
    }

    pub fn create_hwnd_session(
        &self,
        parent: ParentHwnd,
        css_bounds: CssBounds,
        zoom_factor: f64,
        display_scale_factor: f64,
        config: MpvSessionConfig,
    ) -> Result<MpvSessionSnapshot, AppError> {
        let physical = bounds_to_physical(css_bounds, zoom_factor, display_scale_factor);
        let id_num = self.next_id.fetch_add(1, Ordering::Relaxed);
        let session_id = format!("hwnd-{id_num}");

        let host = NativeHwndHost::new(parent, physical)?;
        let core = MpvCore::create_hwnd(
            session_id.clone(),
            host.hwnd_raw(),
            &config,
            self.tx.clone(),
            Some(Arc::clone(&self.power_save)),
        )?;
        let snapshot = core.snapshot();

        let mut guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("MpvManager session lock poisoned"))?;
        guard.insert(session_id, HwndSession { host, core });
        let _ = self.tx.send(snapshot.clone());
        Ok(snapshot)
    }

    pub fn load_stream(&self, session_id: &str, req: LoadStreamRequest) -> Result<(), AppError> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("MpvManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("MPV session not found: {session_id}")))?;
        session.core.load_stream(&req)
    }

    pub fn set_bounds(
        &self,
        session_id: &str,
        css_bounds: CssBounds,
        zoom_factor: f64,
        display_scale_factor: f64,
    ) -> Result<(), AppError> {
        let physical = bounds_to_physical(css_bounds, zoom_factor, display_scale_factor);
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("MpvManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("MPV session not found: {session_id}")))?;
        session.host.set_bounds(physical)
    }

    pub fn set_hidden(&self, session_id: &str, hidden: bool) -> Result<(), AppError> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("MpvManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("MPV session not found: {session_id}")))?;
        session.host.set_hidden(hidden)
    }

    pub fn command(
        &self,
        session_id: &str,
        cmd: MpvCommand,
    ) -> Result<MpvSessionSnapshot, AppError> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("MpvManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("MPV session not found: {session_id}")))?;
        session.core.execute_command(&cmd)
    }

    pub fn snapshot(&self, session_id: &str) -> Result<MpvSessionSnapshot, AppError> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("MpvManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("MPV session not found: {session_id}")))?;
        Ok(session.core.snapshot())
    }

    pub fn dispose_session(&self, session_id: &str) -> Result<(), AppError> {
        let removed = {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|_| AppError::internal("MpvManager session lock poisoned"))?;
            guard.remove(session_id)
        };
        if let Some(mut session) = removed {
            session.core.shutdown();
            session.host.destroy();
        }
        Ok(())
    }

    pub fn dispose_all(&self) {
        let drained: Vec<HwndSession> = {
            if let Ok(mut guard) = self.sessions.lock() {
                guard.drain().map(|(_, v)| v).collect()
            } else {
                Vec::new()
            }
        };
        for mut session in drained {
            session.core.shutdown();
            session.host.destroy();
        }
        self.power_save.set_active(false);
    }
}

impl Default for MpvManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MpvManager {
    fn drop(&mut self) {
        self.dispose_all();
    }
}
