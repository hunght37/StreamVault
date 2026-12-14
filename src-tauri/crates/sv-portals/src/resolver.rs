use std::collections::BTreeMap;

use rusqlite::{params, OptionalExtension};
use sv_core::{
    assert_remote_url_allowed, headers_from_parts, AppError, BoxFuture, DvrSource, DvrStreamFormat,
    DvrStreamResolver, PlaybackStreamSourceKind, Playlist, PlaylistType, ResolvedStreamInfo,
    StreamFormat, VodSourceResolver,
};
use sv_db::{playlists::get_playlist, DbHandle};

use crate::http::PortalHttpClient;
use crate::stalker::StalkerClient;
use crate::stalker_types::StalkerConfig;
use crate::xtream::XtreamClient;
use crate::xtream_models::XtreamConnection;
use crate::xtream_urls::{build_xtream_live_urls, build_xtream_request_headers};

#[derive(Clone)]
pub struct PortalStreamResolverImpl {
    db: DbHandle,
    http: PortalHttpClient,
}

impl PortalStreamResolverImpl {
    pub fn new(db: DbHandle, http: PortalHttpClient) -> Self {
        Self { db, http }
    }

    async fn load_playlist(&self, playlist_id: &str) -> Result<Playlist, AppError> {
        let pid = playlist_id.to_string();
        self.db
            .read(move |conn| get_playlist(conn, &pid))
            .await?
            .ok_or_else(|| AppError::not_found("Playlist not found"))
    }

    fn validate_url(&self, raw: &str) -> Result<(), AppError> {
        assert_remote_url_allowed(raw, &self.http.policy())?;
        Ok(())
    }

    async fn resolve_xtream_dvr(
        &self,
        playlist: &Playlist,
        xtream_id: i64,
        stream_format: DvrStreamFormat,
    ) -> Result<ResolvedStreamInfo, AppError> {
        let conn = xtream_connection_from_playlist(playlist)?;
        let fmt = match stream_format {
            DvrStreamFormat::Ts => StreamFormat::Ts,
            DvrStreamFormat::M3u8 => StreamFormat::M3u8,
            DvrStreamFormat::Auto => StreamFormat::Auto,
        };
        let (stream_url, _) = build_xtream_live_urls(
            &conn.server_url,
            &conn.username,
            &conn.password,
            xtream_id,
            fmt,
        )?;
        self.validate_url(&stream_url)?;
        let headers = build_xtream_request_headers(&conn);
        let source_kind = Some(infer_source_kind(&stream_url));
        Ok(ResolvedStreamInfo {
            stream_url,
            headers,
            drm: None,
            source_kind,
        })
    }

    async fn resolve_stalker_dvr(
        &self,
        playlist: &Playlist,
        cmd: &str,
        use_http_tmp_link: Option<&serde_json::Value>,
        use_load_balancing: Option<&serde_json::Value>,
    ) -> Result<ResolvedStreamInfo, AppError> {
        let cfg = StalkerConfig::from_playlist(playlist)?;
        let is_full = cfg.is_full_portal.unwrap_or(false);
        let client = StalkerClient::new(cfg, self.http.clone());
        if is_full && client.snapshot_config().await.token.is_none() {
            client.authenticate(None).await?;
        }
        let resolved = client
            .resolve_movie_or_live_stream(
                "itv",
                "",
                cmd,
                None,
                use_http_tmp_link,
                use_load_balancing,
                None,
            )
            .await?;
        self.validate_url(&resolved.stream_url)?;
        let source_kind = Some(infer_source_kind(&resolved.stream_url));
        Ok(ResolvedStreamInfo {
            stream_url: resolved.stream_url,
            headers: resolved.headers,
            drm: None,
            source_kind,
        })
    }
}

impl DvrStreamResolver for PortalStreamResolverImpl {
    fn resolve_dvr_stream<'a>(
        &'a self,
        source: &'a DvrSource,
    ) -> BoxFuture<'a, Result<ResolvedStreamInfo, AppError>> {
        Box::pin(async move {
            match source {
                DvrSource::M3u {
                    playlist_id,
                    stream_url,
                    ..
                } => {
                    self.validate_url(stream_url)?;
                    let playlist = self.load_playlist(playlist_id).await.ok();
                    let headers = playlist
                        .as_ref()
                        .map(|p| {
                            headers_from_parts(
                                p.user_agent.as_deref(),
                                p.referrer.as_deref(),
                                p.origin.as_deref(),
                                None,
                            )
                        })
                        .unwrap_or_default();
                    Ok(ResolvedStreamInfo {
                        stream_url: stream_url.clone(),
                        headers,
                        drm: None,
                        source_kind: Some(infer_source_kind(stream_url)),
                    })
                }
                DvrSource::Xtream {
                    playlist_id,
                    xtream_id,
                    stream_format,
                } => {
                    let playlist = self.load_playlist(playlist_id).await?;
                    self.resolve_xtream_dvr(&playlist, *xtream_id, *stream_format)
                        .await
                }
                DvrSource::Stalker {
                    playlist_id,
                    cmd,
                    use_http_tmp_link,
                    use_load_balancing,
                    ..
                } => {
                    let playlist = self.load_playlist(playlist_id).await?;
                    self.resolve_stalker_dvr(
                        &playlist,
                        cmd,
                        use_http_tmp_link.as_ref(),
                        use_load_balancing.as_ref(),
                    )
                    .await
                }
            }
        })
    }
}

impl VodSourceResolver for PortalStreamResolverImpl {
    fn resolve_vod_stream<'a>(
        &'a self,
        playlist_id: &'a str,
        content_id: i64,
    ) -> BoxFuture<'a, Result<ResolvedStreamInfo, AppError>> {
        Box::pin(async move {
            let playlist = self.load_playlist(playlist_id).await?;
            let pid = playlist_id.to_string();
            let row: Option<(i64, Option<String>)> = self
                .db
                .read(move |conn| {
                    conn.query_row(
                        "SELECT c.xtream_id, c.direct_source
                         FROM content c
                         INNER JOIN categories cat ON cat.id = c.category_id
                         WHERE c.id = ?1 AND cat.playlist_id = ?2
                         LIMIT 1",
                        params![content_id, pid],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(|e| AppError::database(e.to_string()))
                })
                .await?;

            let (xtream_id, direct_source) =
                row.ok_or_else(|| AppError::not_found("VOD content item not found"))?;

            match playlist.playlist_type {
                Some(PlaylistType::Xtream) => {
                    let conn = xtream_connection_from_playlist(&playlist)?;
                    let headers = build_xtream_request_headers(&conn);
                    let client = XtreamClient::new(conn, self.http.clone());
                    let fallback = direct_source
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .map(|ds| serde_json::json!({ "stream_id": xtream_id, "direct_source": ds }));
                    let stream_url = client
                        .resolve_vod_stream_url(xtream_id, fallback.as_ref(), None)
                        .await?;
                    self.validate_url(&stream_url)?;
                    let source_kind = Some(infer_source_kind(&stream_url));
                    Ok(ResolvedStreamInfo { stream_url, headers, drm: None, source_kind })
                }
                Some(PlaylistType::Stalker) => {
                    let cmd = direct_source
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| format!("/media/{xtream_id}.mpg"));
                    let client = StalkerClient::new(StalkerConfig::from_playlist(&playlist)?, self.http.clone());
                    let resolved = client
                        .resolve_movie_or_live_stream("vod", &xtream_id.to_string(), &cmd, None, None, None, None)
                        .await?;
                    self.validate_url(&resolved.stream_url)?;
                    let source_kind = Some(infer_source_kind(&resolved.stream_url));
                    Ok(ResolvedStreamInfo {
                        stream_url: resolved.stream_url,
                        headers: resolved.headers,
                        drm: None,
                        source_kind,
                    })
                }
                _ => {
                    let url = direct_source
                        .filter(|s| !s.trim().is_empty())
                        .ok_or_else(|| AppError::not_found("Stream URL missing for content"))?;
                    self.validate_url(&url)?;
                    let headers = headers_from_parts(
                        playlist.user_agent.as_deref(),
                        playlist.referrer.as_deref(),
                        playlist.origin.as_deref(),
                        Some(&BTreeMap::new()),
                    );
                    Ok(ResolvedStreamInfo {
                        stream_url: url.clone(),
                        headers,
                        drm: None,
                        source_kind: Some(infer_source_kind(&url)),
                    })
                }
            }
        })
    }
}

fn xtream_connection_from_playlist(playlist: &Playlist) -> Result<XtreamConnection, AppError> {
    let server_url = playlist
        .server_url
        .as_deref()
        .or(playlist.url.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::validation("Xtream server URL is missing"))?
        .to_string();
    let username = playlist
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::validation("Xtream username is missing"))?
        .to_string();
    let password = playlist
        .password
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::validation("Xtream password is missing"))?
        .to_string();
    Ok(XtreamConnection {
        server_url,
        username,
        password,
        user_agent: playlist.user_agent.clone(),
        origin: playlist.origin.clone(),
        referrer: playlist.referrer.clone(),
    })
}

fn infer_source_kind(url: &str) -> PlaybackStreamSourceKind {
    let lower = url.to_ascii_lowercase();
    let path_only = lower.split('?').next().unwrap_or(&lower);
    if path_only.ends_with(".m3u8") {
        PlaybackStreamSourceKind::Hls
    } else if path_only.ends_with(".mpd") {
        PlaybackStreamSourceKind::Dash
    } else if path_only.ends_with(".ts") {
        PlaybackStreamSourceKind::Mpegts
    } else {
        PlaybackStreamSourceKind::Native
    }
}
