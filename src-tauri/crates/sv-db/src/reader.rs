use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, OpenFlags};
use sv_core::AppError;

use crate::error::{map_sqlite_err, DbResult};
use crate::udfs::configure_connection;

const GENERAL_POOL_SIZE: usize = 4;

#[derive(Clone)]
pub struct ReaderPools {
    general: Arc<Vec<Arc<Mutex<Connection>>>>,
    next_idx: Arc<AtomicUsize>,
    epg: Arc<Mutex<Connection>>,
}

impl ReaderPools {
    pub fn open(path: &Path) -> DbResult<Self> {
        let mut general = Vec::with_capacity(GENERAL_POOL_SIZE);
        for _ in 0..GENERAL_POOL_SIZE {
            general.push(Arc::new(Mutex::new(open_readonly_connection(path)?)));
        }
        let epg = Arc::new(Mutex::new(open_readonly_connection(path)?));
        Ok(Self {
            general: Arc::new(general),
            next_idx: Arc::new(AtomicUsize::new(0)),
            epg,
        })
    }

    pub async fn read<F, R>(&self, f: F) -> DbResult<R>
    where
        F: FnOnce(&Connection) -> DbResult<R> + Send + 'static,
        R: Send + 'static,
    {
        let pool = Arc::clone(&self.general);
        let idx = self.next_idx.fetch_add(1, Ordering::Relaxed) % pool.len();

        tokio::task::spawn_blocking(move || {
            // Prefer an uncontended slot first; fall back to round-robin slot.
            for offset in 0..pool.len() {
                let candidate = &pool[(idx + offset) % pool.len()];
                if let Ok(guard) = candidate.try_lock() {
                    return f(&guard);
                }
            }
            let guard = pool[idx]
                .lock()
                .map_err(|_| AppError::internal("read pool connection mutex poisoned"))?;
            f(&guard)
        })
        .await
        .map_err(|err| AppError::internal(format!("read task panicked: {err}")))?
    }

    pub async fn read_epg<F, R>(&self, f: F) -> DbResult<R>
    where
        F: FnOnce(&Connection) -> DbResult<R> + Send + 'static,
        R: Send + 'static,
    {
        let epg = Arc::clone(&self.epg);
        tokio::task::spawn_blocking(move || {
            let guard = epg
                .lock()
                .map_err(|_| AppError::internal("epg read connection mutex poisoned"))?;
            f(&guard)
        })
        .await
        .map_err(|err| AppError::internal(format!("epg read task panicked: {err}")))?
    }
}

fn open_readonly_connection(path: &Path) -> DbResult<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(map_sqlite_err)?;
    configure_connection(&conn, true)?;
    Ok(conn)
}
