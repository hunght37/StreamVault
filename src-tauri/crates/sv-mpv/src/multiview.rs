use std::collections::BTreeMap;

use sv_core::AppError;

pub const MAX_MULTIVIEW_SLOTS: u8 = 4;

/// Tracks Multiview slots `1..=4` and enforces at most ONE unmuted audio slot at any time.
#[derive(Debug, Default)]
pub struct MultiviewRegistry {
    slots: BTreeMap<u8, String>,
    audio_slot: Option<u8>,
}

impl MultiviewRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_slot(&mut self, slot: u8, session_id: String) -> Result<(), AppError> {
        if !(1..=MAX_MULTIVIEW_SLOTS).contains(&slot) {
            return Err(AppError::validation(format!(
                "Multiview slot must be in 1..={MAX_MULTIVIEW_SLOTS}, got {slot}"
            )));
        }
        self.slots.insert(slot, session_id);
        Ok(())
    }

    pub fn unregister_slot(&mut self, slot: u8) -> Option<String> {
        let removed = self.slots.remove(&slot);
        if self.audio_slot == Some(slot) {
            self.audio_slot = None;
        }
        removed
    }

    pub fn unregister_session(&mut self, session_id: &str) {
        let target = self
            .slots
            .iter()
            .find(|(_, sid)| sid.as_str() == session_id)
            .map(|(slot, _)| *slot);
        if let Some(slot) = target {
            self.unregister_slot(slot);
        }
    }

    /// Selects the single unmuted audio slot (`Some(1..=4)`) or mutes all slots (`None`).
    /// Returns `(session_id, muted)` updates for all registered slots.
    pub fn set_audio_slot(&mut self, slot: Option<u8>) -> Result<Vec<(String, bool)>, AppError> {
        if let Some(s) = slot {
            if !(1..=MAX_MULTIVIEW_SLOTS).contains(&s) {
                return Err(AppError::validation(format!(
                    "Multiview audio slot must be in 1..={MAX_MULTIVIEW_SLOTS}, got {s}"
                )));
            }
            if !self.slots.contains_key(&s) {
                return Err(AppError::not_found(format!(
                    "Multiview slot {s} has no active session"
                )));
            }
        }
        self.audio_slot = slot;
        Ok(self
            .slots
            .iter()
            .map(|(s, sid)| (sid.clone(), Some(*s) != self.audio_slot))
            .collect())
    }

    pub fn active_audio_slot(&self) -> Option<u8> {
        self.audio_slot
    }

    pub fn session_for_slot(&self, slot: u8) -> Option<&str> {
        self.slots.get(&slot).map(String::as_str)
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.audio_slot = None;
    }
}
