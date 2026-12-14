use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use sv_core::Playlist;
use sv_db::DbHandle;
use sv_portals::{normalize_watchdog_seconds, PortalHttpClient, StalkerClient, StalkerConfig};
use tokio::sync::watch;

struct WatchdogEntry {
    interval_secs: u32,
    shutdown_tx: watch::Sender<bool>,
}

#[derive(Default)]
pub struct StalkerWatchdogRegistry {
    entries: Mutex<HashMap<String, WatchdogEntry>>,
}

impl StalkerWatchdogRegistry {
    pub fn ensure_active(
        &self,
        playlist: &Playlist,
        db: DbHandle,
        portal_http: PortalHttpClient,
    ) {
        if !playlist.is_full_stalker_portal.unwrap_or(false) && playlist.stalker_token.is_none() {
            return;
        }
        if StalkerConfig::from_playlist(playlist).is_err() {
            return;
        }

        let mut interval_secs = normalize_watchdog_seconds(playlist.stalker_watchdog_timeout);
        let playlist_id = playlist.id.clone();

        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        {
            let mut guard = match self.entries.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if let Some(existing) = guard.get(&playlist_id) {
                if existing.interval_secs == interval_secs && !existing.shutdown_tx.is_closed() {
                    return;
                }
                let _ = existing.shutdown_tx.send(true);
            }
            guard.insert(
                playlist_id.clone(),
                WatchdogEntry {
                    interval_secs,
                    shutdown_tx,
                },
            );
        }

        tauri::async_runtime::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(u64::from(interval_secs)));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            ticker.tick().await;

            loop {
                tokio::select! {
                    biased;
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    _ = ticker.tick() => {
                        let Ok(Some(mut pl)) = db.get_playlist(playlist_id.clone()).await else {
                            break;
                        };
                        if !pl.is_full_stalker_portal.unwrap_or(false) && pl.stalker_token.is_none() {
                            break;
                        }
                        let new_interval = normalize_watchdog_seconds(pl.stalker_watchdog_timeout);
                        if new_interval != interval_secs {
                            interval_secs = new_interval;
                            ticker = tokio::time::interval(Duration::from_secs(u64::from(interval_secs)));
                            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                            ticker.tick().await;
                        }
                        let Ok(cfg) = StalkerConfig::from_playlist(&pl) else {
                            break;
                        };
                        let client = StalkerClient::new(cfg, portal_http.clone());
                        if client.watchdog_ping(false, None).await.is_ok() {
                            let snap = client.snapshot_config().await;
                            let changed = pl.stalker_token != snap.token
                                || pl.stalker_session_identity != snap.session_identity
                                || pl.stalker_watchdog_timeout != snap.watchdog_timeout
                                || pl.stalker_timeslot != snap.timeslot
                                || pl.is_full_stalker_portal != snap.is_full_portal;
                            if changed {
                                pl.stalker_token = snap.token;
                                pl.stalker_session_identity = snap.session_identity;
                                pl.stalker_watchdog_timeout = snap.watchdog_timeout;
                                pl.stalker_timeslot = snap.timeslot;
                                pl.is_full_stalker_portal = snap.is_full_portal;
                                let _ = db.upsert_playlist(pl).await;
                            }
                        }
                    }
                }
            }
        });
    }

    pub fn stop(&self, playlist_id: &str) {
        let mut guard = match self.entries.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(entry) = guard.remove(playlist_id) {
            let _ = entry.shutdown_tx.send(true);
        }
    }

    pub fn stop_all(&self) {
        let mut guard = match self.entries.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        for (_, entry) in guard.drain() {
            let _ = entry.shutdown_tx.send(true);
        }
    }
}

impl Drop for StalkerWatchdogRegistry {
    fn drop(&mut self) {
        self.stop_all();
    }
}
