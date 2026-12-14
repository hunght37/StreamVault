use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use sv_core::UrlSafetyPolicy;
use tokio::sync::Notify;

#[derive(Clone, Default)]
pub struct TransferCancelSignal {
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl TransferCancelSignal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub async fn wait_cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        self.notify.notified().await;
    }
}

#[derive(Debug, Clone)]
pub struct DirectTransferRequest {
    pub url: String,
    pub headers: Option<BTreeMap<String, String>>,
    pub part_path: PathBuf,
    pub final_path: PathBuf,
    pub resume_validator: Option<String>,
    pub url_policy: UrlSafetyPolicy,
    pub idle_timeout: Option<Duration>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferProgressUpdate {
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub resume_validator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectTransferOutcome {
    pub final_path: PathBuf,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub resume_validator: Option<String>,
}
