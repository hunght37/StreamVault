mod types;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::error::AppError;
pub use types::{
    build_host_connectivity_fast_fail_message, is_host_connectivity_guard_env_disabled,
    portal_endpoint_key, system_clock_ms, ClockFn, HostConnectivityCheck, HostFailureKind,
    HostRequestToken, FAILURE_THRESHOLD, FAILURE_WINDOW_MS, GUARD_DISABLED_ENV,
    OPEN_DURATION_MS,
};
use types::{ensure_state, HostState};

struct GuardInner {
    states: HashMap<String, HostState>,
    admission_id: u64,
}

pub struct HostConnectivityGuard {
    inner: Mutex<GuardInner>,
    enabled: AtomicBool,
    clock: ClockFn,
}

impl Default for HostConnectivityGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl HostConnectivityGuard {
    pub fn new() -> Self {
        Self::with_clock(Arc::new(system_clock_ms))
    }

    pub fn with_clock(clock: ClockFn) -> Self {
        Self {
            inner: Mutex::new(GuardInner {
                states: HashMap::new(),
                admission_id: 0,
            }),
            enabled: AtomicBool::new(true),
            clock,
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        let prev = self.enabled.swap(enabled, Ordering::SeqCst);
        if prev != enabled {
            if let Ok(mut inner) = self.inner.lock() {
                inner.states.clear();
            }
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst) && !is_host_connectivity_guard_env_disabled()
    }

    pub fn begin_request(&self, raw_url: &str) -> Result<Option<HostRequestToken>, AppError> {
        let Some(endpoint) = portal_endpoint_key(raw_url) else {
            return Ok(None);
        };
        match self.check(&endpoint) {
            HostConnectivityCheck::Allowed(token) => Ok(Some(token)),
            HostConnectivityCheck::Blocked {
                endpoint,
                retry_after_ms,
            } => Err(AppError::HostUnavailable {
                message: build_host_connectivity_fast_fail_message(&endpoint),
                endpoint,
                retry_after_ms,
            }),
        }
    }

    pub fn check(&self, endpoint: &str) -> HostConnectivityCheck {
        if !self.is_enabled() {
            return HostConnectivityCheck::Allowed(HostRequestToken {
                endpoint: endpoint.to_string(),
                epoch: 0,
                admission_id: 0,
                trial: false,
                trial_id: 0,
            });
        }

        let now = (self.clock)();
        let Ok(mut inner) = self.inner.lock() else {
            return HostConnectivityCheck::Allowed(HostRequestToken {
                endpoint: endpoint.to_string(),
                epoch: 0,
                admission_id: 0,
                trial: false,
                trial_id: 0,
            });
        };

        let (trial, epoch, trial_id) = {
            let state = ensure_state(&mut inner.states, endpoint, now);
            state.last_touched_at_ms = now;
            if state.open_until_ms > now {
                return HostConnectivityCheck::Blocked {
                    endpoint: endpoint.to_string(),
                    retry_after_ms: state.open_until_ms - now,
                };
            }
            let mut trial = false;
            if state.open_until_ms > 0 {
                if state.trial_in_flight {
                    return HostConnectivityCheck::Blocked {
                        endpoint: endpoint.to_string(),
                        retry_after_ms: 0,
                    };
                }
                state.trial_in_flight = true;
                state.trial_id += 1;
                trial = true;
            }
            (trial, state.epoch, state.trial_id)
        };

        inner.admission_id += 1;
        HostConnectivityCheck::Allowed(HostRequestToken {
            endpoint: endpoint.to_string(),
            epoch,
            admission_id: inner.admission_id,
            trial,
            trial_id: if trial { trial_id } else { 0 },
        })
    }

    pub fn observe(&self, endpoint: &str) -> HostRequestToken {
        let epoch = self
            .inner
            .lock()
            .ok()
            .and_then(|inner| inner.states.get(endpoint).map(|s| s.epoch))
            .unwrap_or(0);
        HostRequestToken {
            endpoint: endpoint.to_string(),
            epoch,
            admission_id: 0,
            trial: false,
            trial_id: 0,
        }
    }

    pub fn report_connected(&self, token: &HostRequestToken) {
        if !self.is_enabled() {
            return;
        }
        let now = (self.clock)();
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(state) = inner.states.get_mut(&token.endpoint) {
                state.consecutive_failures = 0;
                state.last_failure_at_ms = 0;
                state.last_touched_at_ms = now;
            }
        }
    }

    pub fn report_success(&self, token: &HostRequestToken) {
        let now = (self.clock)();
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let Some(state) = inner.states.get_mut(&token.endpoint) else {
            return;
        };
        if !self.is_enabled() {
            release_trial(state, token);
            return;
        }
        state.consecutive_failures = 0;
        state.last_failure_at_ms = 0;
        state.open_until_ms = 0;
        state.trial_in_flight = false;
        state.last_touched_at_ms = now;
    }

    pub fn report_failure(&self, token: &HostRequestToken, kind: HostFailureKind) {
        match kind {
            HostFailureKind::Responded => {
                self.report_success(token);
                return;
            }
            HostFailureKind::Inconclusive => {
                self.report_inconclusive(token);
                return;
            }
            HostFailureKind::TimedOut
            | HostFailureKind::ConnectRefused
            | HostFailureKind::DnsError
            | HostFailureKind::Unreachable
            | HostFailureKind::Aborted => {}
        }

        let now = (self.clock)();
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let latest_admission_id = inner.admission_id;
        let Some(state) = inner.states.get_mut(&token.endpoint) else {
            return;
        };
        if !self.is_enabled() || state.epoch != token.epoch {
            release_trial(state, token);
            return;
        }

        let was_trial = owns_trial(state, token);
        if was_trial {
            state.trial_in_flight = false;
        }
        state.last_touched_at_ms = now;

        if state.consecutive_failures > 0
            && now.saturating_sub(state.last_failure_at_ms) > FAILURE_WINDOW_MS
        {
            state.consecutive_failures = 0;
        }

        let mut counted = false;
        if state.consecutive_failures == 0 || token.admission_id > state.last_failure_admission_id {
            state.consecutive_failures += 1;
            state.last_failure_at_ms = now;
            state.last_failure_admission_id = latest_admission_id;
            counted = true;
        }

        if was_trial || (counted && state.consecutive_failures >= FAILURE_THRESHOLD) {
            state.open_until_ms = now + OPEN_DURATION_MS;
        }
    }

    pub fn report_inconclusive(&self, token: &HostRequestToken) {
        let now = (self.clock)();
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(state) = inner.states.get_mut(&token.endpoint) {
                release_trial(state, token);
                state.last_touched_at_ms = now;
            }
        }
    }

    pub fn reset(&self, endpoint: &str) {
        let now = (self.clock)();
        if let Ok(mut inner) = self.inner.lock() {
            let state = ensure_state(&mut inner.states, endpoint, now);
            state.consecutive_failures = 0;
            state.last_failure_at_ms = 0;
            state.open_until_ms = 0;
            state.trial_in_flight = false;
            state.epoch += 1;
            state.last_touched_at_ms = now;
        }
    }

    pub fn reset_url(&self, raw_url: &str) -> bool {
        let Some(endpoint) = portal_endpoint_key(raw_url) else {
            return false;
        };
        self.reset(&endpoint);
        true
    }

    pub fn clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.states.clear();
        }
    }
}

fn owns_trial(state: &HostState, token: &HostRequestToken) -> bool {
    token.trial
        && state.trial_in_flight
        && state.epoch == token.epoch
        && state.trial_id == token.trial_id
}

fn release_trial(state: &mut HostState, token: &HostRequestToken) {
    if owns_trial(state, token) {
        state.trial_in_flight = false;
    }
}
