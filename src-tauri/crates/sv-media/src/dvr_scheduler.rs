use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use sv_core::{
    redact_error, AppError, DvrRecorderKind, DvrSource, DvrStreamResolver, RecordingItem,
    RecordingSourceType, RecordingStatus,
};
use sv_db::DbHandle;
use tokio::sync::Notify;

use crate::dvr_manager::DvrManager;
pub use crate::dvr_recovery::{is_pid_alive, recover_stale_recordings_on_startup};

const POLL_INTERVAL: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct DvrScheduleRequest {
    pub source: DvrSource,
    pub scheduled_start: String,
    pub scheduled_stop: String,
    pub channel_name: String,
    pub channel_logo_url: Option<String>,
    pub playlist_id: Option<String>,
    pub playlist_name: Option<String>,
    pub source_type: Option<RecordingSourceType>,
    pub epg_channel_id: Option<String>,
    pub program_title: Option<String>,
    pub program_description: Option<String>,
    pub recording_directory: Option<String>,
    pub source_item_key: Option<String>,
    pub request_headers: Option<std::collections::BTreeMap<String, String>>,
}

pub struct DvrScheduler {
    db: DbHandle,
    dvr: Arc<DvrManager>,
    resolver: Option<Arc<dyn DvrStreamResolver>>,
    notify: Arc<Notify>,
    shutdown: Arc<std::sync::atomic::AtomicBool>,
}

impl DvrScheduler {
    pub fn new(
        db: DbHandle,
        dvr: Arc<DvrManager>,
        resolver: Option<Arc<dyn DvrStreamResolver>>,
    ) -> Arc<Self> {
        let sched = Arc::new(Self {
            db,
            dvr,
            resolver,
            notify: Arc::new(Notify::new()),
            shutdown: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        });
        Self::spawn_loop(Arc::clone(&sched));
        sched
    }

    pub async fn schedule(&self, req: DvrScheduleRequest) -> Result<RecordingItem, AppError> {
        let start_dt = DateTime::parse_from_rfc3339(req.scheduled_start.trim())
            .map_err(|_| AppError::validation("Invalid scheduled_start timestamp"))?
            .with_timezone(&Utc);
        let stop_dt = DateTime::parse_from_rfc3339(req.scheduled_stop.trim())
            .map_err(|_| AppError::validation("Invalid scheduled_stop timestamp"))?
            .with_timezone(&Utc);
        let now = Utc::now();
        if stop_dt <= start_dt || stop_dt <= now {
            return Err(AppError::validation(
                "Scheduled recording stop time must be in the future and after start time",
            ));
        }

        let source_json = serde_json::to_string(&req.source)
            .map_err(|e| AppError::internal(e.to_string()))?;
        let persisted_url = match &req.source {
            DvrSource::M3u { stream_url, .. } => Some(stream_url.clone()),
            _ => None,
        };
        let row = RecordingItem {
            id: 0,
            session_id: None,
            owner_pid: None,
            status: RecordingStatus::Scheduled,
            recorder_kind: DvrRecorderKind::DvrScheduled,
            file_path: Some(String::new()),
            file_size_bytes: 0,
            channel_name: req.channel_name,
            channel_logo_url: req.channel_logo_url,
            playlist_id: req.playlist_id,
            playlist_name: req.playlist_name,
            source_type: req.source_type,
            epg_channel_id: req.epg_channel_id,
            program_title: req.program_title,
            program_description: req.program_description,
            program_start: Some(start_dt.to_rfc3339()),
            program_stop: Some(stop_dt.to_rfc3339()),
            programs_json: None,
            error_message: None,
            started_at: Some(start_dt.to_rfc3339()),
            ended_at: None,
            stream_url: persisted_url,
            request_headers: req.request_headers,
            dvr_source_json: Some(source_json),
            scheduled_start: Some(start_dt.to_rfc3339()),
            scheduled_stop: Some(stop_dt.to_rfc3339()),
            recording_directory: req.recording_directory,
            source_item_key: req.source_item_key,
            created_at: String::new(),
            updated_at: String::new(),
        };

        let inserted = self
            .db
            .write("dvr-schedule", move |conn, _| {
                let id = sv_db::repos::recordings::create_recording(conn, &row)?;
                sv_db::repos::recordings::get_recording(conn, id)?
                    .ok_or_else(|| AppError::not_found(format!("recording {id}")))
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))?;

        self.notify.notify_one();
        Ok(inserted)
    }

    pub async fn cancel_schedule(&self, id: i64) -> Result<bool, AppError> {
        let deleted = self
            .db
            .write(format!("dvr-cancel-sched-{id}"), move |conn, _| {
                let changes = conn
                    .execute(
                        "DELETE FROM recordings WHERE id = ?1 AND status = 'scheduled'",
                        [id],
                    )
                    .map_err(|e| AppError::database(e.to_string()))?;
                Ok(changes > 0)
            })
            .await
            .map_err(|e| AppError::database(e.to_string()))?;
        Ok(deleted)
    }

    pub async fn tick(&self) -> Result<(), AppError> {
        let rows = self
            .db
            .read(sv_db::repos::recordings::list_scheduled_recordings)
            .await
            .map_err(|e| AppError::database(e.to_string()))?;

        let now = Utc::now();
        for row in rows {
            let start_dt = row
                .scheduled_start
                .as_deref()
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|d| d.with_timezone(&Utc));
            let stop_dt = row
                .scheduled_stop
                .as_deref()
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|d| d.with_timezone(&Utc));

            let (Some(start), Some(stop)) = (start_dt, stop_dt) else {
                self.mark_failed(row.id, "INVALID_SCHEDULE").await;
                continue;
            };
            if stop <= now || stop <= start {
                self.mark_failed(row.id, "MISSED_SCHEDULE").await;
                continue;
            }
            if start <= now {
                self.launch_due_row(row, stop).await;
            }
        }
        Ok(())
    }

    pub fn shutdown(&self) {
        self.shutdown.store(true, std::sync::atomic::Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    fn spawn_loop(sched: Arc<Self>) {
        tokio::spawn(async move {
            loop {
                if sched.shutdown.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                let _ = sched.tick().await;
                tokio::select! {
                    _ = tokio::time::sleep(POLL_INTERVAL) => {}
                    _ = sched.notify.notified() => {}
                }
            }
        });
    }

    async fn mark_failed(&self, id: i64, reason: &str) {
        let msg = reason.to_string();
        let _ = self
            .db
            .write(format!("dvr-sched-fail-{id}"), move |conn, _| {
                sv_db::repos::recordings::update_recording_status(
                    conn,
                    id,
                    RecordingStatus::Failed,
                    None,
                    Some(&Utc::now().to_rfc3339()),
                    None,
                    Some(&msg),
                )
            })
            .await;
    }

    async fn launch_due_row(&self, row: RecordingItem, stop_dt: DateTime<Utc>) {
        let row_id = row.id;
        let resolved = match self.resolve_stream(&row).await {
            Ok(info) => info,
            Err(err) => {
                self.mark_failed(row_id, &redact_error(&err.to_string())).await;
                return;
            }
        };

        let mut merged_headers = row.request_headers.clone().unwrap_or_default();
        for (k, v) in resolved.headers {
            merged_headers.entry(k).or_insert(v);
        }
        let headers_opt = if merged_headers.is_empty() {
            None
        } else {
            Some(merged_headers)
        };

        if let Err(err) = self
            .dvr
            .start_scheduled_row(row, resolved.stream_url, headers_opt, resolved.drm)
            .await
        {
            self.mark_failed(row_id, &redact_error(&err.to_string())).await;
            return;
        }

        let remaining = (stop_dt - Utc::now()).to_std().unwrap_or(Duration::ZERO);
        let dvr = Arc::clone(&self.dvr);
        tokio::spawn(async move {
            tokio::time::sleep(remaining).await;
            let _ = dvr.stop(row_id).await;
        });
    }

    async fn resolve_stream(
        &self,
        row: &RecordingItem,
    ) -> Result<sv_core::ResolvedStreamInfo, AppError> {
        if let Some(ref json) = row.dvr_source_json {
            let source: DvrSource = serde_json::from_str(json)
                .map_err(|_| AppError::validation("Invalid dvr_source_json payload"))?;
            if let DvrSource::M3u { stream_url, .. } = &source {
                let url = row
                    .stream_url
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(stream_url)
                    .to_string();
                return Ok(sv_core::ResolvedStreamInfo {
                    stream_url: url,
                    headers: row.request_headers.clone().unwrap_or_default(),
                    drm: None,
                    source_kind: None,
                });
            }
            if let Some(ref resolver) = self.resolver {
                return resolver.resolve_dvr_stream(&source).await;
            }
            return Err(AppError::internal(
                "No DvrStreamResolver configured for portal DVR source",
            ));
        }

        if let Some(ref url) = row.stream_url {
            return Ok(sv_core::ResolvedStreamInfo {
                stream_url: url.clone(),
                headers: row.request_headers.clone().unwrap_or_default(),
                drm: None,
                source_kind: None,
            });
        }

        Err(AppError::validation("Scheduled recording is missing stream source"))
    }
}
