use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags};
use sv_core::{AppError, DbOperationEvent};
use tokio::sync::{mpsc, oneshot};

use crate::error::{map_sqlite_err, DbResult};
use crate::migrations::run_migrations;
use crate::udfs::configure_connection;

pub const BATCH_SIZE: usize = 5_000;
pub const PROGRESS_THROTTLE_MS: u64 = 100;

pub type ProgressCallback = Arc<dyn Fn(DbOperationEvent) + Send + Sync>;

pub struct OperationContext {
    operation_id: String,
    cancel_flag: Arc<AtomicBool>,
    progress_cb: Option<ProgressCallback>,
    throttle: ProgressThrottle,
}

impl OperationContext {
    pub fn new(
        operation_id: impl Into<String>,
        cancel_flag: Arc<AtomicBool>,
        progress_cb: Option<ProgressCallback>,
    ) -> Self {
        Self {
            operation_id: operation_id.into(),
            cancel_flag,
            progress_cb,
            throttle: ProgressThrottle::new(Duration::from_millis(PROGRESS_THROTTLE_MS)),
        }
    }

    pub fn operation_id(&self) -> &str {
        &self.operation_id
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::Relaxed)
    }

    pub fn check_cancelled(&self) -> DbResult<()> {
        if self.is_cancelled() {
            Err(AppError::Cancelled {
                operation_id: Some(self.operation_id.clone()),
            })
        } else {
            Ok(())
        }
    }

    pub fn report_progress(&mut self, phase: impl Into<String>, processed: u64, total: Option<u64>) {
        let Some(cb) = &self.progress_cb else {
            return;
        };
        let events = self.throttle.push(
            &self.operation_id,
            phase.into(),
            processed,
            total,
            Instant::now(),
        );
        for evt in events {
            cb(evt);
        }
    }

    pub fn flush_progress(&mut self) {
        let Some(cb) = &self.progress_cb else {
            return;
        };
        if let Some(evt) = self.throttle.flush() {
            cb(evt);
        }
    }
}

struct ProgressThrottle {
    min_interval: Duration,
    pending: Option<DbOperationEvent>,
    last_emitted_at: Option<Instant>,
    last_emitted_phase: Option<String>,
}

impl ProgressThrottle {
    fn new(min_interval: Duration) -> Self {
        Self {
            min_interval,
            pending: None,
            last_emitted_at: None,
            last_emitted_phase: None,
        }
    }

    fn push(
        &mut self,
        operation_id: &str,
        phase: String,
        processed: u64,
        total: Option<u64>,
        now: Instant,
    ) -> Vec<DbOperationEvent> {
        let mut out = Vec::new();
        if let Some(prev) = self.pending.take() {
            if prev.phase != phase {
                self.last_emitted_at = Some(now);
                self.last_emitted_phase = Some(prev.phase.clone());
                out.push(prev);
            }
        }

        let event = DbOperationEvent {
            operation_id: operation_id.to_string(),
            phase,
            processed,
            total,
        };
        let starts_phase = self.last_emitted_phase.as_deref() != Some(event.phase.as_str());
        let reached_total = event.total.is_some_and(|t| event.processed >= t);
        let interval_elapsed = self
            .last_emitted_at
            .is_none_or(|prev| now.duration_since(prev) >= self.min_interval);

        if starts_phase || reached_total || interval_elapsed {
            self.last_emitted_at = Some(now);
            self.last_emitted_phase = Some(event.phase.clone());
            out.push(event);
        } else {
            self.pending = Some(event);
        }
        out
    }

    fn flush(&mut self) -> Option<DbOperationEvent> {
        let evt = self.pending.take()?;
        self.last_emitted_at = Some(Instant::now());
        self.last_emitted_phase = Some(evt.phase.clone());
        Some(evt)
    }
}

type WriteTask = Box<dyn FnOnce(&mut Connection, &mut OperationContext) + Send + 'static>;

enum WriterMessage {
    Execute {
        seq: u64,
        op_id: String,
        cancel_flag: Arc<AtomicBool>,
        task: WriteTask,
    },
    Shutdown {
        ack: oneshot::Sender<()>,
    },
}

type ActiveOpsMap = HashMap<String, Vec<(u64, Arc<AtomicBool>)>>;

fn remove_active_op(active_ops: &Mutex<ActiveOpsMap>, op_id: &str, seq: u64) {
    if let Ok(mut map) = active_ops.lock() {
        if let Some(entries) = map.get_mut(op_id) {
            entries.retain(|(entry_seq, _)| *entry_seq != seq);
            if entries.is_empty() {
                map.remove(op_id);
            }
        }
    }
}

#[derive(Clone)]
pub struct WriterHandle {
    tx: mpsc::UnboundedSender<WriterMessage>,
    active_ops: Arc<Mutex<ActiveOpsMap>>,
    next_seq: Arc<AtomicU64>,
    progress_cb: Option<ProgressCallback>,
    thread: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl WriterHandle {
    pub fn spawn(path: &Path, progress_cb: Option<ProgressCallback>) -> DbResult<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let mut conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )
        .map_err(map_sqlite_err)?;
        configure_connection(&conn, false)?;
        run_migrations(&mut conn)?;

        let (tx, mut rx) = mpsc::unbounded_channel::<WriterMessage>();
        let active_ops: Arc<Mutex<ActiveOpsMap>> = Arc::new(Mutex::new(HashMap::new()));
        let active_ops_thread = Arc::clone(&active_ops);
        let progress_cb_thread = progress_cb.clone();

        let handle = std::thread::Builder::new()
            .name("sv-db-writer".to_string())
            .spawn(move || {
                while let Some(msg) = rx.blocking_recv() {
                    match msg {
                        WriterMessage::Execute {
                            seq,
                            op_id,
                            cancel_flag,
                            task,
                        } => {
                            let mut ctx = OperationContext::new(
                                op_id.clone(),
                                cancel_flag,
                                progress_cb_thread.clone(),
                            );
                            task(&mut conn, &mut ctx);
                            ctx.flush_progress();
                            remove_active_op(&active_ops_thread, &op_id, seq);
                        }
                        WriterMessage::Shutdown { ack } => {
                            let _ = conn.execute_batch("PRAGMA optimize;");
                            let _ = ack.send(());
                            break;
                        }
                    }
                }
            })?;

        Ok(Self {
            tx,
            active_ops,
            next_seq: Arc::new(AtomicU64::new(1)),
            progress_cb,
            thread: Arc::new(Mutex::new(Some(handle))),
        })
    }

    pub fn progress_callback(&self) -> Option<&ProgressCallback> {
        self.progress_cb.as_ref()
    }

    pub async fn write<F, R>(&self, op_id: impl Into<String>, f: F) -> DbResult<R>
    where
        F: FnOnce(&mut Connection, &mut OperationContext) -> DbResult<R> + Send + 'static,
        R: Send + 'static,
    {
        let op_id = op_id.into();
        let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        {
            let mut map = self
                .active_ops
                .lock()
                .map_err(|_| AppError::internal("writer cancel registry poisoned"))?;
            map.entry(op_id.clone())
                .or_default()
                .push((seq, Arc::clone(&cancel_flag)));
        }

        let (res_tx, res_rx) = oneshot::channel::<DbResult<R>>();
        let op_id_for_cleanup = op_id.clone();
        let active_ops_cleanup = Arc::clone(&self.active_ops);

        let task: WriteTask = Box::new(move |conn, ctx| {
            let outcome = if ctx.is_cancelled() {
                Err(AppError::Cancelled {
                    operation_id: Some(ctx.operation_id().to_string()),
                })
            } else {
                f(conn, ctx)
            };
            let _ = res_tx.send(outcome);
        });

        if self
            .tx
            .send(WriterMessage::Execute {
                seq,
                op_id,
                cancel_flag,
                task,
            })
            .is_err()
        {
            remove_active_op(&active_ops_cleanup, &op_id_for_cleanup, seq);
            return Err(AppError::database("database writer thread has stopped"));
        }

        res_rx
            .await
            .map_err(|_| AppError::database("database writer dropped response"))?
    }

    pub fn cancel_operation(&self, op_id: &str) -> bool {
        if let Ok(map) = self.active_ops.lock() {
            if let Some(entries) = map.get(op_id) {
                if !entries.is_empty() {
                    for (_, flag) in entries {
                        flag.store(true, Ordering::Relaxed);
                    }
                    return true;
                }
            }
        }
        false
    }

    pub async fn drain_and_shutdown(&self, timeout: Duration) -> DbResult<()> {
        let (ack_tx, ack_rx) = oneshot::channel();
        if self.tx.send(WriterMessage::Shutdown { ack: ack_tx }).is_ok() {
            let _ = tokio::time::timeout(timeout, ack_rx).await;
        }
        let join = self
            .thread
            .lock()
            .map_err(|_| AppError::internal("writer thread lock poisoned"))?
            .take();
        if let Some(handle) = join {
            let _ = tokio::task::spawn_blocking(move || {
                let _ = handle.join();
            })
            .await;
        }
        Ok(())
    }
}
