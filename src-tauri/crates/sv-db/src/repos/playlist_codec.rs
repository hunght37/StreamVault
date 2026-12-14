use serde_json::{json, Map, Value};
use sv_core::{AppError, Playlist, PlaylistType};

use crate::error::DbResult;

pub fn playlist_type_str(pt: PlaylistType) -> &'static str {
    match pt {
        PlaylistType::Xtream => "xtream",
        PlaylistType::Stalker => "stalker",
        PlaylistType::M3uFile => "m3u-file",
        PlaylistType::M3uText => "m3u-text",
        PlaylistType::M3uUrl => "m3u-url",
    }
}

pub fn parse_playlist_type(s: &str) -> Option<PlaylistType> {
    match s {
        "xtream" => Some(PlaylistType::Xtream),
        "stalker" => Some(PlaylistType::Stalker),
        "m3u-file" => Some(PlaylistType::M3uFile),
        "m3u-text" => Some(PlaylistType::M3uText),
        "m3u-url" => Some(PlaylistType::M3uUrl),
        _ => None,
    }
}

pub fn is_external_m3u_type(pt: PlaylistType) -> bool {
    matches!(
        pt,
        PlaylistType::M3uFile | PlaylistType::M3uText | PlaylistType::M3uUrl
    )
}

pub fn opt_json_string<T: serde::Serialize>(v: &Option<T>) -> DbResult<Option<String>> {
    match v {
        Some(val) => serde_json::to_string(val)
            .map(Some)
            .map_err(|e| AppError::internal(format!("json encode failed: {e}"))),
        None => Ok(None),
    }
}

pub fn parse_opt_json<T: serde::de::DeserializeOwned>(s: Option<String>) -> Option<T> {
    s.and_then(|raw| serde_json::from_str(&raw).ok())
}

pub fn build_playlist_payload_json(playlist: &Playlist) -> DbResult<Option<String>> {
    let mut doc = Map::new();
    if let Some(items) = &playlist.items {
        doc.insert(
            "playlist".into(),
            json!({ "items": items, "header": playlist.header }),
        );
        doc.insert("items".into(), json!(items));
    } else if let Some(header) = &playlist.header {
        doc.insert("header".into(), header.clone());
    }
    if let Some(raw) = &playlist.source_raw_m3u {
        doc.insert("sourceRawM3u".into(), json!(raw));
    }
    if let Some(hidden) = &playlist.hidden_group_titles {
        doc.insert("hiddenGroupTitles".into(), json!(hidden));
    }
    if let Some(v) = playlist.is_full_stalker_portal {
        doc.insert("isFullStalkerPortal".into(), json!(v));
    }
    if let Some(v) = &playlist.server_timezone {
        doc.insert("serverTimezone".into(), json!(v));
    }
    if let Some(v) = &playlist.xtream_content_types {
        doc.insert("xtreamContentTypes".into(), json!(v));
    }
    if let Some(v) = &playlist.stalker_token {
        doc.insert("stalkerToken".into(), json!(v));
    }
    if let Some(v) = &playlist.stalker_session_identity {
        doc.insert("stalkerSessionIdentity".into(), json!(v));
    }
    if let Some(v) = playlist.stalker_watchdog_timeout {
        doc.insert("stalkerWatchdogTimeout".into(), json!(v));
    }
    if let Some(v) = playlist.stalker_timeslot {
        doc.insert("stalkerTimeslot".into(), json!(v));
    }
    if let Some(v) = &playlist.stalker_serial_number {
        doc.insert("stalkerSerialNumber".into(), json!(v));
    }
    if let Some(v) = &playlist.stalker_device_id1 {
        doc.insert("stalkerDeviceId1".into(), json!(v));
    }
    if let Some(v) = &playlist.stalker_device_id2 {
        doc.insert("stalkerDeviceId2".into(), json!(v));
    }
    if let Some(v) = &playlist.stalker_signature1 {
        doc.insert("stalkerSignature1".into(), json!(v));
    }
    if let Some(v) = &playlist.stalker_signature2 {
        doc.insert("stalkerSignature2".into(), json!(v));
    }
    if let Some(v) = &playlist.stalker_account_info {
        doc.insert("stalkerAccountInfo".into(), json!(v));
    }
    if let Some(v) = &playlist.hidden_stalker_categories {
        doc.insert("hiddenStalkerCategories".into(), json!(v));
    }
    if let Some(v) = playlist.update_state {
        doc.insert("updateState".into(), json!(v));
    }
    if let Some(v) = playlist.is_temporary {
        doc.insert("isTemporary".into(), json!(v));
    }

    if doc.is_empty() {
        Ok(None)
    } else {
        serde_json::to_string(&Value::Object(doc))
            .map(Some)
            .map_err(|e| AppError::internal(format!("payload json encode failed: {e}")))
    }
}

pub fn merge_external_payload_metadata(
    existing_raw: &str,
    playlist: &Playlist,
) -> DbResult<Option<String>> {
    let has_meta_update = playlist.hidden_group_titles.is_some()
        || playlist.header.is_some()
        || playlist.update_state.is_some()
        || playlist.is_temporary.is_some();
    if !has_meta_update {
        return Ok(None);
    }

    let Ok(Value::Object(mut obj)) = serde_json::from_str::<Value>(existing_raw) else {
        return Ok(None);
    };
    let original = obj.clone();

    if let Some(hidden) = &playlist.hidden_group_titles {
        obj.insert("hiddenGroupTitles".into(), json!(hidden));
    }
    if let Some(header) = &playlist.header {
        obj.insert("header".into(), header.clone());
        if let Some(Value::Object(pl_obj)) = obj.get_mut("playlist") {
            pl_obj.insert("header".into(), header.clone());
        }
    }
    if let Some(v) = playlist.update_state {
        obj.insert("updateState".into(), json!(v));
    }
    if let Some(v) = playlist.is_temporary {
        obj.insert("isTemporary".into(), json!(v));
    }

    if obj == original {
        return Ok(None);
    }

    serde_json::to_string(&Value::Object(obj))
        .map(Some)
        .map_err(|e| AppError::internal(format!("payload json encode failed: {e}")))
}

pub fn row_to_playlist(row: &rusqlite::Row<'_>) -> rusqlite::Result<Playlist> {
    let pt_str: String = row.get("type")?;
    let payload_str: Option<String> = row.get("effective_payload")?;
    let meta_str: Option<String> = row.get("document_meta")?;

    let mut playlist = Playlist {
        id: row.get("id")?,
        title: row.get("name")?,
        playlist_type: parse_playlist_type(&pt_str),
        filename: row.get("filePath")?,
        source_raw_m3u: None,
        import_date: row
            .get::<_, Option<String>>("import_date")?
            .or(row.get::<_, Option<String>>("date_created")?)
            .unwrap_or_default(),
        last_usage: row
            .get::<_, Option<String>>("last_usage")?
            .or(row.get::<_, Option<String>>("last_updated")?)
            .unwrap_or_default(),
        favorites: parse_opt_json(row.get("favorites")?),
        items: None,
        header: None,
        count: row.get::<_, Option<i64>>("count")?.unwrap_or(0),
        url: row.get("url")?,
        user_agent: row.get("userAgent")?,
        referrer: row.get("referrer")?,
        origin: row.get("origin")?,
        file_path: row.get("filePath")?,
        epg_urls: parse_opt_json(row.get("epg_urls")?),
        detected_epg_urls: parse_opt_json(row.get("detected_epg_urls")?),
        manual_epg_urls: parse_opt_json(row.get("manual_epg_urls")?),
        disabled_epg_urls: parse_opt_json(row.get("disabled_epg_urls")?),
        auto_import_epg: row.get::<_, Option<i64>>("auto_import_epg")?.map(|v| v != 0),
        auto_refresh: row.get::<_, Option<i64>>("autoRefresh")?.unwrap_or(0) != 0,
        update_date: row.get("update_date")?,
        update_state: None,
        position: row.get("position")?,
        is_temporary: None,
        server_url: row.get("serverUrl")?,
        username: row.get("username")?,
        password: row.get("password")?,
        mac_address: row.get("macAddress")?,
        portal_url: row.get("portal_url")?,
        recently_viewed: parse_opt_json(row.get("recently_viewed")?),
        ..Playlist::default()
    };

    if let Some(raw) = payload_str {
        if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&raw) {
            apply_payload_fields(&mut playlist, &obj);
        }
    }
    if let Some(raw_meta) = meta_str {
        if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&raw_meta) {
            apply_payload_fields(&mut playlist, &obj);
        }
    }

    Ok(playlist)
}

fn apply_payload_fields(playlist: &mut Playlist, obj: &Map<String, Value>) {
    if let Some(items) = obj
        .get("playlist")
        .and_then(|p| p.get("items"))
        .and_then(Value::as_array)
        .or_else(|| obj.get("items").and_then(Value::as_array))
    {
        playlist.items = Some(items.clone());
    }
    if let Some(hdr) = obj
        .get("playlist")
        .and_then(|p| p.get("header"))
        .or_else(|| obj.get("header"))
    {
        if !hdr.is_null() {
            playlist.header = Some(hdr.clone());
        }
    }
    if let Some(v) = obj.get("sourceRawM3u").and_then(Value::as_str) {
        playlist.source_raw_m3u = Some(v.to_string());
    }
    if let Some(v) = obj.get("hiddenGroupTitles") {
        if let Ok(parsed) = serde_json::from_value(v.clone()) {
            playlist.hidden_group_titles = Some(parsed);
        }
    }
    if let Some(v) = obj.get("isFullStalkerPortal").and_then(Value::as_bool) {
        playlist.is_full_stalker_portal = Some(v);
    }
    if let Some(v) = obj.get("serverTimezone").and_then(Value::as_str) {
        playlist.server_timezone = Some(v.to_string());
    }
    if let Some(v) = obj.get("xtreamContentTypes") {
        if let Ok(parsed) = serde_json::from_value(v.clone()) {
            playlist.xtream_content_types = Some(parsed);
        }
    }
    if let Some(v) = obj.get("stalkerToken").and_then(Value::as_str) {
        playlist.stalker_token = Some(v.to_string());
    }
    if let Some(v) = obj.get("stalkerSessionIdentity").and_then(Value::as_str) {
        playlist.stalker_session_identity = Some(v.to_string());
    }
    if let Some(v) = obj.get("stalkerWatchdogTimeout").and_then(Value::as_u64) {
        playlist.stalker_watchdog_timeout = Some(v as u32);
    }
    if let Some(v) = obj.get("stalkerTimeslot").and_then(Value::as_u64) {
        playlist.stalker_timeslot = Some(v as u32);
    }
    if let Some(v) = obj.get("stalkerSerialNumber").and_then(Value::as_str) {
        playlist.stalker_serial_number = Some(v.to_string());
    }
    if let Some(v) = obj.get("stalkerDeviceId1").and_then(Value::as_str) {
        playlist.stalker_device_id1 = Some(v.to_string());
    }
    if let Some(v) = obj.get("stalkerDeviceId2").and_then(Value::as_str) {
        playlist.stalker_device_id2 = Some(v.to_string());
    }
    if let Some(v) = obj.get("stalkerSignature1").and_then(Value::as_str) {
        playlist.stalker_signature1 = Some(v.to_string());
    }
    if let Some(v) = obj.get("stalkerSignature2").and_then(Value::as_str) {
        playlist.stalker_signature2 = Some(v.to_string());
    }
    if let Some(v) = obj.get("stalkerAccountInfo") {
        if let Ok(parsed) = serde_json::from_value(v.clone()) {
            playlist.stalker_account_info = Some(parsed);
        }
    }
    if let Some(v) = obj.get("hiddenStalkerCategories") {
        if let Ok(parsed) = serde_json::from_value(v.clone()) {
            playlist.hidden_stalker_categories = Some(parsed);
        }
    }
}
