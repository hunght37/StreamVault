use chrono::Utc;
use sv_core::{
    AppError, BackupManifest, BackupPlaylistEntry, BackupSettings, M3uBackupSource,
    M3uBackupUserState, Playlist, PlaylistType, StalkerBackupConnection, StalkerBackupUserState,
    XtreamBackupConnection, XtreamBackupUserState, XtreamContentType, BACKUP_MANIFEST_KIND,
    BACKUP_MANIFEST_VERSION,
};
use sv_db::repos::{
    categories::get_all_categories,
    collections::{list_favorites, list_recently_viewed},
};

use crate::commands::playlist_refresh::serialize_channels_to_m3u;
use crate::state::AppState;

pub async fn export_backup(
    state: &AppState,
    include_secrets: bool,
) -> Result<BackupManifest, AppError> {
    let settings = state.current_settings();
    let playlists = state.db.list_playlists().await?;
    let mut entries = Vec::with_capacity(playlists.len());

    for pl in playlists {
        let full = state.db.get_playlist(pl.id.clone()).await?.unwrap_or(pl);
        let entry = match full.playlist_type.unwrap_or(PlaylistType::M3uText) {
            PlaylistType::M3uFile | PlaylistType::M3uText | PlaylistType::M3uUrl => {
                export_m3u_entry(state, full).await?
            }
            PlaylistType::Xtream => export_xtream_entry(state, full, include_secrets).await?,
            PlaylistType::Stalker => export_stalker_entry(full, include_secrets),
        };
        entries.push(entry);
    }

    Ok(BackupManifest {
        kind: BACKUP_MANIFEST_KIND.to_string(),
        version: BACKUP_MANIFEST_VERSION,
        exported_at: Utc::now().to_rfc3339(),
        include_secrets,
        settings: Some(BackupSettings {
            epg_urls: settings.epg_url,
        }),
        playlists: entries,
    })
}

async fn export_m3u_entry(
    state: &AppState,
    full: Playlist,
) -> Result<BackupPlaylistEntry, AppError> {
    let pid = full.id.clone();
    let kind = match full.playlist_type {
        Some(PlaylistType::M3uFile) => "file",
        Some(PlaylistType::M3uUrl) => "url",
        _ => "text",
    };
    let raw_m3u = serialize_channels_to_m3u(&full);
    let favs = state
        .db
        .read({
            let pid = pid.clone();
            move |conn| list_favorites(conn, Some(&pid), None, true, false, 500)
        })
        .await?
        .into_iter()
        .map(|f| f.title)
        .collect();
    let recent = state
        .db
        .read(move |conn| list_recently_viewed(conn, Some(&pid), false, 200))
        .await?
        .into_iter()
        .filter_map(|r| serde_json::to_value(r).ok())
        .collect();

    Ok(BackupPlaylistEntry::M3u {
        exported_id: full.id,
        title: full.title,
        auto_refresh: full.auto_refresh,
        position: full.position,
        auto_import_epg: full.auto_import_epg,
        epg_urls: full.epg_urls,
        manual_epg_urls: full.manual_epg_urls,
        disabled_epg_urls: full.disabled_epg_urls,
        source: M3uBackupSource {
            kind: kind.to_string(),
            raw_m3u,
            url: full.url,
            user_agent: full.user_agent,
            referrer: full.referrer,
            origin: full.origin,
            file_path_hint: full.file_path,
        },
        user_state: M3uBackupUserState {
            favorites: favs,
            recently_viewed: recent,
            hidden_group_titles: full.hidden_group_titles.unwrap_or_default(),
            locked_group_titles: None,
        },
    })
}

async fn export_xtream_entry(
    state: &AppState,
    full: Playlist,
    include_secrets: bool,
) -> Result<BackupPlaylistEntry, AppError> {
    let pid = full.id.clone();
    let mut hidden_cats = Vec::new();
    let mut locked_cats = Vec::new();
    for ct in [
        XtreamContentType::Live,
        XtreamContentType::Movies,
        XtreamContentType::Series,
    ] {
        let rows = state
            .db
            .read({
                let pid = pid.clone();
                move |conn| get_all_categories(conn, &pid, ct)
            })
            .await?;
        for r in rows {
            if r.hidden {
                hidden_cats.push(serde_json::json!({
                    "type": r.category_type,
                    "xtreamId": r.xtream_id,
                }));
            }
            if r.locked {
                locked_cats.push(serde_json::json!({
                    "type": r.category_type,
                    "xtreamId": r.xtream_id,
                }));
            }
        }
    }
    let favs = state
        .db
        .read({
            let pid = pid.clone();
            move |conn| list_favorites(conn, Some(&pid), None, true, false, 500)
        })
        .await?
        .into_iter()
        .filter_map(|f| serde_json::to_value(f).ok())
        .collect();
    let recent = state
        .db
        .read(move |conn| list_recently_viewed(conn, Some(&pid), false, 200))
        .await?
        .into_iter()
        .filter_map(|r| serde_json::to_value(r).ok())
        .collect();

    Ok(BackupPlaylistEntry::Xtream {
        exported_id: full.id,
        title: full.title,
        auto_refresh: full.auto_refresh,
        position: full.position,
        xtream_content_types: full.xtream_content_types,
        connection: XtreamBackupConnection {
            server_url: full.server_url.unwrap_or_default(),
            username: full.username.unwrap_or_default(),
            password: if include_secrets { full.password } else { None },
            user_agent: full.user_agent,
            referrer: full.referrer,
            origin: full.origin,
        },
        user_state: XtreamBackupUserState {
            hidden_categories: hidden_cats,
            favorites: favs,
            recently_viewed: recent,
            playback_positions: Vec::new(),
            source_pins: None,
            locked_categories: if locked_cats.is_empty() {
                None
            } else {
                Some(locked_cats)
            },
        },
    })
}

fn export_stalker_entry(full: Playlist, include_secrets: bool) -> BackupPlaylistEntry {
    BackupPlaylistEntry::Stalker {
        exported_id: full.id,
        title: full.title,
        auto_refresh: full.auto_refresh,
        position: full.position,
        connection: StalkerBackupConnection {
            portal_url: full.portal_url.unwrap_or_default(),
            mac_address: full.mac_address.unwrap_or_default(),
            is_full_stalker_portal: full.is_full_stalker_portal,
            username: full.username,
            password: if include_secrets { full.password } else { None },
            user_agent: full.user_agent,
            referrer: full.referrer,
            origin: full.origin,
            stalker_serial_number: full.stalker_serial_number,
            stalker_device_id1: full.stalker_device_id1,
            stalker_device_id2: full.stalker_device_id2,
            stalker_signature1: full.stalker_signature1,
            stalker_signature2: full.stalker_signature2,
        },
        user_state: StalkerBackupUserState {
            favorites: Vec::new(),
            recently_viewed: Vec::new(),
            playback_positions: None,
            hidden_categories: full.hidden_stalker_categories,
            locked_categories: None,
        },
    }
}
