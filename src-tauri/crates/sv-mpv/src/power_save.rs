use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

#[derive(Debug, Clone, Copy)]
enum PowerCmd {
    SetActive(bool),
    Shutdown,
}

/// Prevents Windows display/system sleep (`ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED`)
/// while playback is active. Uses a single dedicated Win32 thread so `SetThreadExecutionState`
/// always clears on the same thread that acquired it, regardless of Tokio worker hops.
pub struct PowerSaveGuard {
    active: Arc<AtomicBool>,
    tx: Option<Sender<PowerCmd>>,
    handle: Option<JoinHandle<()>>,
}

impl PowerSaveGuard {
    pub fn new() -> Self {
        let active = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<PowerCmd>();
        let thread_active = Arc::clone(&active);

        let handle = thread::Builder::new()
            .name("sv-mpv-power-save".to_string())
            .spawn(move || {
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        PowerCmd::SetActive(enable) => {
                            let prev = thread_active.swap(enable, Ordering::SeqCst);
                            if prev != enable {
                                apply_thread_execution_state(enable);
                            }
                        }
                        PowerCmd::Shutdown => {
                            if thread_active.swap(false, Ordering::SeqCst) {
                                apply_thread_execution_state(false);
                            }
                            break;
                        }
                    }
                }
                if thread_active.swap(false, Ordering::SeqCst) {
                    apply_thread_execution_state(false);
                }
            })
            .ok();

        Self {
            active,
            tx: handle.as_ref().map(|_| tx),
            handle,
        }
    }

    pub fn set_active(&self, active: bool) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(PowerCmd::SetActive(active));
        } else {
            let prev = self.active.swap(active, Ordering::SeqCst);
            if prev != active {
                apply_thread_execution_state(active);
            }
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }
}

impl Default for PowerSaveGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for PowerSaveGuard {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(PowerCmd::Shutdown);
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn apply_thread_execution_state(active: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
        };
        let flags = if active {
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        // SAFETY: `SetThreadExecutionState` is a pure Win32 thread-state call with valid bitflags.
        unsafe {
            SetThreadExecutionState(flags);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = active;
    }
}
