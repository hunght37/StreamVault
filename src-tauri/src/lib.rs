pub mod commands;
pub mod protocols;
pub mod stalker_watchdog;
pub mod state;

use sv_media::recover_stale_recordings_on_startup;
use sv_mpv::MpvSessionSnapshot;
use sv_remote::RemoteCommand;
use tauri::http::{header, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use tokio::sync::broadcast;

use crate::protocols::{handle_artwork_protocol, handle_frame_protocol, TAURI_ORIGIN};
use crate::state::AppState;

pub fn find_m3u_cli_arg<I>(args: I) -> Option<String>
where
    I: IntoIterator<Item = String>,
{
    for arg in args {
        let trimmed = arg.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.ends_with(".m3u") || lower.ends_with(".m3u8") {
            return Some(trimmed.to_string());
        }
    }
    None
}

fn spawn_event_forwarders(app: &AppHandle, state: &AppState) {
    let mut mpv_rx = state.mpv.subscribe_snapshots();
    let app_mpv = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match mpv_rx.recv().await {
                Ok(snap) => emit_mpv_snapshot(&app_mpv, snap),
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    let mut wgl_rx = state.wgl_tx.subscribe();
    let app_wgl = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match wgl_rx.recv().await {
                Ok(snap) => emit_mpv_snapshot(&app_wgl, snap),
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    let mut remote_rx = state.remote_cmd_tx.subscribe();
    let app_remote = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match remote_rx.recv().await {
                Ok(cmd) => emit_remote_command(&app_remote, cmd),
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    let db = state.db.clone();
    tauri::async_runtime::spawn(async move {
        let _ = recover_stale_recordings_on_startup(&db).await;
    });
}

fn emit_mpv_snapshot(app: &AppHandle, snapshot: MpvSessionSnapshot) {
    let _ = app.emit("mpv://snapshot", snapshot);
}

fn emit_remote_command(app: &AppHandle, cmd: RemoteCommand) {
    let _ = app.emit("remote://command", cmd);
}

fn service_unavailable_cors() -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::SERVICE_UNAVAILABLE)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, TAURI_ORIGIN)
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

pub(crate) async fn shutdown_runtime_services(state: &AppState) {
    state.stop_all_stalker_watchdogs();
    state.mpv.dispose_all();
    state.wgl.dispose_all();
    let _ = state.external_player.close_external_player(None);
    state.download_manager.shutdown();
    state.dvr_scheduler.shutdown();
    state.dvr_manager.shutdown().await;
    state.remote_server.stop().await;
    state.loopback_proxy.stop().await;
    let _ = state
        .db
        .drain_and_shutdown(std::time::Duration::from_secs(3))
        .await;
}

pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .register_uri_scheme_protocol("streamvault-artwork", |ctx, request| {
            let app = ctx.app_handle();
            match app.try_state::<AppState>() {
                Some(state) => handle_artwork_protocol(&state.artwork_cache, &request),
                None => service_unavailable_cors(),
            }
        })
        .register_uri_scheme_protocol("svframe", |ctx, request| {
            let app = ctx.app_handle();
            match app.try_state::<AppState>() {
                Some(state) => handle_frame_protocol(&state.wgl, &request),
                None => service_unavailable_cors(),
            }
        })
        .setup(|app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())
                .map_err(|e| std::io::Error::other(e.to_string()))?;

            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            let resource_dir = app.path().resource_dir().ok();
            let initial_open = find_m3u_cli_arg(std::env::args().skip(1));

            let state = tauri::async_runtime::block_on(AppState::init(
                app.handle(),
                app_data_dir,
                resource_dir,
                initial_open.clone(),
            ))
            .map_err(|e| std::io::Error::other(e.to_string()))?;

            spawn_event_forwarders(app.handle(), &state);
            if let Some(path) = initial_open {
                let _ = app.handle().emit("app://open-file", path);
            }
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // settings
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::set_parental_pin,
            commands::settings::verify_parental_pin,
            commands::settings::lock_parental,
            commands::settings::get_parental_status,
            commands::settings::reset_app_data,
            commands::settings::prepare_for_update_restart,
            // playlists
            commands::playlists::import_m3u_url,
            commands::playlists::import_m3u_file,
            commands::playlists::import_m3u_text,
            commands::playlists::add_xtream_source,
            commands::playlists::add_stalker_source,
            commands::playlists::list_playlists,
            commands::playlists::get_playlist,
            commands::playlists::update_playlist,
            commands::playlists::refresh_playlist,
            commands::playlists::delete_playlist,
            commands::playlists::export_m3u,
            commands::playlists::cancel_db_operation,
            commands::playlists::export_backup_json,
            commands::playlists::import_backup_json,
            commands::playlists::consume_pending_open_file,
            // catalog
            commands::catalog::get_categories,
            commands::catalog::set_category_visibility,
            commands::catalog::set_category_locks,
            commands::catalog::get_content_page,
            commands::catalog::get_xtream_recently_added,
            commands::catalog::global_search,
            commands::catalog::get_vod_alternatives,
            commands::catalog::pin_vod_source,
            commands::catalog::clear_vod_source_pin,
            commands::catalog::get_storage_usage,
            // collections
            commands::collections::toggle_favorite,
            commands::collections::list_favorites,
            commands::collections::reorder_favorites,
            commands::collections::record_recently_viewed,
            commands::collections::list_recently_viewed,
            commands::collections::clear_recently_viewed,
            commands::collections::save_playback_position,
            commands::collections::get_playback_position,
            commands::collections::list_continue_watching,
            // portals
            commands::portals::xtream_get_account_info,
            commands::portals::xtream_get_vod_info,
            commands::portals::xtream_get_series_info,
            commands::portals::xtream_get_short_epg,
            commands::portals::xtream_get_full_epg,
            commands::portals_stalker::stalker_discover,
            commands::portals_stalker::stalker_get_account_info,
            commands::portals_stalker::stalker_get_ordered_list,
            commands::portals_stalker::stalker_get_seasons,
            commands::portals_stalker::stalker_resolve_episode,
            commands::portals_stalker::stalker_create_link,
            commands::portals_stalker::stalker_get_short_epg,
            commands::portals_stalker::stalker_get_epg_info,
            commands::portals_stalker::stalker_watchdog_ping,
            commands::portals::reset_host_connectivity_guard,
            // epg
            commands::epg::import_xmltv,
            commands::epg::import_xmltv_text,
            commands::epg::import_xmltv_file,
            commands::epg::get_epg_channels,
            commands::epg::get_epg_programs,
            commands::epg::get_now_playing_batch,
            commands::epg::save_epg_mapping,
            commands::epg::delete_epg_mapping,
            // tmdb
            commands::tmdb::tmdb_search,
            commands::tmdb::tmdb_details,
            commands::tmdb::tmdb_person,
            commands::tmdb::tmdb_trending,
            commands::tmdb::tmdb_recommendations,
            commands::tmdb::tmdb_validate_key,
            commands::tmdb::tmdb_clear_cache,
            // player
            commands::player::mpv_create_hwnd_session,
            commands::player::mpv_create_wgl_session,
            commands::player::mpv_load_stream,
            commands::player::mpv_set_bounds,
            commands::player::mpv_set_hidden,
            commands::player::mpv_command,
            commands::player::mpv_get_frame,
            commands::player::mpv_dispose_session,
            commands::player::mpv_multiview_set_audio_slot,
            commands::player::launch_external_player,
            commands::player::close_external_player,
            commands::player::get_shaka_proxy_url,
            // downloads
            commands::downloads::download_enqueue,
            commands::downloads::download_pause,
            commands::downloads::download_resume,
            commands::downloads::download_cancel,
            commands::downloads::download_retry,
            commands::downloads::download_remove,
            commands::downloads::download_clear_completed,
            commands::downloads::download_redownload_missing,
            commands::downloads::download_list,
            commands::downloads::download_reveal_file,
            commands::downloads::media_tools_status,
            commands::downloads::artwork_cache_url,
            // dvr
            commands::dvr::dvr_start_manual,
            commands::dvr::dvr_stop,
            commands::dvr::dvr_schedule,
            commands::dvr::dvr_cancel_schedule,
            commands::dvr::dvr_list,
            commands::dvr::dvr_delete_recording,
            // remote
            commands::remote::remote_get_status,
            commands::remote::remote_update_status,
            commands::remote::remote_start_server,
            commands::remote::remote_stop_server,
        ]);

    let app = match builder.build(tauri::generate_context!()) {
        Ok(app) => app,
        Err(err) => {
            eprintln!("StreamVault failed to start: {err}");
            return;
        }
    };

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                tauri::async_runtime::block_on(shutdown_runtime_services(&state));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::find_m3u_cli_arg;

    #[test]
    fn cli_arg_finder_selects_m3u_and_m3u8_and_skips_flags() {
        let args = vec![
            "--devtools".to_string(),
            "C:\\Playlists\\channels.m3u8".to_string(),
        ];
        assert_eq!(
            find_m3u_cli_arg(args),
            Some("C:\\Playlists\\channels.m3u8".to_string())
        );

        let no_match = vec!["--flag".to_string(), "notes.txt".to_string()];
        assert_eq!(find_m3u_cli_arg(no_match), None);
    }

    #[test]
    fn default_capability_includes_window_maximize_and_fullscreen_queries() {
        let raw = include_str!("../capabilities/default.json");
        let parsed: serde_json::Value =
            serde_json::from_str(raw).expect("valid capabilities json");
        let perms = parsed["permissions"]
            .as_array()
            .expect("permissions array");
        let has = |perm: &str| perms.iter().any(|v| v.as_str() == Some(perm));
        assert!(has("core:window:allow-toggle-maximize"));
        assert!(has("core:window:allow-is-maximized"));
        assert!(has("core:window:allow-is-fullscreen"));
        assert!(has("updater:default"));
        assert!(has("process:allow-restart"));
    }
}
