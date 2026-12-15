use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use chrono::Utc;
use sv_core::{
    redact_error, AppError, ChannelDrm, DvrRecorderKind, RecordingItem, RecordingSourceType,
    RecordingStatus, UrlSafetyPolicy,
};
use sv_db::DbHandle;
use tokio::sync::Notify;

use crate::download_worker::MediaToolSettings;
pub use crate::dvr_capture::{DvrStartManualRequest, DvrStatusEvent};
use crate::dvr_capture::{enrich_programs_json, execute_capture, validate_dvr_stream_url};
use crate::file_reservation::reserve_recording_path;
use crate::reqwest_transfer::TransferCancelSignal;

pub type UrlPolicyResolver = Arc<dyn Fn(&str) -> UrlSafetyPolicy + Send + Sync>;

struct ActiveRecording {
    cancel: TransferCancelSignal,
    done: Arc<Notify>,
    finished: Arc<std::sync::atomic::AtomicBool>,
}

pub struct DvrManager {
    db: DbHandle,
    default_dir: RwLock<PathBuf>,
    tools: RwLock<MediaToolSettings>,
    url_policy: RwLock<UrlSafetyPolicy>,
    url_policy_resolver: RwLock<Option<UrlPolicyResolver>>,
    emit_status: Arc<dyn Fn(DvrStatusEvent) + Send + Sync>,
    active: Arc<Mutex<HashMap<i64, ActiveRecording>>>,
}

impl DvrManager {
    pub fn new(
        db: DbHandle,
        default_dir: PathBuf,
        tools: MediaToolSettings,
        url_policy: UrlSafetyPolicy,
        emit_status: Arc<dyn Fn(DvrStatusEvent) + Send + Sync>,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            default_dir: RwLock::new(default_dir),
            tools: RwLock::new(tools),
            url_policy: RwLock::new(url_policy),
            url_policy_resolver: RwLock::new(None),
            emit_status,
            active: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn update_recording_dir(&self, dir: PathBuf) {
        if let Ok(mut g) = self.default_dir.write() {
            *g = dir;
        }
    }

    pub fn update_tools(&self, settings: MediaToolSettings) {
        if let Ok(mut g) = self.tools.write() {
            *g = settings;
        }
    }

    pub fn update_url_policy(&self, policy: UrlSafetyPolicy) {
        if let Ok(mut g) = self.url_policy.write() {
            *g = policy;
        }
    }

    pub fn set_url_policy_resolver(&self, resolver: Option<UrlPolicyResolver>) {
        if let Ok(mut g) = self.url_policy_resolver.write() {
            *g = resolver;
        }
    }

    pub fn policy_for(&self, raw_url: &str) -> UrlSafetyPolicy {
        let base = self.current_policy();
        if base.allow_private_networks {
            return UrlSafetyPolicy::allow_private();
        }
        if let Ok(guard) = self.url_policy_resolver.read() {
            if let Some(ref resolver) = *guard {
                return resolver(raw_url);
            }
        }
        base
    }

    pub async fn start_manual(
        self: &Arc<Self>,
        req: DvrStartManualRequest,
    ) -> Result<RecordingItem, AppError> {
        let dir = req.recording_directory.clone().unwrap_or_else(|| self.current_dir());
        let file_path =
            reserve_recording_path(&dir, &req.channel_name, req.program_title.as_deref(), "ts")?;
        let started_at = Utc::now().to_rfc3339();
        let pid = std::process::id();
        let row = RecordingItem {
            id: 0,
            session_id: Some(format!("dvr-manual-{}", Utc::now().timestamp_millis())),
            owner_pid: Some(pid),
            status: RecordingStatus::Recording,
            recorder_kind: DvrRecorderKind::DvrManual,
            file_path: Some(file_path.to_string_lossy().into_owned()),
            file_size_bytes: 0,
            channel_name: req.channel_name.clone(),
            channel_logo_url: req.channel_logo_url.clone(),
            playlist_id: req.playlist_id.clone(),
            playlist_name: req.playlist_name.clone(),
            source_type: req.source_type,
            epg_channel_id: req.epg_channel_id.clone(),
            program_title: req.program_title.clone(),
            program_description: req.program_description.clone(),
            program_start: req.program_start.clone(),
            program_stop: req.program_stop.clone(),
            programs_json: None,
            error_message: None,
            started_at: Some(started_at),
            ended_at: None,
            stream_url: if req.source_type == Some(RecordingSourceType::M3u) {
                Some(req.stream_url.clone())
            } else {
                None
            },
            request_headers: req.headers.clone(),
            dvr_source_json: None,
            scheduled_start: None,
            scheduled_stop: None,
            recording_directory: Some(dir.to_string_lossy().into_owned()),
            source_item_key: req.source_item_key.clone(),
            created_at: String::new(),
            updated_at: String::new(),
        };

        let inserted = self
            .db
            .write("dvr-start-manual", move |conn, _| {
                let id = sv_db::repos::recordings::create_recording(conn, &row)?;
                sv_db::repos::recordings::get_recording(conn, id)?
                    .ok_or_else(|| AppError::not_found(format!("recording {id}")))
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))?;

        self.spawn_capture_task(
            inserted.clone(),
            req.stream_url,
            req.fallback_stream_url,
            req.headers,
            req.drm,
            file_path,
        );
        Ok(inserted)
    }

    pub async fn start_scheduled_row(
        self: &Arc<Self>,
        row: RecordingItem,
        stream_url: String,
        headers: Option<BTreeMap<String, String>>,
        drm: Option<ChannelDrm>,
    ) -> Result<PathBuf, AppError> {
        let dir = row.recording_directory.as_deref().map(PathBuf::from).unwrap_or_else(|| self.current_dir());
        let file_path =
            reserve_recording_path(&dir, &row.channel_name, row.program_title.as_deref(), "ts")?;
        let fp_str = file_path.to_string_lossy().into_owned();
        let row_id = row.id;
        let pid = std::process::id();
        let started_at = Utc::now().to_rfc3339();
        self.db
            .write(format!("dvr-sched-claim-{row_id}"), move |conn, _| {
                conn.execute(
                    "UPDATE recordings
                     SET status = 'recording', owner_pid = ?1, file_path = ?2, started_at = ?3,
                         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                     WHERE id = ?4",
                    rusqlite::params![i64::from(pid), fp_str, started_at, row_id],
                )
                .map_err(|e| AppError::database(e.to_string()))?;
                Ok(())
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))?;

        self.spawn_capture_task(row, stream_url, None, headers, drm, file_path.clone());
        Ok(file_path)
    }

    pub async fn stop(&self, recording_id: i64) -> Result<(), AppError> {
        let handle = self
            .active
            .lock()
            .ok()
            .and_then(|g| g.get(&recording_id).map(|a| (a.cancel.clone(), a.done.clone(), a.finished.clone())));
        if let Some((cancel, done, finished)) = handle {
            cancel.cancel();
            if !finished.load(std::sync::atomic::Ordering::SeqCst) {
                done.notified().await;
            }
        }
        Ok(())
    }

    pub async fn list(&self) -> Result<Vec<RecordingItem>, AppError> {
        self.db
            .read(sv_db::repos::recordings::list_recordings)
            .await
            .map_err(|e| AppError::database(e.to_string()))
    }

    pub async fn delete_recording(&self, id: i64, delete_file: bool) -> Result<(), AppError> {
        let _ = self.stop(id).await;
        if delete_file {
            if let Ok(Some(row)) = self.db.read(move |conn| sv_db::repos::recordings::get_recording(conn, id)).await {
                if let Some(fp) = row.file_path {
                    if !fp.is_empty() {
                        let _ = std::fs::remove_file(fp);
                    }
                }
            }
        }
        self.db
            .write(format!("dvr-del-{id}"), move |conn, _| sv_db::repos::recordings::delete_recording(conn, id))
            .await
            .map_err(|e| AppError::database(e.to_string()))
    }

    pub async fn shutdown(&self) {
        let ids: Vec<i64> = self.active.lock().map(|g| g.keys().copied().collect()).unwrap_or_default();
        for id in ids {
            let _ = self.stop(id).await;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_capture_task(
        self: &Arc<Self>,
        row: RecordingItem,
        stream_url: String,
        fallback_stream_url: Option<String>,
        headers: Option<BTreeMap<String, String>>,
        drm: Option<ChannelDrm>,
        output_path: PathBuf,
    ) {
        let id = row.id;
        let cancel = TransferCancelSignal::new();
        let done = Arc::new(Notify::new());
        let finished = Arc::new(std::sync::atomic::AtomicBool::new(false));
        if let Ok(mut g) = self.active.lock() {
            g.insert(id, ActiveRecording { cancel: cancel.clone(), done: Arc::clone(&done), finished: Arc::clone(&finished) });
        }
        (self.emit_status)(DvrStatusEvent { id, status: RecordingStatus::Recording, file_path: Some(output_path.to_string_lossy().into_owned()), file_size_bytes: 0, error_message: None });

        let mgr = Arc::clone(self);
        tokio::spawn(async move {
            let tools = mgr.tools.read().map(|g| g.clone()).unwrap_or_default();
            let primary_policy = mgr.policy_for(&stream_url);
            let mut result = execute_capture(
                &stream_url,
                headers.clone(),
                drm.clone(),
                &output_path,
                &tools,
                primary_policy,
                &cancel,
            )
            .await;

            let primary_failed = match &result {
                Ok(produced) => std::fs::metadata(produced).map(|m| m.len()).unwrap_or(0) == 0,
                Err(AppError::Cancelled { .. }) => false,
                Err(_) => !cancel.is_cancelled(),
            };
            if primary_failed {
                if let Some(fb) = fallback_stream_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let fb_policy = mgr.policy_for(fb);
                    result = match validate_dvr_stream_url(fb, &fb_policy) {
                        Ok(_) => {
                            let _ = std::fs::remove_file(&output_path);
                            execute_capture(fb, headers, drm, &output_path, &tools, fb_policy, &cancel)
                                .await
                        }
                        Err(err) => Err(err),
                    };
                }
            }

            let ended_at = Utc::now().to_rfc3339();
            let programs_json = enrich_programs_json(&mgr.db, &row, &ended_at).await;
            let (final_status, final_path, bytes, err_msg) = classify_outcome(result, output_path);
            let fp_str = final_path.to_string_lossy().into_owned();
            let fp_upd = fp_str.clone();
            let ended_clone = ended_at.clone();
            let err_clone = err_msg.clone();
            let _ = mgr.db.write(format!("dvr-finalize-{id}"), move |conn, _| {
                if !fp_upd.is_empty() {
                    let _ = conn.execute("UPDATE recordings SET file_path = ?1 WHERE id = ?2", rusqlite::params![fp_upd, id]);
                }
                sv_db::repos::recordings::update_recording_status(conn, id, final_status, Some(bytes), Some(&ended_clone), programs_json.as_deref(), err_clone.as_deref())
            }).await;
            if let Ok(mut g) = mgr.active.lock() {
                g.remove(&id);
            }
            finished.store(true, std::sync::atomic::Ordering::SeqCst);
            done.notify_waiters();
            (mgr.emit_status)(DvrStatusEvent { id, status: final_status, file_path: Some(fp_str), file_size_bytes: bytes, error_message: err_msg });
        });
    }

    fn current_dir(&self) -> PathBuf {
        self.default_dir.read().map(|g| g.clone()).unwrap_or_else(|_| PathBuf::from("."))
    }

    fn current_policy(&self) -> UrlSafetyPolicy {
        self.url_policy.read().map(|g| *g).unwrap_or_else(|_| UrlSafetyPolicy::strict())
    }
}

fn classify_outcome(result: Result<PathBuf, AppError>, fallback_path: PathBuf) -> (RecordingStatus, PathBuf, u64, Option<String>) {
    match result {
        Ok(produced) => {
            let size = std::fs::metadata(&produced).map(|m| m.len()).unwrap_or(0);
            if size > 0 { (RecordingStatus::Completed, produced, size, None) }
            else { let _ = std::fs::remove_file(&produced); (RecordingStatus::Failed, produced, 0, Some("Recording produced no media bytes".to_string())) }
        }
        Err(AppError::Cancelled { .. }) => {
            let size = std::fs::metadata(&fallback_path).map(|m| m.len()).unwrap_or(0);
            if size > 0 { (RecordingStatus::Completed, fallback_path, size, None) }
            else { let _ = std::fs::remove_file(&fallback_path); (RecordingStatus::Failed, fallback_path, 0, None) }
        }
        Err(err) => {
            let size = std::fs::metadata(&fallback_path).map(|m| m.len()).unwrap_or(0);
            let status = if size > 0 { RecordingStatus::Interrupted } else { let _ = std::fs::remove_file(&fallback_path); RecordingStatus::Failed };
            (status, fallback_path, size, Some(redact_error(&err.to_string())))
        }
    }
}
