use std::collections::BTreeMap;
use std::sync::Arc;

use sv_core::error::{AppError, MediaToolError, MediaToolKind};
use sv_core::models::{
    clamp_epg_offset_minutes, headers_from_parts, normalize_parental_lock_relock_minutes,
    sanitize_http_headers, BackupManifest, BoxFuture, Channel, ChannelDrm, DbOperationEvent,
    DownloadContentType, DownloadItem, DownloadStatus, DvrRecorderKind, DvrSource, DvrStreamFormat,
    DvrStreamResolver, EpgChannel, EpgProgram, HiddenStalkerCategories, Language, PlayerBackend,
    Playlist, PlaylistType, PortalStreamResolver, RecordingItem, RecordingStatus, ResolvedStreamInfo,
    Settings, StalkerAccountInfo, ThemePreset, VodSourceResolver, XtreamContentType,
    BACKUP_MANIFEST_KIND, BACKUP_MANIFEST_VERSION, STORED_HEADER_ALLOWLIST,
};

#[test]
fn playlist_and_stalker_pinning_roundtrip() {
    let playlist = Playlist {
        id: "pl-1".to_string(),
        title: "Synthetic Stalker".to_string(),
        playlist_type: Some(PlaylistType::Stalker),
        server_timezone: Some("UTC+02:00".to_string()),
        xtream_content_types: Some(vec![
            XtreamContentType::Live,
            XtreamContentType::Movies,
            XtreamContentType::Series,
        ]),
        stalker_token: Some("tok-1".to_string()),
        stalker_session_identity: Some("fp-1".to_string()),
        stalker_watchdog_timeout: Some(120),
        stalker_timeslot: Some(15),
        stalker_serial_number: Some("SN12345".to_string()),
        stalker_device_id1: Some("DID1".to_string()),
        stalker_device_id2: Some("DID2".to_string()),
        stalker_signature1: Some("SIG1".to_string()),
        stalker_signature2: Some("SIG2".to_string()),
        stalker_account_info: Some(StalkerAccountInfo {
            login: Some("demo".to_string()),
            expire_date: Some(1_800_000_000),
            tariff_plan_name: Some("Basic".to_string()),
            status: Some(1),
        }),
        hidden_stalker_categories: Some(HiddenStalkerCategories {
            itv: Some(vec!["10".to_string()]),
            ..Default::default()
        }),
        ..Default::default()
    };

    let json = serde_json::to_value(&playlist).expect("serialize playlist");
    assert_eq!(json["_id"], "pl-1");
    assert_eq!(json["type"], "stalker");
    assert_eq!(json["serverTimezone"], "UTC+02:00");
    assert_eq!(json["stalkerSerialNumber"], "SN12345");
    assert_eq!(json["stalkerDeviceId1"], "DID1");

    let decoded: Playlist = serde_json::from_value(json).expect("deserialize playlist");
    assert_eq!(decoded, playlist);

    // Ensure "movie" alias deserializes into XtreamContentType::Movies
    let alias: XtreamContentType =
        serde_json::from_str("\"movie\"").expect("deserialize movie alias");
    assert_eq!(alias, XtreamContentType::Movies);
}

#[test]
fn channel_and_header_sanitization() {
    assert_eq!(STORED_HEADER_ALLOWLIST, ["User-Agent", "Origin", "Referer"]);

    let mut raw = BTreeMap::new();
    raw.insert("user-agent".to_string(), "SVPlayer/1.0\r\nEvil: 1".to_string());
    raw.insert("ORIGIN".to_string(), " https://example.test \x00".to_string());
    raw.insert("referer".to_string(), "https://example.test/watch".to_string());
    raw.insert("Cookie".to_string(), "session=secret".to_string());
    raw.insert("Authorization".to_string(), "Bearer abc".to_string());

    let clean = sanitize_http_headers(&raw);
    assert_eq!(clean.len(), 3);
    assert_eq!(clean.get("User-Agent").map(String::as_str), Some("SVPlayer/1.0Evil: 1"));
    assert_eq!(clean.get("Origin").map(String::as_str), Some("https://example.test"));
    assert_eq!(
        clean.get("Referer").map(String::as_str),
        Some("https://example.test/watch")
    );
    assert!(!clean.contains_key("Cookie"));

    let merged = headers_from_parts(Some("CustomUA"), None, None, Some(&clean));
    assert_eq!(merged.get("User-Agent").map(String::as_str), Some("CustomUA"));

    let mut clear_keys = BTreeMap::new();
    clear_keys.insert(
        "0123456789abcdef0123456789abcdef".to_string(),
        "fedcba9876543210fedcba9876543210".to_string(),
    );
    let channel = Channel {
        id: "ch-1".to_string(),
        url: "https://example.test/stream.mpd".to_string(),
        name: "Channel One".to_string(),
        drm: Some(ChannelDrm {
            license_type: "clearkey".to_string(),
            supported: true,
            clear_keys: Some(clear_keys),
        }),
        ..Default::default()
    };
    let val = serde_json::to_value(&channel).expect("serialize channel");
    assert_eq!(val["drm"]["licenseType"], "clearkey");
    assert_eq!(val["drm"]["supported"], true);
}

#[test]
fn settings_backup_and_error_serialization() {
    let settings = Settings::default();
    assert_eq!(settings.player, PlayerBackend::EmbeddedMpv);
    assert_eq!(settings.theme, ThemePreset::Dark);
    assert_eq!(settings.language, Language::En);
    assert!(settings.embedded_mpv_auto_reconnect);
    assert!(settings.portal_connectivity_guard);
    assert!(!settings.parental_lock_enabled);
    assert_eq!(settings.parental_lock_relock_minutes, 15);
    assert_eq!(settings.remote_control_port, 8765);
    assert!(settings.dashboard_rails.hero);
    assert!(!settings.tmdb.enabled);

    let json = serde_json::to_value(&settings).expect("serialize settings");
    assert_eq!(json["player"], "embedded-mpv");
    assert_eq!(json["theme"], "dark");
    assert_eq!(json["language"], "en");
    assert!(json.get("nM3u8dlRePath").is_none());

    let mut custom = settings.clone();
    custom.n_m3u8dl_re_path = Some("C:\\tools\\N_m3u8DL-RE.exe".to_string());
    custom.theme = ThemePreset::NightOwl;
    let custom_json = serde_json::to_value(&custom).expect("serialize custom");
    assert_eq!(custom_json["nM3u8dlRePath"], "C:\\tools\\N_m3u8DL-RE.exe");
    assert_eq!(custom_json["theme"], "night-owl");

    assert_eq!(clamp_epg_offset_minutes(-1000), -720);
    assert_eq!(clamp_epg_offset_minutes(1000), 720);
    assert_eq!(normalize_parental_lock_relock_minutes(30), 30);
    assert_eq!(normalize_parental_lock_relock_minutes(99), 15);

    let manifest = BackupManifest::default();
    assert_eq!(manifest.kind, BACKUP_MANIFEST_KIND);
    assert_eq!(manifest.version, BACKUP_MANIFEST_VERSION);

    let err: AppError = MediaToolError::Missing {
        tool: MediaToolKind::NM3u8dlRe,
        guidance: "Configure in Settings".to_string(),
    }
    .into();
    let err_json = serde_json::to_value(&err).expect("serialize AppError");
    assert_eq!(err_json["code"], "mediaTool");
}

struct DummyResolver;

impl DvrStreamResolver for DummyResolver {
    fn resolve_dvr_stream<'a>(
        &'a self,
        _source: &'a DvrSource,
    ) -> BoxFuture<'a, Result<ResolvedStreamInfo, AppError>> {
        Box::pin(async {
            Ok(ResolvedStreamInfo {
                stream_url: "https://example.test/live.m3u8".to_string(),
                ..Default::default()
            })
        })
    }
}

impl VodSourceResolver for DummyResolver {
    fn resolve_vod_stream<'a>(
        &'a self,
        _playlist_id: &'a str,
        _content_id: i64,
    ) -> BoxFuture<'a, Result<ResolvedStreamInfo, AppError>> {
        Box::pin(async {
            Ok(ResolvedStreamInfo {
                stream_url: "https://example.test/movie.mp4".to_string(),
                ..Default::default()
            })
        })
    }
}

#[test]
fn resolver_trait_and_media_epg_models() {
    let resolver: Arc<dyn PortalStreamResolver> = Arc::new(DummyResolver);
    let _ = resolver;

    let dvr = DvrSource::Xtream {
        playlist_id: "pl-1".to_string(),
        xtream_id: 42,
        stream_format: DvrStreamFormat::M3u8,
    };
    let dvr_json = serde_json::to_value(&dvr).expect("serialize DvrSource");
    assert_eq!(dvr_json["sourceType"], "xtream");
    assert_eq!(dvr_json["xtreamId"], 42);

    let dl = DownloadItem {
        id: 1,
        playlist_id: "pl-1".to_string(),
        xtream_id: 100,
        content_type: DownloadContentType::Vod,
        programme_start: 0,
        catchup: None,
        series_xtream_id: None,
        season_number: None,
        episode_number: None,
        episode_identity_scope: None,
        title: "Movie".to_string(),
        url: "https://example.test/movie.mp4".to_string(),
        file_name: None,
        file_path: None,
        poster_url: None,
        request_headers: None,
        resume_validator: None,
        metadata_snapshot: None,
        status: DownloadStatus::Queued,
        bytes_downloaded: 0,
        total_bytes: Some(1024),
        error_message: None,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        drm: None,
    };
    assert_eq!(serde_json::to_value(&dl).expect("dl")["status"], "queued");

    let rec = RecordingItem {
        id: 7,
        session_id: None,
        owner_pid: Some(1234),
        status: RecordingStatus::Recording,
        recorder_kind: DvrRecorderKind::DvrManual,
        file_path: None,
        file_size_bytes: 0,
        channel_name: "News".to_string(),
        channel_logo_url: None,
        playlist_id: None,
        playlist_name: None,
        source_type: None,
        epg_channel_id: None,
        program_title: None,
        program_description: None,
        program_start: None,
        program_stop: None,
        programs_json: None,
        error_message: None,
        started_at: None,
        ended_at: None,
        stream_url: None,
        request_headers: None,
        dvr_source_json: None,
        scheduled_start: None,
        scheduled_stop: None,
        recording_directory: None,
        source_item_key: None,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    };
    assert_eq!(serde_json::to_value(&rec).expect("rec")["recorderKind"], "dvr-manual");

    let _ = (
        EpgChannel::default(),
        EpgProgram::default(),
        DbOperationEvent {
            operation_id: "op-1".to_string(),
            phase: "content".to_string(),
            processed: 5000,
            total: Some(10000),
        },
    );
}
