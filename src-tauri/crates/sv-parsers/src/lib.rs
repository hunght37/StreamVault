//! Streaming M3U/KODIPROP/Catch-up and quick-xml XMLTV parsers for StreamVault.

pub mod catchup;
pub mod error;
pub mod kodiprop;
pub mod m3u;
pub mod m3u_attrs;
pub mod m3u_utils;
pub mod m3u_vod;
pub mod xmltv;
pub mod xmltv_decode;
pub mod xmltv_time;

pub use catchup::{
    get_m3u_archive_days, get_m3u_catchup_window_end_seconds, is_m3u_catchup_playback_supported,
    resolve_m3u_catchup_url,
};
pub use error::ParserError;
pub use kodiprop::{extract_drm_from_raw, is_clear_key_license_type};
pub use m3u::{
    parse_m3u_reader, parse_m3u_str, parse_m3u_stream, ParsedM3uPlaylist,
    M3U_AUTO_IMPORT_EPG_URL_LIMIT, M3U_RECOMMENDED_EPG_URL_LIMIT,
};
pub use m3u_attrs::{extract_m3u_epg_urls, get_filename_from_url, M3uHeader};
pub use m3u_utils::{apply_channel_name_strip, strip_country_prefix};
pub use m3u_vod::{
    get_extension_from_url, get_playback_media_extension_from_url, has_episode_marker,
    is_dash_channel, is_dash_stream_url, is_likely_m3u_movie, is_likely_m3u_vod,
};
pub use xmltv::{parse_xmltv_stream, parse_xmltv_stream_with_options, XmltvBatch, XmltvParseStats};
pub use xmltv_decode::{
    XmltvCompression, XmltvParseOptions, DEFAULT_XMLTV_CHANNEL_BATCH_SIZE,
    DEFAULT_XMLTV_MAX_DECOMPRESSED_BYTES, DEFAULT_XMLTV_PROGRAM_BATCH_SIZE,
};
pub use xmltv_time::{
    parse_xmltv_date, parse_xmltv_epoch, parse_xmltv_epoch_f64, parse_xmltv_epoch_millis,
};

pub fn crate_name() -> &'static str {
    "sv-parsers"
}
