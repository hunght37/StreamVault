//! Hybrid Windows libmpv-2.dll playback engines (NativeHwnd & WglOffscreen) for StreamVault.

pub mod bounds;
pub mod external_player;
pub mod ffi;
pub mod frame_ring;
pub mod hwnd_host;
pub mod mpv_events;
pub mod mpv_instance;
pub mod mpv_node;
pub mod multiview;
pub mod options;
pub mod power_save;
pub mod session;
pub mod types;
pub mod wgl_context;
pub mod wgl_gl;
pub mod wgl_manager;
pub mod wgl_session;

pub use bounds::bounds_to_physical;
pub use external_player::{
    build_mpv_args, build_vlc_args, sanitize_cli_arguments, try_send_mpv_pipe_loadfile,
    ExternalPlayerKind, ExternalPlayerLaunchRequest, ExternalPlayerManager,
    ExternalPlayerSessionInfo, STREAMVAULT_MPV_PIPE_NAME,
};
pub use frame_ring::{FrameRing, FrameSnapshot};
pub use hwnd_host::{NativeHwndHost, ParentHwnd};
pub use multiview::{MultiviewRegistry, MAX_MULTIVIEW_SLOTS};
pub use options::{
    build_session_init_options, build_session_init_options_with_reconnect, build_tls_options,
    escape_mpv_header_value, extract_url_host, format_http_header_fields, is_forbidden_option_key,
    is_trusted_insecure_tls_host, merge_and_format_http_headers, parse_and_filter_extra_options,
    resolve_cacert_path, FilteredExtraOptions, DEFAULT_HWDEC_MODE,
    EMBEDDED_MPV_FORBIDDEN_OPTION_KEYS, EMBEDDED_MPV_NETWORK_DEFAULT_OPTIONS,
};
pub use power_save::PowerSaveGuard;
pub use session::MpvManager;
pub use types::{
    CssBounds, LoadStreamRequest, MpvChapter, MpvCommand, MpvErrorOrigin, MpvPictureAdjustments,
    MpvReconnectInfo, MpvSessionConfig, MpvSessionSnapshot, MpvSessionStatus, MpvStreamStats,
    MpvTrackInfo, PhysicalBounds,
};
pub use wgl_context::WglContext;
pub use wgl_manager::WglManager;
pub use wgl_session::WglOffscreenSession;

pub fn client_api_version() -> u32 {
    // SAFETY: mpv_client_api_version is a pure constant-returning C symbol in libmpv-2.dll.
    unsafe { ffi::mpv_client_api_version() as u32 }
}

pub fn crate_name() -> &'static str {
    "sv-mpv"
}
