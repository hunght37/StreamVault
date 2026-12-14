use crate::ffi::{
    cstr_opt, mpv_node, MPV_FORMAT_FLAG, MPV_FORMAT_INT64, MPV_FORMAT_NODE_ARRAY,
    MPV_FORMAT_NODE_MAP, MPV_FORMAT_STRING,
};
use crate::types::{MpvChapter, MpvTrackInfo};

const MAX_CHAPTERS: usize = 256;
const MAX_CHAPTER_TITLE_LEN: usize = 256;

/// Reads track lists (`audio`, `sub`) from an mpv `track-list` node.
///
/// # Safety
/// `node` must point to a valid `mpv_node` returned by libmpv.
pub unsafe fn parse_track_list(
    node: &mpv_node,
) -> (
    Vec<MpvTrackInfo>,
    Option<i64>,
    Vec<MpvTrackInfo>,
    Option<i64>,
) {
    let mut audio_tracks = Vec::new();
    let mut selected_audio = None;
    let mut subtitle_tracks = Vec::new();
    let mut selected_subtitle = None;

    if node.format != MPV_FORMAT_NODE_ARRAY || node.u.list.is_null() {
        return (
            audio_tracks,
            selected_audio,
            subtitle_tracks,
            selected_subtitle,
        );
    }

    let list = &*node.u.list;
    if list.num <= 0 || list.values.is_null() {
        return (
            audio_tracks,
            selected_audio,
            subtitle_tracks,
            selected_subtitle,
        );
    }

    let items = std::slice::from_raw_parts(list.values, list.num as usize);
    for item in items {
        if item.format != MPV_FORMAT_NODE_MAP || item.u.list.is_null() {
            continue;
        }
        let map = &*item.u.list;
        if map.num <= 0 || map.keys.is_null() || map.values.is_null() {
            continue;
        }

        let mut track_type: Option<String> = None;
        let mut id: Option<i64> = None;
        let mut title: Option<String> = None;
        let mut language: Option<String> = None;
        let mut selected = false;
        let mut default_track: Option<bool> = None;
        let mut forced: Option<bool> = None;

        let keys = std::slice::from_raw_parts(map.keys, map.num as usize);
        let vals = std::slice::from_raw_parts(map.values, map.num as usize);
        for (k_ptr, val) in keys.iter().zip(vals.iter()) {
            let Some(key) = cstr_opt(*k_ptr) else {
                continue;
            };
            match key.as_str() {
                "type" => track_type = node_as_string(val),
                "id" => id = node_as_i64(val),
                "title" => title = node_as_string(val),
                "lang" => language = node_as_string(val),
                "selected" => selected = node_as_bool(val).unwrap_or(false),
                "default" => default_track = node_as_bool(val),
                "forced" => forced = node_as_bool(val),
                _ => {}
            }
        }

        let (Some(kind), Some(track_id)) = (track_type, id) else {
            continue;
        };
        let info = MpvTrackInfo {
            id: track_id,
            title,
            language,
            selected,
            default_track,
            forced,
        };
        match kind.as_str() {
            "audio" => {
                if selected {
                    selected_audio = Some(track_id);
                }
                audio_tracks.push(info);
            }
            "sub" => {
                if selected {
                    selected_subtitle = Some(track_id);
                }
                subtitle_tracks.push(info);
            }
            _ => {}
        }
    }

    (
        audio_tracks,
        selected_audio,
        subtitle_tracks,
        selected_subtitle,
    )
}

/// Reads chapters from an mpv `chapter-list` node, capped at `256` entries.
///
/// # Safety
/// `node` must point to a valid `mpv_node` returned by libmpv.
pub unsafe fn parse_chapter_list(node: &mpv_node) -> Vec<MpvChapter> {
    let mut chapters = Vec::new();
    if node.format != MPV_FORMAT_NODE_ARRAY || node.u.list.is_null() {
        return chapters;
    }
    let list = &*node.u.list;
    if list.num <= 0 || list.values.is_null() {
        return chapters;
    }

    let items = std::slice::from_raw_parts(list.values, list.num as usize);
    for item in items.iter().take(MAX_CHAPTERS) {
        if item.format != MPV_FORMAT_NODE_MAP || item.u.list.is_null() {
            continue;
        }
        let map = &*item.u.list;
        if map.num <= 0 || map.keys.is_null() || map.values.is_null() {
            continue;
        }

        let mut time_seconds: Option<f64> = None;
        let mut title: Option<String> = None;

        let keys = std::slice::from_raw_parts(map.keys, map.num as usize);
        let vals = std::slice::from_raw_parts(map.values, map.num as usize);
        for (k_ptr, val) in keys.iter().zip(vals.iter()) {
            let Some(key) = cstr_opt(*k_ptr) else {
                continue;
            };
            match key.as_str() {
                "time" => time_seconds = node_as_f64(val),
                "title" => {
                    title = node_as_string(val).map(|s| {
                        s.trim()
                            .chars()
                            .take(MAX_CHAPTER_TITLE_LEN)
                            .collect::<String>()
                            .trim()
                            .to_string()
                    }).filter(|s| !s.is_empty());
                }
                _ => {}
            }
        }

        if let Some(t) = time_seconds {
            if t.is_finite() && t >= 0.0 {
                chapters.push(MpvChapter {
                    time_seconds: t,
                    title,
                });
            }
        }
    }

    chapters
}

unsafe fn node_as_string(node: &mpv_node) -> Option<String> {
    if node.format == MPV_FORMAT_STRING {
        cstr_opt(node.u.string)
    } else {
        None
    }
}

unsafe fn node_as_i64(node: &mpv_node) -> Option<i64> {
    if node.format == MPV_FORMAT_INT64 {
        Some(node.u.int64)
    } else {
        None
    }
}

unsafe fn node_as_bool(node: &mpv_node) -> Option<bool> {
    if node.format == MPV_FORMAT_FLAG {
        Some(node.u.flag != 0)
    } else {
        None
    }
}

unsafe fn node_as_f64(node: &mpv_node) -> Option<f64> {
    match node.format {
        crate::ffi::MPV_FORMAT_DOUBLE => Some(node.u.double_),
        MPV_FORMAT_INT64 => Some(node.u.int64 as f64),
        _ => None,
    }
}
