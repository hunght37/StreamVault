use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use sv_core::error::AppError;
use sv_core::host_guard::{
    portal_endpoint_key, HostConnectivityCheck, HostConnectivityGuard, HostFailureKind,
    FAILURE_WINDOW_MS, OPEN_DURATION_MS,
};

fn test_guard() -> (HostConnectivityGuard, Arc<AtomicU64>) {
    let clock_ms = Arc::new(AtomicU64::new(1_000_000));
    let clock_ref = Arc::clone(&clock_ms);
    let guard = HostConnectivityGuard::with_clock(Arc::new(move || clock_ref.load(Ordering::SeqCst)));
    (guard, clock_ms)
}

#[test]
fn endpoint_key_separates_scheme_port_and_strips_credentials() {
    assert_eq!(
        portal_endpoint_key("http://user:pass@panel.example.test/player_api.php"),
        Some("http://panel.example.test".to_string())
    );
    assert_eq!(
        portal_endpoint_key("https://panel.example.test/player_api.php"),
        Some("https://panel.example.test".to_string())
    );
    assert_ne!(
        portal_endpoint_key("http://panel.example.test/a"),
        portal_endpoint_key("https://panel.example.test/a")
    );
    assert_eq!(portal_endpoint_key("file:///C:/foo.m3u"), None);
}

#[test]
fn trips_after_two_consecutive_failures_then_half_open_and_recovers() {
    let (guard, clock) = test_guard();
    let url = "http://panel.example.test:8080/player_api.php";

    // Failure 1
    let t1 = guard.begin_request(url).expect("allowed 1").expect("token 1");
    guard.report_failure(&t1, HostFailureKind::TimedOut);

    // Still closed after 1 failure
    clock.fetch_add(1_000, Ordering::SeqCst);
    let t2 = guard.begin_request(url).expect("allowed 2").expect("token 2");
    guard.report_failure(&t2, HostFailureKind::ConnectRefused);

    // Now open for 30s -> fast-fail
    let blocked = guard.begin_request(url);
    assert!(matches!(blocked, Err(AppError::HostUnavailable { .. })));

    // Advance 29s -> still open
    clock.fetch_add(OPEN_DURATION_MS - 1_000, Ordering::SeqCst);
    assert!(matches!(
        guard.begin_request(url),
        Err(AppError::HostUnavailable { .. })
    ));

    // Advance past 30s -> half-open admits exactly 1 trial
    clock.fetch_add(1_001, Ordering::SeqCst);
    let trial = guard.begin_request(url).expect("trial allowed").expect("trial token");
    assert!(trial.trial);

    // Concurrent second request while trial is in flight fast-fails
    assert!(matches!(
        guard.begin_request(url),
        Err(AppError::HostUnavailable { .. })
    ));

    // Trial fails -> re-opens for another 30s
    guard.report_failure(&trial, HostFailureKind::DnsError);
    assert!(matches!(
        guard.begin_request(url),
        Err(AppError::HostUnavailable { .. })
    ));

    // Advance 30s -> second trial succeeds -> closes breaker
    clock.fetch_add(OPEN_DURATION_MS + 1, Ordering::SeqCst);
    let trial2 = guard.begin_request(url).expect("trial2").expect("token");
    assert!(trial2.trial);
    guard.report_success(&trial2);

    let after = guard.begin_request(url).expect("closed").expect("token");
    assert!(!after.trial);
}

#[test]
fn concurrent_siblings_and_window_expiry_and_report_connected() {
    let (guard, clock) = test_guard();
    let endpoint = "http://panel.example.test";

    // Two concurrent requests admitted before any failure: only 1 failure counted
    let HostConnectivityCheck::Allowed(a) = guard.check(endpoint) else {
        panic!("expected allowed");
    };
    let HostConnectivityCheck::Allowed(b) = guard.check(endpoint) else {
        panic!("expected allowed");
    };
    guard.report_failure(&a, HostFailureKind::Unreachable);
    guard.report_failure(&b, HostFailureKind::Aborted);
    assert!(matches!(guard.check(endpoint), HostConnectivityCheck::Allowed(_)));

    // Failure outside 120s window resets streak
    clock.fetch_add(FAILURE_WINDOW_MS + 1, Ordering::SeqCst);
    let HostConnectivityCheck::Allowed(c) = guard.check(endpoint) else {
        panic!("expected allowed");
    };
    guard.report_failure(&c, HostFailureKind::TimedOut);
    assert!(matches!(guard.check(endpoint), HostConnectivityCheck::Allowed(_)));

    // report_connected clears failure streak
    let HostConnectivityCheck::Allowed(d) = guard.check(endpoint) else {
        panic!("expected allowed");
    };
    guard.report_connected(&d);
    let HostConnectivityCheck::Allowed(e) = guard.check(endpoint) else {
        panic!("expected allowed");
    };
    guard.report_failure(&e, HostFailureKind::TimedOut);
    assert!(
        matches!(guard.check(endpoint), HostConnectivityCheck::Allowed(_)),
        "report_connected must have cleared prior failure"
    );
}

#[test]
fn report_connected_keeps_half_open_trial_slot_and_kill_switch_works() {
    let (guard, clock) = test_guard();
    let endpoint = "http://slow.example.test";

    let HostConnectivityCheck::Allowed(t1) = guard.check(endpoint) else {
        panic!("allowed");
    };
    guard.report_failure(&t1, HostFailureKind::TimedOut);
    let HostConnectivityCheck::Allowed(t2) = guard.check(endpoint) else {
        panic!("allowed");
    };
    guard.report_failure(&t2, HostFailureKind::TimedOut);

    clock.fetch_add(OPEN_DURATION_MS + 1, Ordering::SeqCst);
    let HostConnectivityCheck::Allowed(trial) = guard.check(endpoint) else {
        panic!("trial allowed");
    };
    assert!(trial.trial);

    // TCP handshake succeeds -> clears streak, but keeps half-open slot until HTTP response
    guard.report_connected(&trial);
    assert!(matches!(
        guard.check(endpoint),
        HostConnectivityCheck::Blocked { .. }
    ));

    // HTTP response closes breaker
    guard.report_failure(&trial, HostFailureKind::Responded);
    assert!(matches!(guard.check(endpoint), HostConnectivityCheck::Allowed(_)));

    // Kill switch
    guard.set_enabled(false);
    assert!(!guard.is_enabled());
    let HostConnectivityCheck::Allowed(x1) = guard.check(endpoint) else {
        panic!("allowed");
    };
    guard.report_failure(&x1, HostFailureKind::TimedOut);
    let HostConnectivityCheck::Allowed(x2) = guard.check(endpoint) else {
        panic!("allowed");
    };
    guard.report_failure(&x2, HostFailureKind::TimedOut);
    assert!(matches!(guard.check(endpoint), HostConnectivityCheck::Allowed(_)));
}
