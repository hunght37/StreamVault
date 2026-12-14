use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};
use sv_core::{DvrRecorderKind, RecordingItem, RecordingSourceType, RecordingStatus};

use crate::error::{map_sqlite_err, DbResult};

pub fn recording_status_str(s: RecordingStatus) -> &'static str {
    match s {
        RecordingStatus::Scheduled => "scheduled",
        RecordingStatus::Recording => "recording",
        RecordingStatus::Completed => "completed",
        RecordingStatus::Interrupted => "interrupted",
        RecordingStatus::Failed => "failed",
    }
}

fn parse_recording_status(s: &str) -> RecordingStatus {
    match s {
        "scheduled" => RecordingStatus::Scheduled,
        "completed" => RecordingStatus::Completed,
        "interrupted" => RecordingStatus::Interrupted,
        "failed" => RecordingStatus::Failed,
        _ => RecordingStatus::Recording,
    }
}

fn recorder_kind_str(k: DvrRecorderKind) -> &'static str {
    match k {
        DvrRecorderKind::Mpv => "mpv",
        DvrRecorderKind::DvrManual => "dvr-manual",
        DvrRecorderKind::DvrScheduled => "dvr-scheduled",
    }
}

fn parse_recorder_kind(s: &str) -> DvrRecorderKind {
    match s {
        "dvr-manual" => DvrRecorderKind::DvrManual,
        "dvr-scheduled" => DvrRecorderKind::DvrScheduled,
        _ => DvrRecorderKind::Mpv,
    }
}

fn source_type_str(t: RecordingSourceType) -> &'static str {
    match t {
        RecordingSourceType::M3u => "m3u",
        RecordingSourceType::Xtream => "xtream",
        RecordingSourceType::Stalker => "stalker",
    }
}

fn parse_source_type(s: &str) -> Option<RecordingSourceType> {
    match s {
        "m3u" => Some(RecordingSourceType::M3u),
        "xtream" => Some(RecordingSourceType::Xtream),
        "stalker" => Some(RecordingSourceType::Stalker),
        _ => None,
    }
}

fn map_recording_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<RecordingItem> {
    let st: String = r.get("status")?;
    let rk: String = r.get("recorder_kind")?;
    let src: Option<String> = r.get("source_type")?;
    let headers_raw: Option<String> = r.get("request_headers")?;
    let request_headers: Option<BTreeMap<String, String>> =
        headers_raw.and_then(|s| serde_json::from_str(&s).ok());
    Ok(RecordingItem {
        id: r.get("id")?,
        session_id: r.get("session_id")?,
        owner_pid: r.get::<_, Option<i64>>("owner_pid")?.map(|v| v as u32),
        status: parse_recording_status(&st),
        recorder_kind: parse_recorder_kind(&rk),
        file_path: r.get("file_path")?,
        file_size_bytes: r.get::<_, Option<i64>>("file_size_bytes")?.unwrap_or(0).max(0) as u64,
        channel_name: r.get("channel_name")?,
        channel_logo_url: r.get("channel_logo_url")?,
        playlist_id: r.get("playlist_id")?,
        playlist_name: r.get("playlist_name")?,
        source_type: src.as_deref().and_then(parse_source_type),
        epg_channel_id: r.get("epg_channel_id")?,
        program_title: r.get("program_title")?,
        program_description: r.get("program_description")?,
        program_start: r.get("program_start")?,
        program_stop: r.get("program_stop")?,
        programs_json: r.get("programs_json")?,
        error_message: r.get("error_message")?,
        started_at: r.get("started_at")?,
        ended_at: r.get("ended_at")?,
        stream_url: r.get("stream_url")?,
        request_headers,
        dvr_source_json: r.get("dvr_source_json")?,
        scheduled_start: r.get("scheduled_start")?,
        scheduled_stop: r.get("scheduled_stop")?,
        recording_directory: r.get("recording_directory")?,
        source_item_key: r.get("source_item_key")?,
        created_at: r.get::<_, Option<String>>("created_at")?.unwrap_or_default(),
        updated_at: r.get::<_, Option<String>>("updated_at")?.unwrap_or_default(),
    })
}

pub fn create_recording(conn: &mut Connection, item: &RecordingItem) -> DbResult<i64> {
    let headers_json = item
        .request_headers
        .as_ref()
        .and_then(|h| serde_json::to_string(h).ok());
    conn.execute(
        "INSERT INTO recordings (
            session_id, owner_pid, status, recorder_kind, file_path, file_size_bytes,
            channel_name, channel_logo_url, playlist_id, playlist_name, source_type,
            epg_channel_id, program_title, program_description, program_start, program_stop,
            programs_json, error_message, started_at, ended_at, stream_url, request_headers,
            dvr_source_json, scheduled_start, scheduled_stop, recording_directory, source_item_key
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            ?7, ?8, ?9, ?10, ?11,
            ?12, ?13, ?14, ?15, ?16,
            ?17, ?18, ?19, ?20, ?21, ?22,
            ?23, ?24, ?25, ?26, ?27
         )",
        params![
            item.session_id,
            item.owner_pid.map(i64::from),
            recording_status_str(item.status),
            recorder_kind_str(item.recorder_kind),
            item.file_path.as_deref().unwrap_or(""),
            item.file_size_bytes as i64,
            item.channel_name,
            item.channel_logo_url,
            item.playlist_id,
            item.playlist_name,
            item.source_type.map(source_type_str),
            item.epg_channel_id,
            item.program_title,
            item.program_description,
            item.program_start,
            item.program_stop,
            item.programs_json,
            item.error_message,
            item.started_at.as_deref().unwrap_or(""),
            item.ended_at,
            item.stream_url,
            headers_json,
            item.dvr_source_json,
            item.scheduled_start,
            item.scheduled_stop,
            item.recording_directory,
            item.source_item_key,
        ],
    )
    .map_err(map_sqlite_err)?;
    Ok(conn.last_insert_rowid())
}

pub fn get_recording(conn: &Connection, id: i64) -> DbResult<Option<RecordingItem>> {
    conn.query_row("SELECT * FROM recordings WHERE id = ?1", [id], map_recording_row)
        .optional()
        .map_err(map_sqlite_err)
}

pub fn list_recordings(conn: &Connection) -> DbResult<Vec<RecordingItem>> {
    let mut stmt = conn
        .prepare("SELECT * FROM recordings ORDER BY id DESC")
        .map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map([], map_recording_row)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub fn list_scheduled_recordings(conn: &Connection) -> DbResult<Vec<RecordingItem>> {
    let mut stmt = conn
        .prepare(
            "SELECT * FROM recordings
             WHERE status = 'scheduled'
             ORDER BY scheduled_start ASC, id ASC",
        )
        .map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map([], map_recording_row)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub fn update_recording_status(
    conn: &mut Connection,
    id: i64,
    status: RecordingStatus,
    file_size_bytes: Option<u64>,
    ended_at: Option<&str>,
    programs_json: Option<&str>,
    error_message: Option<&str>,
) -> DbResult<()> {
    conn.execute(
        "UPDATE recordings
         SET status = ?1,
             file_size_bytes = COALESCE(?2, file_size_bytes),
             ended_at = COALESCE(?3, ended_at),
             programs_json = COALESCE(?4, programs_json),
             error_message = ?5,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?6",
        params![
            recording_status_str(status),
            file_size_bytes.map(|v| v as i64),
            ended_at,
            programs_json,
            error_message,
            id,
        ],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn mark_stale_recordings_interrupted(
    conn: &mut Connection,
    current_pid: u32,
) -> DbResult<usize> {
    conn.execute(
        "UPDATE recordings
         SET status = 'interrupted',
             ended_at = COALESCE(ended_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE status = 'recording'
           AND (owner_pid IS NULL OR owner_pid <> ?1)",
        [i64::from(current_pid)],
    )
    .map_err(map_sqlite_err)
}

pub fn delete_recording(conn: &mut Connection, id: i64) -> DbResult<()> {
    conn.execute("DELETE FROM recordings WHERE id = ?1", [id])
        .map_err(map_sqlite_err)?;
    Ok(())
}
