//! Xtream Codes, Stalker/Ministra, and TMDB portal clients for StreamVault.

pub mod hash;
pub mod http;
pub mod resolver;
pub mod stalker;
pub mod stalker_auth;
pub mod stalker_discovery;
pub mod stalker_identity;
pub mod stalker_ops;
pub mod stalker_season_title;
pub mod stalker_series;
pub mod stalker_series_playback;
pub mod stalker_series_types;
pub mod stalker_types;
pub mod stalker_wire;
pub mod title_norm;
pub mod title_norm_tags;
pub mod tmdb;
pub mod tmdb_cache;
pub mod vod_multisource;
pub mod xtream;
pub mod xtream_epg;
pub mod xtream_models;
pub mod xtream_ops;
pub mod xtream_timezone;
pub mod xtream_urls;

pub use http::{
    PortalCancelToken, PortalHttpBytesResponse, PortalHttpClient, PortalHttpResponse,
    PortalHttpStream, PortalRequestOptions,
};
pub use resolver::PortalStreamResolverImpl;
pub use stalker::{normalize_watchdog_seconds, StalkerClient, STALKER_WATCHDOG_DEFAULT_SECONDS};
pub use stalker_discovery::{
    build_stalker_endpoint_candidates, build_stalker_portal_page_candidates,
    classify_stalker_auth_failure_body, classify_stalker_probe_response,
    detect_stalker_portal_page_redirect, is_full_stalker_portal_url,
    is_stalker_auth_failure_body_or_json, is_stalker_auth_failure_value,
    normalize_stalker_portal_input_url, StalkerAuthFailureBody, StalkerProbeClassification,
};
pub use stalker_identity::{
    derive_device_ids_from_mac, derive_serial_number_from_mac, has_infomir_mac_oui, normalize_mac,
    normalize_stalker_serial_number, stalker_identity_fingerprint, stalker_session_fingerprint,
    StalkerIdentity, INFOMIR_MAC_OUI, LEGACY_DEFAULT_STALKER_SERIAL, STALKER_MAG_USER_AGENT,
    STALKER_STB_PROFILE_PARAMS, STALKER_STREAM_USER_AGENT,
};
pub use stalker_ops::build_stream_headers;
pub use stalker_season_title::{
    extract_season_from_title, has_season_range_in_title, resolve_enrichment_season_number,
};
pub use stalker_series::{fetch_ordered_rows, load_stalker_series_catalog};
pub use stalker_series_playback::{
    normalize_stalker_playback_command, resolve_stalker_episode_command,
    resolve_stalker_playback_url, resolve_stalker_static_playback_url, should_resolve_movie_file_id,
};
pub use stalker_series_types::{
    is_stalker_series_item, is_stalker_truthy_flag, StalkerResolvedEpisode, StalkerSeasonGroup,
    StalkerSeriesCatalog, StalkerSeriesMode, StalkerVodEpisodeCoords,
};
pub use stalker_types::{
    StalkerAuthResult, StalkerConfig, StalkerDiscoveryResult, StalkerResolvedStream,
};
pub use stalker_wire::{
    build_stalker_identity_headers_and_params, build_stalker_request_url,
    build_stalker_serial_cfduid, encode_stalker_cmd_value, generate_prehash,
    is_stalker_stream_credential_safe,
};
pub use title_norm::{
    normalize_title, normalize_title_keys, release_tag_year, NormalizedTitleKeys,
};
pub use tmdb::TmdbClient;
pub use tmdb_cache::{
    TmdbMediaType, TMDB_DEFAULT_BASE_URL, TMDB_DETAILS_CACHE_TTL_SECS,
    TMDB_NEGATIVE_CACHE_TTL_SECS, TMDB_TRENDING_CACHE_TTL_SECS,
};
pub use vod_multisource::{
    build_vod_source_match_key, build_vod_source_match_key_candidates,
    build_vod_source_match_key_write_keys, is_tmdb_match_key, VodMultisourceService,
};
pub use xtream::XtreamClient;
pub use xtream_epg::{normalize_epg_listings, NormalizedXtreamEpgItem};
pub use xtream_models::{
    resolve_xtream_portal_expiration, resolve_xtream_portal_status,
    resolve_xtream_vod_playback_source, XtreamAccountResponse, XtreamCodeAction, XtreamConnection,
    XtreamEpgListing, XtreamEpgResponse, XtreamPortalStatus, XtreamServerInfo, XtreamUserInfo,
    XtreamVodPlaybackSource, XTREAM_CLIENT_USER_AGENT,
};
pub use xtream_timezone::{
    derive_xtream_server_utc_offset_minutes, format_fixed_offset_timezone,
    format_xtream_catchup_start, is_supported_timezone_name, parse_fixed_offset_timezone,
    parse_xtream_server_local_datetime, resolve_xtream_server_timezone, XtreamServerClockInfo,
};
pub use xtream_urls::{
    build_xtream_live_urls, build_xtream_request_headers, build_xtream_stream_url,
    build_xtream_timeshift_url, normalize_xtream_server_url, to_xtream_category_input,
    to_xtream_content_input,
};

pub fn crate_name() -> &'static str {
    "sv-portals"
}
