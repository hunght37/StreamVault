use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use sv_core::{
    redact_error, AppError, DownloadItem, DownloadStatus, UrlSafetyPolicy, VodSourceResolver,
};
use sv_db::DbHandle;
use tokio::sync::Notify;

pub use crate::download_types::EnqueueDownloadRequest;
use crate::download_worker::{execute_download_item, DownloadProgressEvent, MediaToolSettings};
use crate::file_reservation::partial_download_path;
use crate::reqwest_transfer::TransferCancelSignal;

struct ActiveTransfer {
    id: i64,
    cancel: TransferCancelSignal,
    desired_state: Option<DownloadStatus>,
}

pub struct DownloadQueueManager {
    db: DbHandle,
    download_dir: RwLock<PathBuf>,
    tools: RwLock<MediaToolSettings>,
    url_policy: RwLock<UrlSafetyPolicy>,
    vod_resolver: Option<Arc<dyn VodSourceResolver>>,
    emit_progress: Arc<dyn Fn(DownloadProgressEvent) + Send + Sync>,
    active: Arc<Mutex<Option<ActiveTransfer>>>,
    notify: Arc<Notify>,
    shutdown: Arc<std::sync::atomic::AtomicBool>,
}

impl DownloadQueueManager {
    pub fn new(
        db: DbHandle,
        download_dir: PathBuf,
        tools: MediaToolSettings,
        url_policy: UrlSafetyPolicy,
        vod_resolver: Option<Arc<dyn VodSourceResolver>>,
        emit_progress: Arc<dyn Fn(DownloadProgressEvent) + Send + Sync>,
    ) -> Arc<Self> {
        let mgr = Arc::new(Self {
            db,
            download_dir: RwLock::new(download_dir),
            tools: RwLock::new(tools),
            url_policy: RwLock::new(url_policy),
            vod_resolver,
            emit_progress,
            active: Arc::new(Mutex::new(None)),
            notify: Arc::new(Notify::new()),
            shutdown: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        });
        Self::spawn_worker(Arc::clone(&mgr));
        mgr
    }

    pub fn update_download_dir(&self, dir: PathBuf) {
        if let Ok(mut guard) = self.download_dir.write() {
            *guard = dir;
        }
    }

    pub fn update_tools(&self, settings: MediaToolSettings) {
        if let Ok(mut guard) = self.tools.write() {
            *guard = settings;
        }
    }

    pub fn update_url_policy(&self, policy: UrlSafetyPolicy) {
        if let Ok(mut guard) = self.url_policy.write() {
            *guard = policy;
        }
    }

    pub async fn enqueue(&self, req: EnqueueDownloadRequest) -> Result<DownloadItem, AppError> {
        let item = DownloadItem {
            id: 0,
            playlist_id: req.playlist_id,
            xtream_id: req.xtream_id,
            content_type: req.content_type,
            programme_start: req.programme_start,
            catchup: req.catchup,
            series_xtream_id: req.series_xtream_id,
            season_number: req.season_number,
            episode_number: req.episode_number,
            episode_identity_scope: req.episode_identity_scope,
            title: req.title,
            url: req.url,
            file_name: req.file_name,
            file_path: None,
            poster_url: req.poster_url,
            request_headers: req.request_headers,
            resume_validator: None,
            metadata_snapshot: req.metadata_snapshot,
            status: DownloadStatus::Queued,
            bytes_downloaded: 0,
            total_bytes: None,
            error_message: None,
            created_at: String::new(),
            updated_at: String::new(),
            drm: req.drm,
        };
        let drm = item.drm.clone();
        let inserted = self
            .db
            .write("download-enqueue", move |conn, _| {
                let id = sv_db::repos::downloads::enqueue_download(conn, &item)?;
                sv_db::repos::downloads::get_download(conn, id)?
                    .ok_or_else(|| AppError::not_found(format!("download {id}")))
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))?;

        let mut stored = inserted;
        stored.drm = drm;
        (self.emit_progress)(DownloadProgressEvent {
            id: stored.id,
            status: DownloadStatus::Queued,
            bytes_downloaded: 0,
            total_bytes: None,
            file_path: None,
            error_message: None,
        });
        self.notify.notify_one();
        Ok(stored)
    }

    pub async fn pause(&self, id: i64) -> Result<(), AppError> {
        if self.signal_active(id, DownloadStatus::Paused) {
            return Ok(());
        }
        self.set_status(id, DownloadStatus::Paused).await?;
        (self.emit_progress)(DownloadProgressEvent {
            id,
            status: DownloadStatus::Paused,
            bytes_downloaded: 0,
            total_bytes: None,
            file_path: None,
            error_message: None,
        });
        Ok(())
    }

    pub async fn resume(&self, id: i64) -> Result<(), AppError> {
        self.set_status(id, DownloadStatus::Queued).await?;
        self.notify.notify_one();
        Ok(())
    }

    pub async fn cancel(&self, id: i64) -> Result<(), AppError> {
        if self.signal_active(id, DownloadStatus::Canceled) {
            return Ok(());
        }
        if let Some(item) = self.get_item(id).await? {
            if let Some(ref fp) = item.file_path {
                let _ = std::fs::remove_file(partial_download_path(std::path::Path::new(fp)));
            }
        }
        self.set_status(id, DownloadStatus::Canceled).await?;
        (self.emit_progress)(DownloadProgressEvent {
            id,
            status: DownloadStatus::Canceled,
            bytes_downloaded: 0,
            total_bytes: None,
            file_path: None,
            error_message: None,
        });
        Ok(())
    }

    pub async fn retry(&self, id: i64) -> Result<(), AppError> {
        if let (Some(item), Some(resolver)) = (self.get_item(id).await?, &self.vod_resolver) {
            if let Ok(resolved) = resolver
                .resolve_vod_stream(&item.playlist_id, item.xtream_id)
                .await
            {
                let url = resolved.stream_url;
                self.db
                    .write(format!("dl-refresh-url-{id}"), move |conn, _| {
                        conn.execute(
                            "UPDATE downloads SET url = ?1 WHERE id = ?2",
                            rusqlite::params![url, id],
                        )
                        .map_err(|e| AppError::database(e.to_string()))?;
                        Ok(())
                    })
                    .await
                    .map_err(|e| AppError::database(e.to_string()))?;
            }
        }
        self.resume(id).await
    }

    pub async fn redownload_missing(&self, id: i64) -> Result<(), AppError> {
        self.db
            .write(format!("dl-redownload-{id}"), move |conn, _| {
                sv_db::repos::downloads::update_download_progress(conn, id, 0, None, None)?;
                sv_db::repos::downloads::update_download_status(
                    conn,
                    id,
                    DownloadStatus::Queued,
                    None,
                    None,
                )
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))?;
        self.retry(id).await
    }

    pub async fn remove(&self, id: i64, delete_file: bool) -> Result<(), AppError> {
        let _ = self.signal_active(id, DownloadStatus::Canceled);
        if let Some(item) = self.get_item(id).await? {
            if let Some(ref fp) = item.file_path {
                let path = std::path::Path::new(fp);
                let _ = std::fs::remove_file(partial_download_path(path));
                if delete_file {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        self.db
            .write(format!("dl-remove-{id}"), move |conn, _| {
                sv_db::repos::downloads::delete_download(conn, id)
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))
    }

    pub async fn clear_completed(&self) -> Result<usize, AppError> {
        self.db
            .write("dl-clear-completed", |conn, _| {
                sv_db::repos::downloads::clear_completed_downloads(conn)
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))
    }

    pub async fn list(&self) -> Result<Vec<DownloadItem>, AppError> {
        self.db
            .read(sv_db::repos::downloads::list_downloads)
            .await
            .map_err(|e| AppError::database(e.to_string()))
    }

    pub fn shutdown(&self) {
        self.shutdown.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Ok(guard) = self.active.lock() {
            if let Some(ref active) = *guard {
                active.cancel.cancel();
            }
        }
        self.notify.notify_waiters();
    }

    async fn set_status(&self, id: i64, status: DownloadStatus) -> Result<(), AppError> {
        self.db
            .write(format!("dl-status-{id}"), move |conn, _| {
                sv_db::repos::downloads::update_download_status(conn, id, status, None, None)
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))
    }

    fn signal_active(&self, id: i64, desired: DownloadStatus) -> bool {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(ref mut active) = *guard {
                if active.id == id {
                    active.desired_state = Some(desired);
                    active.cancel.cancel();
                    return true;
                }
            }
        }
        false
    }

    async fn get_item(&self, id: i64) -> Result<Option<DownloadItem>, AppError> {
        self.db
            .read(move |conn| sv_db::repos::downloads::get_download(conn, id))
            .await
            .map_err(|e| AppError::database(e.to_string()))
    }

    fn spawn_worker(mgr: Arc<Self>) {
        tokio::spawn(async move {
            loop {
                if mgr.shutdown.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                let next = mgr
                    .db
                    .read(|conn| {
                        let all = sv_db::repos::downloads::list_downloads(conn)?;
                        Ok(all.into_iter().rev().find(|d| d.status == DownloadStatus::Queued))
                    })
                    .await
                    .ok()
                    .flatten();

                let Some(item) = next else {
                    mgr.notify.notified().await;
                    continue;
                };
                mgr.process_one(item).await;
            }
        });
    }

    async fn process_one(&self, item: DownloadItem) {
        let id = item.id;
        let cancel = TransferCancelSignal::new();
        if let Ok(mut guard) = self.active.lock() {
            *guard = Some(ActiveTransfer {
                id,
                cancel: cancel.clone(),
                desired_state: None,
            });
        }
        let _ = self.set_status(id, DownloadStatus::Downloading).await;
        let dir = self.download_dir.read().map(|g| g.clone()).unwrap_or_else(|_| PathBuf::from("."));
        let tools = self.tools.read().map(|g| g.clone()).unwrap_or_default();
        let policy = self.url_policy.read().map(|g| *g).unwrap_or_else(|_| UrlSafetyPolicy::strict());
        let result = execute_download_item(&self.db, &item, &dir, &tools, policy, &cancel, Arc::clone(&self.emit_progress)).await;
        let desired = self.active.lock().ok().and_then(|mut g| g.take().and_then(|a| a.desired_state));
        self.finalize_transfer(item, result, desired).await;
    }

    async fn finalize_transfer(
        &self,
        item: DownloadItem,
        result: Result<(PathBuf, u64, Option<u64>, Option<String>), AppError>,
        desired: Option<DownloadStatus>,
    ) {
        let id = item.id;
        match result {
            Ok((final_path, bytes, total, validator)) => {
                let fp = final_path.to_string_lossy().into_owned();
                let fp_ev = fp.clone();
                let _ = self.db.write(format!("dl-done-{id}"), move |conn, _| {
                    sv_db::repos::downloads::update_download_progress(conn, id, bytes, total, validator.as_deref())?;
                    sv_db::repos::downloads::update_download_status(conn, id, DownloadStatus::Completed, Some(&fp), None)
                }).await;
                (self.emit_progress)(DownloadProgressEvent { id, status: DownloadStatus::Completed, bytes_downloaded: bytes, total_bytes: total, file_path: Some(fp_ev), error_message: None });
            }
            Err(AppError::Cancelled { .. }) => {
                let st = desired.unwrap_or(DownloadStatus::Paused);
                if st == DownloadStatus::Canceled {
                    if let Ok(Some(fresh)) = self.get_item(id).await {
                        if let Some(fp) = fresh.file_path {
                            let _ = std::fs::remove_file(partial_download_path(std::path::Path::new(&fp)));
                        }
                    }
                }
                let _ = self.set_status(id, st).await;
                (self.emit_progress)(DownloadProgressEvent { id, status: st, bytes_downloaded: item.bytes_downloaded, total_bytes: item.total_bytes, file_path: None, error_message: None });
            }
            Err(err) => {
                let msg = redact_error(&err.to_string());
                let msg_ev = msg.clone();
                let _ = self.db.write(format!("dl-fail-{id}"), move |conn, _| {
                    sv_db::repos::downloads::update_download_status(conn, id, DownloadStatus::Failed, None, Some(&msg))
                }).await;
                (self.emit_progress)(DownloadProgressEvent { id, status: DownloadStatus::Failed, bytes_downloaded: item.bytes_downloaded, total_bytes: item.total_bytes, file_path: None, error_message: Some(msg_ev) });
            }
        }
    }
}
