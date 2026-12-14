//! Hybrid media downloads, SHA-256 offline artwork cache, and Live DVR for StreamVault.

pub mod artwork_cache;
pub mod artwork_format;
pub mod catchup_ts;
pub mod download_queue;
pub mod download_types;
pub mod download_worker;
pub mod dvr_capture;
pub mod dvr_ffmpeg;
pub mod dvr_manager;
pub mod dvr_n_m3u8dl;
pub mod dvr_recovery;
pub mod dvr_scheduler;
pub mod file_reservation;
pub mod http_client;
pub mod locator;
pub mod n_m3u8dl_runner;
pub mod overlap_verifier;
pub mod reqwest_transfer;
pub mod transfer_types;

pub use artwork_cache::ArtworkCache;
pub use artwork_format::{
    artwork_key, artwork_local_url, is_valid_artwork_key, sniff_artwork_extension,
    validate_artwork_url, ArtworkExt, ARTWORK_DIRECTORY, ARTWORK_HOST, ARTWORK_MAX_CACHE_BYTES,
    ARTWORK_MAX_IMAGE_BYTES, ARTWORK_SCHEME,
};
pub use catchup_ts::{
    compute_archive_byte_limit, download_catchup_ts, CatchupTransferOutcome,
    CatchupTransferRequest, TsSyncValidator, ARCHIVE_DISK_RESERVE_BYTES, ARCHIVE_MAX_BYTES,
    TS_PACKET_SIZE, TS_SYNC_BYTE,
};
pub use download_queue::DownloadQueueManager;
pub use download_types::EnqueueDownloadRequest;
pub use download_worker::{
    select_download_route, DownloadProgressEvent, DownloadRoute, MediaToolSettings,
};
pub use dvr_capture::{validate_dvr_stream_url, DvrStartManualRequest, DvrStatusEvent};
pub use dvr_ffmpeg::{
    build_args as build_ffmpeg_dvr_args, run_ffmpeg_capture, run_ffmpeg_capture_with_policy,
    stop_ffmpeg_gracefully, DvrFfmpegRequest, DEFAULT_FFMPEG_GRACE_STOP,
};
pub use dvr_manager::DvrManager;
pub use dvr_n_m3u8dl::{
    build_live_args as build_n_m3u8dl_live_args, run_live_capture, DvrNM3u8dlRequest,
};
pub use dvr_recovery::{is_pid_alive, recover_stale_recordings_on_startup};
pub use dvr_scheduler::{DvrScheduleRequest, DvrScheduler};
pub use file_reservation::{
    available_disk_bytes, find_available_final_path, partial_download_path, partial_file_size,
    reserve_download_part, reserve_recording_path, sanitize_filename, sanitize_filename_stem,
    ReservedDownloadPaths,
};
pub use locator::{
    resolve_media_tool, resolve_media_tool_detailed, resolve_media_tool_with_env,
    resolve_media_tools_status, MediaToolReport, MediaToolsStatus, ResolvedMediaTool, ToolSource,
};
pub use n_m3u8dl_runner::{
    build_args as build_n_m3u8dl_args, parse_progress_percent, run_n_m3u8dl, NM3u8dlProgress,
    NM3u8dlRequest,
};
pub use overlap_verifier::{
    classify_range_not_satisfiable, extract_strong_validator, parse_content_range_start,
    parse_content_range_total, parse_unsatisfied_range_total, read_partial_tail,
    OverlapMismatchError, OverlapVerifier, RangeNotSatisfiableAction, OVERLAP_VERIFICATION_BYTES,
};
pub use reqwest_transfer::transfer_direct_file;
pub use transfer_types::{
    DirectTransferOutcome, DirectTransferRequest, TransferCancelSignal, TransferProgressUpdate,
};

pub fn crate_name() -> &'static str {
    "sv-media"
}
