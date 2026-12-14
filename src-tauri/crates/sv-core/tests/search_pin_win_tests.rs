use std::process::Command;
use std::time::{Duration, Instant};

use sv_core::pin_hash::{hash_pin, is_valid_pin, verify_pin};
use sv_core::search_fold::fold_search_text;
use sv_core::win_process::{configure_no_window, WinJobGuard};

#[test]
fn search_fold_handles_ascii_turkish_and_nfc_accents() {
    assert_eq!(fold_search_text("Channel 4K!"), "channel 4k!");
    assert_eq!(fold_search_text("İnşaat"), fold_search_text("inşaat"));
    assert_eq!(fold_search_text("İnşaat"), "inşaat");
    assert_eq!(fold_search_text("Amélie"), "amélie");
    assert_eq!(fold_search_text("Ame\u{0301}lie"), "amélie");
    assert_eq!(fold_search_text("İstanbul TV"), "istanbul tv");
    assert_eq!(fold_search_text("çşüéёй"), "çşüéёй");
}

#[test]
fn pbkdf2_pin_hash_and_verify() {
    assert!(is_valid_pin("1234"));
    assert!(is_valid_pin("12345678"));
    assert!(!is_valid_pin("123"));
    assert!(!is_valid_pin("123456789"));
    assert!(!is_valid_pin("12a4"));

    let hash_a = hash_pin("2580").expect("hash pin");
    let hash_b = hash_pin("2580").expect("hash pin again");
    assert!(hash_a.starts_with("v1$100000$"));
    assert_ne!(hash_a, hash_b, "random salt must differ");

    assert!(verify_pin("2580", &hash_a));
    assert!(verify_pin("2580", &hash_b));
    assert!(!verify_pin("2581", &hash_a));
    assert!(!verify_pin("123", &hash_a));
    assert!(!verify_pin("2580", "v2$100000$abc$def"));
    assert!(!verify_pin("2580", "malformed"));
    assert!(hash_pin("abc").is_err());
}

#[cfg(windows)]
#[test]
fn win_process_no_window_and_job_guard_kills_child_on_drop() {
    let job = WinJobGuard::new().expect("create Win32 job object");

    let mut quick = Command::new("cmd");
    quick.args(["/C", "exit", "0"]);
    configure_no_window(&mut quick);
    let mut quick_child = quick.spawn().expect("spawn quick cmd");
    let _ = job.assign_child(&quick_child);
    let status = quick_child.wait().expect("wait quick cmd");
    assert!(status.success());

    // Verify dropping WinJobGuard terminates an assigned long-running child process.
    let sleeper_job = WinJobGuard::new().expect("create sleeper job");
    let mut sleeper = Command::new("cmd");
    sleeper.args(["/C", "ping -n 30 127.0.0.1 >nul"]);
    configure_no_window(&mut sleeper);
    let mut child = sleeper.spawn().expect("spawn sleeper cmd");
    sleeper_job.assign_child(&child).expect("assign sleeper to job");

    drop(sleeper_job);

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(_exit) = child.try_wait().expect("try_wait") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "child process was not terminated when WinJobGuard dropped"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}
