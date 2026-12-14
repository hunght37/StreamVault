use std::collections::BTreeMap;

use sv_core::{AppError, Channel, Playlist, PlaylistType};
use sv_portals::{PortalCancelToken, StalkerIdentity};

use crate::commands::playlist_ops::{
    build_m3u_playlist_from_text, fetch_m3u_text_from_url, ingest_stalker_playlist,
    ingest_xtream_playlist,
};
use crate::state::AppState;

pub async fn refresh_existing_playlist(
    state: &AppState,
    existing: Playlist,
    op_id: &str,
    cancel: &PortalCancelToken,
) -> Result<Playlist, AppError> {
    match existing.playlist_type.unwrap_or(PlaylistType::M3uText) {
        PlaylistType::M3uUrl => {
            let url = existing
                .url
                .clone()
                .ok_or_else(|| AppError::validation("M3U URL is missing"))?;
            let raw = fetch_m3u_text_from_url(
                state,
                &url,
                existing.user_agent.as_deref(),
                existing.referrer.as_deref(),
                existing.origin.as_deref(),
                Some(cancel),
            )
            .await?;
            let mut updated = build_m3u_playlist_from_text(
                existing.id.clone(),
                existing.title.clone(),
                PlaylistType::M3uUrl,
                raw,
                Some(url),
                None,
                existing.user_agent,
                existing.referrer,
                existing.origin,
            )?;
            updated.position = existing.position;
            updated.hidden_group_titles = existing.hidden_group_titles;
            updated.manual_epg_urls = existing.manual_epg_urls;
            updated.disabled_epg_urls = existing.disabled_epg_urls;
            updated.auto_refresh = existing.auto_refresh;
            state.db.upsert_playlist(updated.clone()).await?;
            let _ = state.db.rebuild_m3u_search_indexes().await;
            Ok(updated)
        }
        PlaylistType::M3uFile => {
            let fp = existing
                .file_path
                .clone()
                .ok_or_else(|| AppError::validation("M3U file path is missing"))?;
            let raw = tokio::fs::read_to_string(&fp)
                .await
                .map_err(|e| AppError::io(format!("Failed to read M3U file: {e}")))?;
            let mut updated = build_m3u_playlist_from_text(
                existing.id.clone(),
                existing.title.clone(),
                PlaylistType::M3uFile,
                raw,
                None,
                Some(fp),
                existing.user_agent,
                existing.referrer,
                existing.origin,
            )?;
            updated.position = existing.position;
            updated.hidden_group_titles = existing.hidden_group_titles;
            updated.manual_epg_urls = existing.manual_epg_urls;
            updated.disabled_epg_urls = existing.disabled_epg_urls;
            updated.auto_refresh = existing.auto_refresh;
            state.db.upsert_playlist(updated.clone()).await?;
            let _ = state.db.rebuild_m3u_search_indexes().await;
            Ok(updated)
        }
        PlaylistType::M3uText => Ok(existing),
        PlaylistType::Xtream => {
            let mut updated = ingest_xtream_playlist(
                state,
                existing.id.clone(),
                existing.title.clone(),
                existing.server_url.unwrap_or_default(),
                existing.username.unwrap_or_default(),
                existing.password.unwrap_or_default(),
                existing.user_agent,
                existing.referrer,
                existing.origin,
                op_id,
                cancel,
            )
            .await?;
            updated.position = existing.position;
            updated.auto_refresh = existing.auto_refresh;
            state.db.upsert_playlist(updated.clone()).await?;
            Ok(updated)
        }
        PlaylistType::Stalker => {
            let mut updated = ingest_stalker_playlist(
                state,
                existing.id.clone(),
                existing.title.clone(),
                existing.portal_url.unwrap_or_default(),
                existing.mac_address.unwrap_or_default(),
                existing.username,
                existing.password,
                existing.user_agent,
                existing.referrer,
                existing.origin,
                StalkerIdentity {
                    serial_number: existing.stalker_serial_number,
                    device_id1: existing.stalker_device_id1,
                    device_id2: existing.stalker_device_id2,
                    signature1: existing.stalker_signature1,
                    signature2: existing.stalker_signature2,
                },
                cancel,
            )
            .await?;
            updated.position = existing.position;
            updated.hidden_stalker_categories = existing.hidden_stalker_categories;
            updated.auto_refresh = existing.auto_refresh;
            state.db.upsert_playlist(updated.clone()).await?;
            Ok(updated)
        }
    }
}

pub fn serialize_channels_to_m3u(playlist: &Playlist) -> String {
    if let Some(raw) = playlist
        .source_raw_m3u
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        return raw.to_string();
    }
    let mut lines = vec!["#EXTM3U".to_string()];
    if let Some(items) = &playlist.items {
        for val in items {
            if let Ok(ch) = serde_json::from_value::<Channel>(val.clone()) {
                let mut attrs = BTreeMap::new();
                if !ch.tvg.id.is_empty() {
                    attrs.insert("tvg-id", ch.tvg.id.as_str());
                }
                if !ch.tvg.name.is_empty() {
                    attrs.insert("tvg-name", ch.tvg.name.as_str());
                }
                if !ch.tvg.logo.is_empty() {
                    attrs.insert("tvg-logo", ch.tvg.logo.as_str());
                }
                if !ch.group.title.is_empty() {
                    attrs.insert("group-title", ch.group.title.as_str());
                }
                let attr_str: String = attrs
                    .into_iter()
                    .map(|(k, v)| format!(" {k}=\"{}\"", v.replace('"', "")))
                    .collect();
                lines.push(format!("#EXTINF:-1{attr_str},{}", ch.name));
                lines.push(ch.url);
            }
        }
    }
    lines.join("\n")
}
