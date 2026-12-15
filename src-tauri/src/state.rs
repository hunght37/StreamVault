use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use sv_core::{
    clamp_epg_offset_minutes, normalize_parental_lock_relock_minutes, redact_error, AppError,
    DbOperationEvent, HostConnectivityGuard, Playlist, Settings, UrlSafetyPolicy,
};
use sv_db::repos::app_state::get_app_state;
use sv_db::DbHandle;
use sv_media::{
    ArtworkCache, DownloadProgressEvent, DownloadQueueManager, DvrManager, DvrScheduler,
    DvrStatusEvent, MediaToolSettings, ARTWORK_DIRECTORY,
};
use sv_mpv::{
    resolve_cacert_path, ExternalPlayerManager, MpvManager, MpvSessionSnapshot, PowerSaveGuard,
    WglManager,
};
use sv_portals::{PortalCancelToken, PortalHttpClient, PortalStreamResolverImpl};
use sv_remote::{LoopbackProxy, RemoteCommand, RemoteControlServer};
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;
use url::Url;

use crate::stalker_watchdog::StalkerWatchdogRegistry;

pub const APP_STATE_SETTINGS_KEY: &str = "settings";
pub const APP_STATE_PARENTAL_PIN_KEY: &str = "parental_pin_hash";

pub type ProgressEmitter = Arc<dyn Fn(DbOperationEvent) + Send + Sync>;

pub struct AppState {
    pub app_data_dir: PathBuf,
    pub resource_dir: Option<PathBuf>,
    pub cacert_path: Option<PathBuf>,
    pub db: DbHandle,
    pub host_guard: Arc<HostConnectivityGuard>,
    pub portal_http: PortalHttpClient,
    pub resolver: Arc<PortalStreamResolverImpl>,
    pub mpv: Arc<MpvManager>,
    pub wgl: Arc<WglManager>,
    pub wgl_tx: broadcast::Sender<MpvSessionSnapshot>,
    pub external_player: Arc<ExternalPlayerManager>,
    pub artwork_cache: Arc<ArtworkCache>,
    pub download_manager: Arc<DownloadQueueManager>,
    pub dvr_manager: Arc<DvrManager>,
    pub dvr_scheduler: Arc<DvrScheduler>,
    pub loopback_proxy: Arc<LoopbackProxy>,
    pub remote_server: Arc<RemoteControlServer>,
    pub remote_cmd_tx: broadcast::Sender<RemoteCommand>,
    pub settings: RwLock<Settings>,
    pub parental_unlocked: RwLock<bool>,
    pub pending_open_file: Mutex<Option<String>>,
    portal_cancels: Mutex<HashMap<String, PortalCancelToken>>,
    stalker_watchdogs: StalkerWatchdogRegistry,
}

impl AppState {
    pub async fn init(
        app: &AppHandle,
        app_data_dir: PathBuf,
        resource_dir: Option<PathBuf>,
        initial_open_file: Option<String>,
    ) -> Result<Self, AppError> {
        std::fs::create_dir_all(&app_data_dir)?;
        let db_path = app_data_dir.join("streamvault.db");

        let app_for_db = app.clone();
        let db_progress: sv_db::ProgressCallback = Arc::new(move |evt: DbOperationEvent| {
            let _ = app_for_db.emit("db://operation-progress", evt);
        });
        let db = DbHandle::open_with_progress(&db_path, Some(db_progress))?;

        let settings = load_initial_settings(&db).await;
        let parental_locked_on_start = settings.parental_lock_enabled;
        db.set_parental_lock_active(parental_locked_on_start);

        let host_guard = Arc::new(HostConnectivityGuard::new());
        host_guard.set_enabled(settings.portal_connectivity_guard);

        let portal_http = PortalHttpClient::new(Arc::clone(&host_guard), UrlSafetyPolicy::strict())?;
        let resolver = Arc::new(PortalStreamResolverImpl::new(db.clone(), portal_http.clone()));

        let cacert_override = resource_dir.as_ref().map(|d| d.join("cacert.pem"));
        let cacert_path = resolve_cacert_path(cacert_override.as_deref());

        let mpv = Arc::new(MpvManager::new());
        let (wgl_tx, _) = broadcast::channel(64);
        let wgl_power_save = Arc::new(PowerSaveGuard::new());
        let wgl = Arc::new(WglManager::new(wgl_tx.clone(), wgl_power_save));
        let external_player = Arc::new(ExternalPlayerManager::new());

        let artwork_dir = app_data_dir.join(ARTWORK_DIRECTORY);
        let artwork_cache = Arc::new(ArtworkCache::new(artwork_dir));
        let _ = artwork_cache.load_index();

        let tools = build_media_tool_settings(&settings, resource_dir.as_deref());
        let download_dir = resolve_download_dir(&app_data_dir, &settings);
        let recording_dir = resolve_recording_dir(&app_data_dir, &settings);

        let app_for_dl = app.clone();
        let dl_emit = Arc::new(move |evt: DownloadProgressEvent| {
            let _ = app_for_dl.emit("download://progress", evt);
        });
        let download_manager = DownloadQueueManager::new(
            db.clone(),
            download_dir,
            tools.clone(),
            UrlSafetyPolicy::strict(),
            Some(resolver.clone()),
            dl_emit,
        );

        let app_for_dvr = app.clone();
        let dvr_emit = Arc::new(move |evt: DvrStatusEvent| {
            let _ = app_for_dvr.emit("dvr://status", evt);
        });
        let dvr_manager = DvrManager::new(
            db.clone(),
            recording_dir,
            tools,
            dvr_base_policy(&settings),
            dvr_emit,
        );
        dvr_manager.set_url_policy_resolver(Some(build_dvr_url_policy_resolver(&settings)));
        let dvr_scheduler =
            DvrScheduler::new(db.clone(), Arc::clone(&dvr_manager), Some(resolver.clone()));

        let loopback_proxy = Arc::new(
            LoopbackProxy::start()
                .await
                .map_err(|e| AppError::internal(format!("Loopback proxy failed: {e}")))?,
        );

        let remote_server = Arc::new(RemoteControlServer::new());
        let (remote_cmd_tx, _) = broadcast::channel(32);
        if settings.remote_control {
            if let Err(err) = remote_server
                .start(settings.remote_control_port, remote_cmd_tx.clone())
                .await
            {
                eprintln!(
                    "StreamVault remote control failed to start on port {}: {}",
                    settings.remote_control_port,
                    redact_error(&err.to_string())
                );
            }
        }

        Ok(Self {
            app_data_dir,
            resource_dir,
            cacert_path,
            db,
            host_guard,
            portal_http,
            resolver,
            mpv,
            wgl,
            wgl_tx,
            external_player,
            artwork_cache,
            download_manager,
            dvr_manager,
            dvr_scheduler,
            loopback_proxy,
            remote_server,
            remote_cmd_tx,
            settings: RwLock::new(settings),
            parental_unlocked: RwLock::new(!parental_locked_on_start),
            pending_open_file: Mutex::new(initial_open_file),
            portal_cancels: Mutex::new(HashMap::new()),
            stalker_watchdogs: StalkerWatchdogRegistry::default(),
        })
    }

    pub fn current_settings(&self) -> Settings {
        match self.settings.read() {
            Ok(g) => g.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    pub fn is_parental_unlocked(&self) -> bool {
        match self.parental_unlocked.read() {
            Ok(g) => *g,
            Err(poisoned) => *poisoned.into_inner(),
        }
    }

    pub fn set_parental_unlocked(&self, unlocked: bool) {
        if let Ok(mut g) = self.parental_unlocked.write() {
            *g = unlocked;
        }
        self.sync_parental_lock();
    }

    pub fn sync_parental_lock(&self) {
        let enabled = self.current_settings().parental_lock_enabled;
        let unlocked = self.is_parental_unlocked();
        self.db.set_parental_lock_active(enabled && !unlocked);
    }

    pub fn media_tool_settings(&self) -> MediaToolSettings {
        let settings = self.current_settings();
        build_media_tool_settings(&settings, self.resource_dir.as_deref())
    }

    pub fn default_download_dir(&self) -> PathBuf {
        resolve_download_dir(&self.app_data_dir, &self.current_settings())
    }

    pub fn default_recording_dir(&self) -> PathBuf {
        resolve_recording_dir(&self.app_data_dir, &self.current_settings())
    }

    pub fn url_safety_policy_for(&self, raw_url: &str) -> UrlSafetyPolicy {
        let settings = self.current_settings();
        if is_trusted_private_epg_url(&settings, raw_url) {
            UrlSafetyPolicy::allow_private()
        } else {
            UrlSafetyPolicy::strict()
        }
    }

    pub fn dvr_url_safety_policy_for(&self, raw_url: &str) -> UrlSafetyPolicy {
        let settings = self.current_settings();
        dvr_url_safety_policy_for_settings(&settings, raw_url)
    }

    pub fn apply_settings_side_effects(&self, settings: &Settings) {
        if let Ok(mut g) = self.settings.write() {
            *g = settings.clone();
        }
        self.host_guard.set_enabled(settings.portal_connectivity_guard);
        let tools = build_media_tool_settings(settings, self.resource_dir.as_deref());
        self.download_manager.update_tools(tools.clone());
        self.download_manager
            .update_download_dir(resolve_download_dir(&self.app_data_dir, settings));
        self.dvr_manager.update_tools(tools);
        self.dvr_manager
            .update_recording_dir(resolve_recording_dir(&self.app_data_dir, settings));
        self.dvr_manager.update_url_policy(dvr_base_policy(settings));
        self.dvr_manager
            .set_url_policy_resolver(Some(build_dvr_url_policy_resolver(settings)));
        self.sync_parental_lock();
    }

    pub fn register_portal_cancel(&self, operation_id: &str) -> PortalCancelToken {
        let tok = PortalCancelToken::with_operation_id(operation_id);
        if let Ok(mut guard) = self.portal_cancels.lock() {
            guard.insert(operation_id.to_string(), tok.clone());
        }
        tok
    }

    pub fn remove_portal_cancel(&self, operation_id: &str) {
        if let Ok(mut guard) = self.portal_cancels.lock() {
            guard.remove(operation_id);
        }
    }

    pub fn cancel_operation(&self, operation_id: &str) -> bool {
        let db_cancelled = self.db.cancel_operation(operation_id);
        let portal_cancelled = if let Ok(guard) = self.portal_cancels.lock() {
            if let Some(tok) = guard.get(operation_id) {
                tok.cancel();
                true
            } else {
                false
            }
        } else {
            false
        };
        db_cancelled || portal_cancelled
    }

    pub fn set_pending_open_file(&self, path: String) {
        if let Ok(mut guard) = self.pending_open_file.lock() {
            *guard = Some(path);
        }
    }

    pub fn consume_pending_open_file(&self) -> Option<String> {
        self.pending_open_file.lock().ok().and_then(|mut g| g.take())
    }

    pub fn ensure_stalker_watchdog(&self, playlist: &Playlist) {
        self.stalker_watchdogs
            .ensure_active(playlist, self.db.clone(), self.portal_http.clone());
    }

    pub fn stop_stalker_watchdog(&self, playlist_id: &str) {
        self.stalker_watchdogs.stop(playlist_id);
    }

    pub fn stop_all_stalker_watchdogs(&self) {
        self.stalker_watchdogs.stop_all();
    }
}

pub fn normalize_settings(mut settings: Settings) -> Settings {
    settings.epg_offset_minutes = clamp_epg_offset_minutes(settings.epg_offset_minutes);
    settings.parental_lock_relock_minutes =
        normalize_parental_lock_relock_minutes(settings.parental_lock_relock_minutes);
    if settings.remote_control_port == 0 {
        settings.remote_control_port = sv_core::DEFAULT_REMOTE_CONTROL_PORT;
    }
    settings
}

async fn load_initial_settings(db: &DbHandle) -> Settings {
    let raw = db
        .read(|conn| get_app_state(conn, APP_STATE_SETTINGS_KEY))
        .await
        .ok()
        .flatten();
    match raw.and_then(|json| serde_json::from_str::<Settings>(&json).ok()) {
        Some(s) => normalize_settings(s),
        None => Settings::default(),
    }
}

fn build_media_tool_settings(settings: &Settings, resource_dir: Option<&Path>) -> MediaToolSettings {
    MediaToolSettings {
        n_m3u8dl_re_path: settings.n_m3u8dl_re_path.clone(),
        ffmpeg_path: settings.ffmpeg_path.clone(),
        resource_dir: resource_dir.map(Path::to_path_buf),
    }
}

fn resolve_download_dir(app_data_dir: &Path, settings: &Settings) -> PathBuf {
    settings
        .download_folder
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| app_data_dir.join("downloads"))
}

fn resolve_recording_dir(app_data_dir: &Path, settings: &Settings) -> PathBuf {
    settings
        .recording_folder
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| app_data_dir.join("recordings"))
}

pub fn dvr_url_safety_policy_for_settings(settings: &Settings, raw_url: &str) -> UrlSafetyPolicy {
    if settings.allow_private_network_dvr || is_trusted_private_epg_url(settings, raw_url) {
        UrlSafetyPolicy::allow_private()
    } else {
        UrlSafetyPolicy::strict()
    }
}

fn dvr_base_policy(settings: &Settings) -> UrlSafetyPolicy {
    if settings.allow_private_network_dvr {
        UrlSafetyPolicy::allow_private()
    } else {
        UrlSafetyPolicy::strict()
    }
}

fn build_dvr_url_policy_resolver(settings: &Settings) -> sv_media::dvr_manager::UrlPolicyResolver {
    let snapshot = settings.clone();
    Arc::new(move |raw_url| dvr_url_safety_policy_for_settings(&snapshot, raw_url))
}

pub fn is_trusted_private_epg_url(settings: &Settings, raw_url: &str) -> bool {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return false;
    }
    let parsed_target = Url::parse(trimmed).ok();
    settings.trusted_private_network_epg_urls.iter().any(|entry| {
        let cand = entry.trim();
        if cand.is_empty() {
            return false;
        }
        if trimmed == cand {
            return true;
        }
        match (&parsed_target, Url::parse(cand).ok()) {
            (Some(t), Some(c)) => t.origin() == c.origin(),
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dvr_url_safety_policy_respects_toggle_and_trusted_list() {
        let mut settings = Settings::default();
        assert_eq!(
            dvr_url_safety_policy_for_settings(&settings, "http://192.168.1.50:8080/live.ts"),
            UrlSafetyPolicy::strict()
        );

        settings.trusted_private_network_epg_urls =
            vec!["http://192.168.1.50:8080/guide.xml".to_string()];
        assert_eq!(
            dvr_url_safety_policy_for_settings(&settings, "http://192.168.1.50:8080/live.ts"),
            UrlSafetyPolicy::allow_private()
        );
        assert_eq!(
            dvr_url_safety_policy_for_settings(&settings, "http://192.168.1.500:8080/live.ts"),
            UrlSafetyPolicy::strict()
        );
        assert_eq!(
            dvr_url_safety_policy_for_settings(&settings, "http://192.168.1.5:8080/live.ts"),
            UrlSafetyPolicy::strict()
        );
        assert_eq!(
            dvr_url_safety_policy_for_settings(&settings, "http://192.168.1.99:8080/live.ts"),
            UrlSafetyPolicy::strict()
        );

        settings.allow_private_network_dvr = true;
        assert_eq!(
            dvr_url_safety_policy_for_settings(&settings, "http://192.168.1.99:8080/live.ts"),
            UrlSafetyPolicy::allow_private()
        );
    }
}
