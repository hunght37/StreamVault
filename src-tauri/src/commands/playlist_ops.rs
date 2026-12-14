use serde_json::Value;
use sv_core::{
    headers_from_parts, AppError, Playlist, PlaylistType, XtreamCatalogItemType,
    XtreamContentType,
};
use sv_parsers::parse_m3u_str;
use sv_portals::{
    normalize_mac, normalize_xtream_server_url, to_xtream_category_input, to_xtream_content_input,
    PortalCancelToken, PortalRequestOptions, StalkerClient, StalkerConfig, StalkerIdentity,
    XtreamClient, XtreamConnection,
};
use uuid::Uuid;

use crate::state::AppState;

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}

pub fn build_m3u_playlist_from_text(
    id: String,
    title: String,
    playlist_type: PlaylistType,
    raw_text: String,
    url: Option<String>,
    file_path: Option<String>,
    user_agent: Option<String>,
    referrer: Option<String>,
    origin: Option<String>,
) -> Result<Playlist, AppError> {
    let parsed = parse_m3u_str(&raw_text)
        .map_err(|e| AppError::validation(format!("Failed to parse M3U playlist: {e}")))?;

    let item_values: Vec<Value> = parsed
        .items
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| AppError::internal(format!("Failed to encode M3U channels: {e}")))?;

    let header_val = serde_json::json!({
        "raw": parsed.header.raw,
        "attrs": parsed.header.attrs,
        "epgUrls": parsed.header.epg_urls,
    });
    let detected = parsed.header.epg_urls.clone();
    let now = now_iso();

    Ok(Playlist {
        id,
        title: if title.trim().is_empty() {
            "Untitled playlist".to_string()
        } else {
            title.trim().to_string()
        },
        playlist_type: Some(playlist_type),
        filename: file_path
            .as_deref()
            .and_then(|p| std::path::Path::new(p).file_name())
            .and_then(|n| n.to_str())
            .map(str::to_string),
        source_raw_m3u: Some(raw_text),
        import_date: now.clone(),
        last_usage: now,
        items: Some(item_values),
        header: Some(header_val),
        count: parsed.items.len() as i64,
        url,
        user_agent,
        referrer,
        origin,
        file_path,
        epg_urls: if detected.is_empty() {
            None
        } else {
            Some(detected.clone())
        },
        detected_epg_urls: if detected.is_empty() {
            None
        } else {
            Some(detected)
        },
        auto_import_epg: Some(true),
        ..Playlist::default()
    })
}

pub async fn fetch_m3u_text_from_url(
    state: &AppState,
    url: &str,
    user_agent: Option<&str>,
    referrer: Option<&str>,
    origin: Option<&str>,
    cancel: Option<&PortalCancelToken>,
) -> Result<String, AppError> {
    let headers = headers_from_parts(user_agent, referrer, origin, None);
    let resp = state
        .portal_http
        .get_text(url, PortalRequestOptions::with_headers(&headers), cancel)
        .await?;
    if resp.status >= 400 {
        return Err(AppError::network(format!(
            "M3U playlist request returned HTTP {}",
            resp.status
        )));
    }
    Ok(resp.body)
}

pub async fn ingest_xtream_playlist(
    state: &AppState,
    playlist_id: String,
    title: String,
    server_url: String,
    username: String,
    password: String,
    user_agent: Option<String>,
    referrer: Option<String>,
    origin: Option<String>,
    op_id: &str,
    cancel: &PortalCancelToken,
) -> Result<Playlist, AppError> {
    let normalized_url = normalize_xtream_server_url(&server_url)?;
    let conn = XtreamConnection {
        server_url: normalized_url.clone(),
        username: username.trim().to_string(),
        password: password.trim().to_string(),
        user_agent: user_agent.clone(),
        origin: origin.clone(),
        referrer: referrer.clone(),
    };

    let mut client = XtreamClient::new(conn, state.portal_http.clone());
    let _account = client.get_account_info(Some(cancel)).await?;
    let server_tz = client.server_timezone().map(str::to_string);

    let live_cats = client.get_live_categories(Some(cancel)).await.unwrap_or_default();
    let vod_cats = client.get_vod_categories(Some(cancel)).await.unwrap_or_default();
    let series_cats = client.get_series_categories(Some(cancel)).await.unwrap_or_default();

    let live_streams = client.get_live_streams(None, Some(cancel)).await.unwrap_or_default();
    let vod_streams = client.get_vod_streams(None, Some(cancel)).await.unwrap_or_default();
    let series_streams = client.get_series(None, Some(cancel)).await.unwrap_or_default();

    cancel.check()?;

    let mut content_types = Vec::new();
    if !live_streams.is_empty() || !live_cats.is_empty() {
        content_types.push(XtreamContentType::Live);
    }
    if !vod_streams.is_empty() || !vod_cats.is_empty() {
        content_types.push(XtreamContentType::Movies);
    }
    if !series_streams.is_empty() || !series_cats.is_empty() {
        content_types.push(XtreamContentType::Series);
    }

    let now = now_iso();
    let total_count = (live_streams.len() + vod_streams.len() + series_streams.len()) as i64;
    let playlist = Playlist {
        id: playlist_id.clone(),
        title: title.trim().to_string(),
        playlist_type: Some(PlaylistType::Xtream),
        import_date: now.clone(),
        last_usage: now,
        count: total_count,
        server_url: Some(normalized_url),
        username: Some(username.trim().to_string()),
        password: Some(password.trim().to_string()),
        user_agent,
        referrer,
        origin,
        server_timezone: server_tz,
        xtream_content_types: if content_types.is_empty() {
            None
        } else {
            Some(content_types)
        },
        ..Playlist::default()
    };

    state.db.upsert_playlist(playlist.clone()).await?;

    save_xtream_bucket(
        state,
        &playlist_id,
        XtreamContentType::Live,
        XtreamCatalogItemType::Live,
        &live_cats,
        &live_streams,
        op_id,
    )
    .await?;
    save_xtream_bucket(
        state,
        &playlist_id,
        XtreamContentType::Movies,
        XtreamCatalogItemType::Movie,
        &vod_cats,
        &vod_streams,
        op_id,
    )
    .await?;
    save_xtream_bucket(
        state,
        &playlist_id,
        XtreamContentType::Series,
        XtreamCatalogItemType::Series,
        &series_cats,
        &series_streams,
        op_id,
    )
    .await?;

    Ok(playlist)
}

async fn save_xtream_bucket(
    state: &AppState,
    playlist_id: &str,
    cat_type: XtreamContentType,
    item_type: XtreamCatalogItemType,
    raw_cats: &[Value],
    raw_items: &[Value],
    op_id: &str,
) -> Result<(), AppError> {
    let cats: Vec<_> = raw_cats.iter().filter_map(to_xtream_category_input).collect();
    if !cats.is_empty() {
        state
            .db
            .save_xtream_categories(playlist_id.to_string(), cat_type, cats, Vec::new(), Vec::new())
            .await?;
    }
    let items: Vec<_> = raw_items
        .iter()
        .filter_map(|v| to_xtream_content_input(v, item_type))
        .collect();
    if !items.is_empty() {
        state
            .db
            .save_xtream_content(
                format!("{op_id}:{}", cat_type.as_category_type()),
                playlist_id.to_string(),
                item_type,
                items,
            )
            .await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn ingest_stalker_playlist(
    state: &AppState,
    playlist_id: String,
    title: String,
    portal_url: String,
    mac_address: String,
    username: Option<String>,
    password: Option<String>,
    user_agent: Option<String>,
    referrer: Option<String>,
    origin: Option<String>,
    identity: StalkerIdentity,
    cancel: &PortalCancelToken,
) -> Result<Playlist, AppError> {
    let norm_mac = normalize_mac(&mac_address)
        .ok_or_else(|| AppError::validation("Enter a valid MAC address (XX:XX:XX:XX:XX:XX)."))?;
    let cfg = StalkerConfig {
        portal_url: portal_url.trim().to_string(),
        mac_address: norm_mac.clone(),
        username: username.clone(),
        password: password.clone(),
        identity: identity.clone(),
        is_full_portal: None,
        token: None,
        session_identity: None,
        watchdog_timeout: None,
        timeslot: None,
        user_agent: user_agent.clone(),
        origin: origin.clone(),
        referrer: referrer.clone(),
    };
    let client = StalkerClient::new(cfg, state.portal_http.clone());
    let discovery = client.discover(Some(cancel)).await?;
    let snap = client.snapshot_config().await;
    let account_info = if discovery.is_full_portal {
        client
            .authenticate(Some(cancel))
            .await
            .ok()
            .and_then(|a| a.account_info)
    } else {
        None
    };

    let now = now_iso();
    let playlist = Playlist {
        id: playlist_id,
        title: title.trim().to_string(),
        playlist_type: Some(PlaylistType::Stalker),
        import_date: now.clone(),
        last_usage: now,
        portal_url: Some(discovery.portal_url),
        mac_address: Some(norm_mac),
        username,
        password,
        user_agent,
        referrer,
        origin,
        is_full_stalker_portal: Some(discovery.is_full_portal),
        stalker_token: snap.token,
        stalker_session_identity: snap.session_identity,
        stalker_watchdog_timeout: snap.watchdog_timeout,
        stalker_timeslot: snap.timeslot,
        stalker_serial_number: identity.serial_number,
        stalker_device_id1: identity.device_id1,
        stalker_device_id2: identity.device_id2,
        stalker_signature1: identity.signature1,
        stalker_signature2: identity.signature2,
        stalker_account_info: account_info,
        ..Playlist::default()
    };

    state.db.upsert_playlist(playlist.clone()).await?;
    Ok(playlist)
}

pub fn new_playlist_id() -> String {
    Uuid::new_v4().to_string()
}
