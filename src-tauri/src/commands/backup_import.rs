use serde::{Deserialize, Serialize};
use serde_json::Value;
use sv_core::{
    AppError, BackupManifest, BackupPlaylistEntry, PlaylistType, XtreamBackupUserState,
    XtreamContentType, BACKUP_MANIFEST_KIND, BACKUP_MANIFEST_VERSION,
};
use sv_db::repos::{
    app_state::set_app_state,
    categories::{get_all_categories, set_category_locks, set_category_visibility},
};
use sv_portals::StalkerIdentity;

use crate::commands::playlist_ops::{
    build_m3u_playlist_from_text, ingest_stalker_playlist, ingest_xtream_playlist, new_playlist_id,
};
use crate::state::{normalize_settings, AppState, APP_STATE_SETTINGS_KEY};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupImportSummary {
    pub imported_playlists: usize,
    pub skipped_playlists: usize,
    pub restored_epg_urls: usize,
}

pub async fn import_backup(
    state: &AppState,
    manifest: BackupManifest,
) -> Result<BackupImportSummary, AppError> {
    if manifest.kind != BACKUP_MANIFEST_KIND || manifest.version != BACKUP_MANIFEST_VERSION {
        return Err(AppError::validation(
            "Unsupported backup manifest kind or version",
        ));
    }

    let mut summary = BackupImportSummary::default();
    if let Some(backup_settings) = manifest.settings {
        let mut current = state.current_settings();
        for url in backup_settings.epg_urls {
            if !url.trim().is_empty() && !current.epg_url.contains(&url) {
                current.epg_url.push(url);
                summary.restored_epg_urls += 1;
            }
        }
        let normalized = normalize_settings(current);
        if let Ok(encoded) = serde_json::to_string(&normalized) {
            state
                .db
                .write("backup-settings", move |conn, _| {
                    set_app_state(conn, APP_STATE_SETTINGS_KEY, &encoded)
                })
                .await?;
            state.apply_settings_side_effects(&normalized);
        }
    }

    for entry in manifest.playlists {
        import_single_entry(state, entry, &mut summary).await?;
    }

    let _ = state.db.rebuild_m3u_search_indexes().await;
    Ok(summary)
}

async fn import_single_entry(
    state: &AppState,
    entry: BackupPlaylistEntry,
    summary: &mut BackupImportSummary,
) -> Result<(), AppError> {
    match entry {
        BackupPlaylistEntry::M3u {
            exported_id,
            title,
            auto_refresh,
            position,
            auto_import_epg,
            epg_urls,
            manual_epg_urls,
            disabled_epg_urls,
            source,
            user_state,
        } => {
            let pt = match source.kind.as_str() {
                "file" => PlaylistType::M3uFile,
                "url" => PlaylistType::M3uUrl,
                _ => PlaylistType::M3uText,
            };
            let id = if exported_id.trim().is_empty() {
                new_playlist_id()
            } else {
                exported_id
            };
            let mut pl = build_m3u_playlist_from_text(
                id,
                title,
                pt,
                source.raw_m3u,
                source.url,
                source.file_path_hint,
                source.user_agent,
                source.referrer,
                source.origin,
            )?;
            pl.auto_refresh = auto_refresh;
            pl.position = position;
            pl.auto_import_epg = auto_import_epg;
            if epg_urls.is_some() {
                pl.epg_urls = epg_urls;
            }
            pl.manual_epg_urls = manual_epg_urls;
            pl.disabled_epg_urls = disabled_epg_urls;
            if !user_state.hidden_group_titles.is_empty() {
                pl.hidden_group_titles = Some(user_state.hidden_group_titles);
            }
            state.db.upsert_playlist(pl).await?;
            summary.imported_playlists += 1;
        }
        BackupPlaylistEntry::Xtream {
            exported_id,
            title,
            auto_refresh,
            position,
            xtream_content_types,
            connection,
            user_state,
        } => {
            let Some(password) = connection.password.filter(|p| !p.trim().is_empty()) else {
                summary.skipped_playlists += 1;
                return Ok(());
            };
            let id = if exported_id.trim().is_empty() {
                new_playlist_id()
            } else {
                exported_id
            };
            let op_id = format!("backup-xtream:{id}");
            let cancel = state.register_portal_cancel(&op_id);
            let res = ingest_xtream_playlist(
                state,
                id.clone(),
                title,
                connection.server_url,
                connection.username,
                password,
                connection.user_agent,
                connection.referrer,
                connection.origin,
                &op_id,
                &cancel,
            )
            .await;
            state.remove_portal_cancel(&op_id);
            let Ok(mut pl) = res else {
                summary.skipped_playlists += 1;
                return Ok(());
            };
            pl.auto_refresh = auto_refresh;
            pl.position = position;
            if xtream_content_types.is_some() {
                pl.xtream_content_types = xtream_content_types;
            }
            state.db.upsert_playlist(pl).await?;
            restore_xtream_category_flags(state, &id, &user_state).await?;
            summary.imported_playlists += 1;
        }
        BackupPlaylistEntry::Stalker {
            exported_id,
            title,
            auto_refresh,
            position,
            connection,
            user_state,
        } => {
            let id = if exported_id.trim().is_empty() {
                new_playlist_id()
            } else {
                exported_id
            };
            let op_id = format!("backup-stalker:{id}");
            let cancel = state.register_portal_cancel(&op_id);
            let res = ingest_stalker_playlist(
                state,
                id,
                title,
                connection.portal_url,
                connection.mac_address,
                connection.username,
                connection.password,
                connection.user_agent,
                connection.referrer,
                connection.origin,
                StalkerIdentity {
                    serial_number: connection.stalker_serial_number,
                    device_id1: connection.stalker_device_id1,
                    device_id2: connection.stalker_device_id2,
                    signature1: connection.stalker_signature1,
                    signature2: connection.stalker_signature2,
                },
                &cancel,
            )
            .await;
            state.remove_portal_cancel(&op_id);
            match res {
                Ok(mut pl) => {
                    pl.auto_refresh = auto_refresh;
                    pl.position = position;
                    pl.hidden_stalker_categories = user_state.hidden_categories;
                    state.db.upsert_playlist(pl).await?;
                    summary.imported_playlists += 1;
                }
                Err(_) => {
                    summary.skipped_playlists += 1;
                }
            }
        }
    }
    Ok(())
}

async fn restore_xtream_category_flags(
    state: &AppState,
    playlist_id: &str,
    user_state: &XtreamBackupUserState,
) -> Result<(), AppError> {
    if let Some(locked_list) = &user_state.locked_categories {
        for ct in [
            XtreamContentType::Live,
            XtreamContentType::Movies,
            XtreamContentType::Series,
        ] {
            let ct_str = ct.as_category_type();
            let ids: Vec<i64> = locked_list
                .iter()
                .filter(|v| v.get("type").and_then(Value::as_str) == Some(ct_str))
                .filter_map(|v| v.get("xtreamId").and_then(Value::as_i64))
                .collect();
            if !ids.is_empty() {
                let pid = playlist_id.to_string();
                state
                    .db
                    .write("backup-lock-cats", move |conn, _| {
                        set_category_locks(conn, &pid, ct, &ids)
                    })
                    .await?;
            }
        }
    }
    if !user_state.hidden_categories.is_empty() {
        for ct in [
            XtreamContentType::Live,
            XtreamContentType::Movies,
            XtreamContentType::Series,
        ] {
            let ct_str = ct.as_category_type();
            let hidden_xids: Vec<i64> = user_state
                .hidden_categories
                .iter()
                .filter(|v| v.get("type").and_then(Value::as_str) == Some(ct_str))
                .filter_map(|v| v.get("xtreamId").and_then(Value::as_i64))
                .collect();
            if !hidden_xids.is_empty() {
                let pid = playlist_id.to_string();
                let all_cats = state
                    .db
                    .read(move |conn| get_all_categories(conn, &pid, ct))
                    .await?;
                let row_ids: Vec<i64> = all_cats
                    .into_iter()
                    .filter(|c| hidden_xids.contains(&c.xtream_id))
                    .map(|c| c.id)
                    .collect();
                if !row_ids.is_empty() {
                    state
                        .db
                        .write("backup-hide-cats", move |conn, _| {
                            set_category_visibility(conn, &row_ids, true)
                        })
                        .await?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_core::{BackupSettings, M3uBackupSource, M3uBackupUserState};

    #[test]
    fn backup_manifest_roundtrip_preserves_version_and_entries() {
        let manifest = BackupManifest {
            kind: BACKUP_MANIFEST_KIND.to_string(),
            version: BACKUP_MANIFEST_VERSION,
            exported_at: "2026-12-14T10:00:00Z".to_string(),
            include_secrets: false,
            settings: Some(BackupSettings {
                epg_urls: vec!["https://example.com/guide.xml".to_string()],
            }),
            playlists: vec![BackupPlaylistEntry::M3u {
                exported_id: "pl-1".to_string(),
                title: "Demo M3U".to_string(),
                auto_refresh: true,
                position: Some(0),
                auto_import_epg: Some(true),
                epg_urls: Some(vec!["https://example.com/guide.xml".to_string()]),
                manual_epg_urls: None,
                disabled_epg_urls: None,
                source: M3uBackupSource {
                    kind: "text".to_string(),
                    raw_m3u: "#EXTM3U\n#EXTINF:-1,News\nhttps://example.com/live.m3u8".to_string(),
                    url: None,
                    user_agent: None,
                    referrer: None,
                    origin: None,
                    file_path_hint: None,
                },
                user_state: M3uBackupUserState {
                    favorites: vec!["News".to_string()],
                    recently_viewed: Vec::new(),
                    hidden_group_titles: vec!["Hidden".to_string()],
                    locked_group_titles: None,
                },
            }],
        };

        let json = serde_json::to_string(&manifest);
        assert!(json.is_ok());
        if let Ok(encoded) = json {
            let decoded: Result<BackupManifest, _> = serde_json::from_str(&encoded);
            assert!(decoded.is_ok());
            if let Ok(roundtrip) = decoded {
                assert_eq!(roundtrip, manifest);
            }
        }
    }
}
