//! StreamVault SQLite WAL persistence, FTS5 trigram search, and single-writer actor.

mod db_ops;
pub mod error;
pub mod migrations;
pub mod reader;
pub mod repos;
pub mod udfs;
pub mod writer;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::Connection;

pub use error::DbResult;
pub use reader::ReaderPools;
pub use repos::*;
pub use writer::{OperationContext, ProgressCallback, WriterHandle, BATCH_SIZE, PROGRESS_THROTTLE_MS};

pub fn crate_name() -> &'static str {
    "sv-db"
}

#[derive(Clone)]
pub struct DbHandle {
    path: Arc<PathBuf>,
    writer: WriterHandle,
    readers: ReaderPools,
    parental_lock_active: Arc<AtomicBool>,
}

impl DbHandle {
    pub fn open(path: impl AsRef<Path>) -> DbResult<Self> {
        Self::open_with_progress(path, None)
    }

    pub fn open_with_progress(
        path: impl AsRef<Path>,
        progress_cb: Option<ProgressCallback>,
    ) -> DbResult<Self> {
        let path_buf = path.as_ref().to_path_buf();
        let writer = WriterHandle::spawn(&path_buf, progress_cb)?;
        let readers = ReaderPools::open(&path_buf)?;
        Ok(Self {
            path: Arc::new(path_buf),
            writer,
            readers,
            parental_lock_active: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.path
    }

    pub fn set_parental_lock_active(&self, active: bool) {
        self.parental_lock_active.store(active, Ordering::SeqCst);
    }

    pub fn is_parental_lock_active(&self) -> bool {
        self.parental_lock_active.load(Ordering::SeqCst)
    }

    pub async fn write<F, R>(&self, op_id: impl Into<String>, f: F) -> DbResult<R>
    where
        F: FnOnce(&mut Connection, &mut OperationContext) -> DbResult<R> + Send + 'static,
        R: Send + 'static,
    {
        self.writer.write(op_id, f).await
    }

    pub async fn read<F, R>(&self, f: F) -> DbResult<R>
    where
        F: FnOnce(&Connection) -> DbResult<R> + Send + 'static,
        R: Send + 'static,
    {
        self.readers.read(f).await
    }

    pub async fn read_epg<F, R>(&self, f: F) -> DbResult<R>
    where
        F: FnOnce(&Connection) -> DbResult<R> + Send + 'static,
        R: Send + 'static,
    {
        self.readers.read_epg(f).await
    }

    pub fn cancel_operation(&self, op_id: &str) -> bool {
        self.writer.cancel_operation(op_id)
    }

    pub async fn drain_and_shutdown(&self, timeout: Duration) -> DbResult<()> {
        self.writer.drain_and_shutdown(timeout).await
    }
}
