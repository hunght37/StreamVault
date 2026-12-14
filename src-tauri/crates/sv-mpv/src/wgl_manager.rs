use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sv_core::AppError;
use tokio::sync::broadcast;

use crate::frame_ring::FrameSnapshot;
use crate::multiview::MultiviewRegistry;
use crate::power_save::PowerSaveGuard;
use crate::types::{
    CssBounds, LoadStreamRequest, MpvCommand, MpvSessionConfig, MpvSessionSnapshot,
};
use crate::wgl_session::WglOffscreenSession;

/// Manages WGL offscreen sessions + `MultiviewRegistry` (slots `1..=4`, <= 1 unmuted).
pub struct WglManager {
    sessions: Mutex<BTreeMap<String, WglOffscreenSession>>,
    multiview: Mutex<MultiviewRegistry>,
    tx: broadcast::Sender<MpvSessionSnapshot>,
    power_save: Arc<PowerSaveGuard>,
    next_id: AtomicU64,
}

impl WglManager {
    pub fn new(tx: broadcast::Sender<MpvSessionSnapshot>, power_save: Arc<PowerSaveGuard>) -> Self {
        Self {
            sessions: Mutex::new(BTreeMap::new()),
            multiview: Mutex::new(MultiviewRegistry::new()),
            tx,
            power_save,
            next_id: AtomicU64::new(1),
        }
    }

    pub fn create_wgl_session(
        &self,
        css_bounds: CssBounds,
        zoom_factor: f64,
        display_scale_factor: f64,
        config: MpvSessionConfig,
        multiview_slot: Option<u8>,
    ) -> Result<MpvSessionSnapshot, AppError> {
        let session_id = format!("wgl-{}", self.next_id.fetch_add(1, Ordering::Relaxed));
        let session = WglOffscreenSession::create(
            session_id.clone(),
            css_bounds,
            zoom_factor,
            display_scale_factor,
            config,
            self.tx.clone(),
            Some(Arc::clone(&self.power_save)),
        )?;
        let snapshot = session.snapshot();

        if let Some(slot) = multiview_slot {
            let mut mv = self
                .multiview
                .lock()
                .map_err(|_| AppError::internal("MultiviewRegistry lock poisoned"))?;
            mv.register_slot(slot, session_id.clone())?;
            if mv.active_audio_slot() != Some(slot) {
                let _ = session.command(&MpvCommand::SetMuted { muted: true });
            }
        }

        let mut guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("WglManager session lock poisoned"))?;
        guard.insert(session_id, session);
        Ok(snapshot)
    }

    pub fn set_audio_slot(&self, slot: Option<u8>) -> Result<(), AppError> {
        let updates = {
            let mut mv = self
                .multiview
                .lock()
                .map_err(|_| AppError::internal("MultiviewRegistry lock poisoned"))?;
            mv.set_audio_slot(slot)?
        };
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("WglManager session lock poisoned"))?;
        for (sid, muted) in updates {
            if let Some(session) = guard.get(&sid) {
                session.command(&MpvCommand::SetMuted { muted })?;
            }
        }
        Ok(())
    }

    pub fn latest_frame(&self, session_id: &str) -> Result<Option<FrameSnapshot>, AppError> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("WglManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("WGL session not found: {session_id}")))?;
        Ok(session.latest_frame())
    }

    pub fn load_stream(&self, session_id: &str, req: &LoadStreamRequest) -> Result<(), AppError> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("WglManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("WGL session not found: {session_id}")))?;
        session.load_stream(req)
    }

    pub fn set_bounds(
        &self,
        session_id: &str,
        css_bounds: CssBounds,
        zoom_factor: f64,
        display_scale_factor: f64,
    ) -> Result<u64, AppError> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("WglManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("WGL session not found: {session_id}")))?;
        Ok(session.resize(css_bounds, zoom_factor, display_scale_factor))
    }

    pub fn set_hidden(&self, session_id: &str, hidden: bool) -> Result<(), AppError> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("WglManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("WGL session not found: {session_id}")))?;
        session.set_visible(!hidden);
        Ok(())
    }

    pub fn command(&self, session_id: &str, cmd: &MpvCommand) -> Result<MpvSessionSnapshot, AppError> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| AppError::internal("WglManager session lock poisoned"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| AppError::not_found(format!("WGL session not found: {session_id}")))?;
        session.command(cmd)
    }

    pub fn dispose_session(&self, session_id: &str) -> Result<(), AppError> {
        if let Ok(mut mv) = self.multiview.lock() {
            mv.unregister_session(session_id);
        }
        let removed = {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|_| AppError::internal("WglManager session lock poisoned"))?;
            guard.remove(session_id)
        };
        if let Some(mut s) = removed {
            s.dispose();
        }
        Ok(())
    }

    pub fn dispose_all(&self) {
        if let Ok(mut mv) = self.multiview.lock() {
            mv.clear();
        }
        let drained: Vec<WglOffscreenSession> = {
            if let Ok(mut guard) = self.sessions.lock() {
                std::mem::take(&mut *guard).into_values().collect()
            } else {
                Vec::new()
            }
        };
        for mut session in drained {
            session.dispose();
        }
        self.power_save.set_active(false);
    }
}

impl Drop for WglManager {
    fn drop(&mut self) {
        self.dispose_all();
    }
}
