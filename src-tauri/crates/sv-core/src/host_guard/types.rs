use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use url::{Origin, Url};

pub const GUARD_DISABLED_ENV: &str = "STREAMVAULT_DISABLE_CONNECTIVITY_GUARD";
pub const FAILURE_THRESHOLD: u32 = 2;
pub const OPEN_DURATION_MS: u64 = 30_000;
pub const FAILURE_WINDOW_MS: u64 = 120_000;
pub(crate) const IDLE_TTL_MS: u64 = 600_000;
pub(crate) const MAX_TRACKED_HOSTS: usize = 256;

pub type ClockFn = Arc<dyn Fn() -> u64 + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostFailureKind {
    TimedOut,
    ConnectRefused,
    DnsError,
    Unreachable,
    Aborted,
    Responded,
    Inconclusive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRequestToken {
    pub endpoint: String,
    pub epoch: u64,
    pub admission_id: u64,
    pub trial: bool,
    pub trial_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostConnectivityCheck {
    Allowed(HostRequestToken),
    Blocked {
        endpoint: String,
        retry_after_ms: u64,
    },
}

#[derive(Debug, Default)]
pub(crate) struct HostState {
    pub consecutive_failures: u32,
    pub last_failure_at_ms: u64,
    pub last_failure_admission_id: u64,
    pub open_until_ms: u64,
    pub trial_in_flight: bool,
    pub trial_id: u64,
    pub epoch: u64,
    pub last_touched_at_ms: u64,
}

pub fn system_clock_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn is_host_connectivity_guard_env_disabled() -> bool {
    std::env::var(GUARD_DISABLED_ENV)
        .ok()
        .map(|v| {
            let trimmed = v.trim();
            trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
        })
        .unwrap_or(false)
}

pub fn portal_endpoint_key(raw_url: &str) -> Option<String> {
    let parsed = Url::parse(raw_url.trim()).ok()?;
    match parsed.origin() {
        Origin::Tuple(_, _, _) => Some(parsed.origin().ascii_serialization()),
        Origin::Opaque(_) => None,
    }
}

pub fn build_host_connectivity_fast_fail_message(endpoint: &str) -> String {
    format!("Portal {endpoint} is not responding; skipped after repeated connection failures")
}

pub(crate) fn ensure_state<'a>(
    states: &'a mut std::collections::HashMap<String, HostState>,
    endpoint: &str,
    now: u64,
) -> &'a mut HostState {
    if !states.contains_key(endpoint) {
        states.retain(|_, s| {
            !(now.saturating_sub(s.last_touched_at_ms) > IDLE_TTL_MS
                && s.open_until_ms <= now
                && !s.trial_in_flight)
        });
        while states.len() >= MAX_TRACKED_HOSTS {
            if let Some(oldest_key) = states
                .iter()
                .min_by_key(|(_, s)| s.last_touched_at_ms)
                .map(|(k, _)| k.clone())
            {
                states.remove(&oldest_key);
            } else {
                break;
            }
        }
        states.insert(
            endpoint.to_string(),
            HostState {
                last_touched_at_ms: now,
                ..HostState::default()
            },
        );
    }
    states.entry(endpoint.to_string()).or_default()
}
