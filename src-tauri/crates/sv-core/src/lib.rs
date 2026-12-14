//! Core StreamVault domain models, security guards, redaction, and Win32 process helpers.

pub mod error;
pub mod host_guard;
pub mod models;
pub mod pin_hash;
pub mod redact;
pub mod search_fold;
pub mod url_safety;
pub mod win_process;

pub use error::{AppError, MediaToolError, MediaToolKind};
pub use host_guard::{
    build_host_connectivity_fast_fail_message, portal_endpoint_key, HostConnectivityCheck,
    HostConnectivityGuard, HostFailureKind, HostRequestToken, FAILURE_THRESHOLD,
    FAILURE_WINDOW_MS, OPEN_DURATION_MS,
};
pub use models::*;
pub use pin_hash::{hash_pin, is_valid_pin, verify_pin};
pub use redact::{is_sensitive_key, redact_error, redact_url, redact_value, REDACTED_VALUE};
pub use search_fold::fold_search_text;
pub use url_safety::{
    assert_ip_allowed, assert_redirect_url_allowed, assert_remote_url_allowed,
    assert_remote_url_allowed_with_resolver, is_local_hostname, is_private_or_reserved_ip,
    UrlSafetyPolicy,
};
pub use win_process::{configure_no_window, WinJobGuard, CREATE_NO_WINDOW};

pub fn crate_name() -> &'static str {
    "sv-core"
}
