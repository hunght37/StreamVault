use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};
use sv_core::{DownloadContentType, DownloadItem, DownloadStatus};

use crate::error::{map_sqlite_err, DbResult};

fn content_type_str(t: DownloadContentType) -> &'static str {
    match t {
        DownloadContentType::Vod => "vod",
        DownloadContentType::Episode => "episode",
        DownloadContentType::Catchup => "catchup",
    }
}

fn parse_content_type(s: &str) -> DownloadContentType {
    match s {
        "episode" => DownloadContentType::Episode,
        "catchup" => DownloadContentType::Catchup,
        _ => DownloadContentType::Vod,
    }
}

pub fn status_str(s: DownloadStatus) -> &'static str {
    match s {
        DownloadStatus::Queued => "queued",
        DownloadStatus::Downloading => "downloading",
        DownloadStatus::Paused => "paused",
        DownloadStatus::Completed => "completed",
        DownloadStatus::Failed => "failed",
        DownloadStatus::Canceled => "canceled",
    }
}

fn parse_status(s: &str) -> DownloadStatus {
    match s {
        "downloading" => DownloadStatus::Downloading,
        "paused" => DownloadStatus::Paused,
        "completed" => DownloadStatus::Completed,
        "failed" => DownloadStatus::Failed,
        "canceled" => DownloadStatus::Canceled,
        _ => DownloadStatus::Queued,
    }
}

fn map_download_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<DownloadItem> {
    let ct: String = r.get("content_type")?;
    let st: String = r.get("status")?;
    let headers_raw: Option<String> = r.get("request_headers")?;
    let request_headers: Option<BTreeMap<String, String>> =
        headers_raw.and_then(|s| serde_json::from_str(&s).ok());
    Ok(DownloadItem {
        id: r.get("id")?,
        playlist_id: r.get("playlist_id")?,
        xtream_id: r.get("xtream_id")?,
        content_type: parse_content_type(&ct),
        programme_start: r.get::<_, Option<i64>>("programme_start")?.unwrap_or(0),
        catchup: r.get("catchup")?,
        series_xtream_id: r.get("series_xtream_id")?,
        season_number: r.get("season_number")?,
        episode_number: r.get("episode_number")?,
        episode_identity_scope: r.get("episode_identity_scope")?,
        title: r.get("title")?,
        url: r.get("url")?,
        file_name: r.get("file_name")?,
        file_path: r.get("file_path")?,
        poster_url: r.get("poster_url")?,
        request_headers,
        resume_validator: r.get("resume_validator")?,
        metadata_snapshot: r.get("metadata_snapshot")?,
        status: parse_status(&st),
        bytes_downloaded: r.get::<_, Option<i64>>("bytes_downloaded")?.unwrap_or(0).max(0) as u64,
        total_bytes: r.get::<_, Option<i64>>("total_bytes")?.map(|v| v.max(0) as u64),
        error_message: r.get("error_message")?,
        created_at: r.get::<_, Option<String>>("created_at")?.unwrap_or_default(),
        updated_at: r.get::<_, Option<String>>("updated_at")?.unwrap_or_default(),
        drm: None,
    })
}

pub fn enqueue_download(conn: &mut Connection, item: &DownloadItem) -> DbResult<i64> {
    let headers_json = item
        .request_headers
        .as_ref()
        .and_then(|h| serde_json::to_string(h).ok());
    conn.execute(
        "INSERT INTO downloads (
            playlist_id, xtream_id, content_type, programme_start, catchup,
            series_xtream_id, season_number, episode_number, episode_identity_scope,
            title, url, file_name, file_path, poster_url, request_headers,
            resume_validator, metadata_snapshot, status, bytes_downloaded, total_bytes, error_message
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5,
            ?6, ?7, ?8, ?9,
            ?10, ?11, ?12, ?13, ?14, ?15,
            ?16, ?17, ?18, ?19, ?20, ?21
         )",
        params![
            item.playlist_id,
            item.xtream_id,
            content_type_str(item.content_type),
            item.programme_start,
            item.catchup,
            item.series_xtream_id,
            item.season_number,
            item.episode_number,
            item.episode_identity_scope,
            item.title,
            item.url,
            item.file_name,
            item.file_path,
            item.poster_url,
            headers_json,
            item.resume_validator,
            item.metadata_snapshot,
            status_str(item.status),
            item.bytes_downloaded as i64,
            item.total_bytes.map(|v| v as i64),
            item.error_message,
        ],
    )
    .map_err(map_sqlite_err)?;
    Ok(conn.last_insert_rowid())
}

pub fn get_download(conn: &Connection, id: i64) -> DbResult<Option<DownloadItem>> {
    conn.query_row("SELECT * FROM downloads WHERE id = ?1", [id], map_download_row)
        .optional()
        .map_err(map_sqlite_err)
}

pub fn list_downloads(conn: &Connection) -> DbResult<Vec<DownloadItem>> {
    let mut stmt = conn
        .prepare("SELECT * FROM downloads ORDER BY id DESC")
        .map_err(map_sqlite_err)?;
    let rows = stmt
        .query_map([], map_download_row)
        .map_err(map_sqlite_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_err)?;
    Ok(rows)
}

pub fn update_download_progress(
    conn: &mut Connection,
    id: i64,
    bytes_downloaded: u64,
    total_bytes: Option<u64>,
    resume_validator: Option<&str>,
) -> DbResult<()> {
    conn.execute(
        "UPDATE downloads
         SET bytes_downloaded = ?1,
             total_bytes = COALESCE(?2, total_bytes),
             resume_validator = COALESCE(?3, resume_validator),
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?4",
        params![
            bytes_downloaded as i64,
            total_bytes.map(|v| v as i64),
            resume_validator,
            id
        ],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn update_download_status(
    conn: &mut Connection,
    id: i64,
    status: DownloadStatus,
    file_path: Option<&str>,
    error_message: Option<&str>,
) -> DbResult<()> {
    conn.execute(
        "UPDATE downloads
         SET status = ?1,
             file_path = COALESCE(?2, file_path),
             error_message = ?3,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?4",
        params![status_str(status), file_path, error_message, id],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn delete_download(conn: &mut Connection, id: i64) -> DbResult<()> {
    conn.execute("DELETE FROM downloads WHERE id = ?1", [id])
        .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn clear_completed_downloads(conn: &mut Connection) -> DbResult<usize> {
    conn.execute("DELETE FROM downloads WHERE status = 'completed'", [])
        .map_err(map_sqlite_err)
}

pub fn record_archive_finalization(
    conn: &mut Connection,
    download_id: i64,
    proof: &str,
) -> DbResult<()> {
    conn.execute(
        "INSERT INTO download_archive_finalizations (download_id, proof)
         VALUES (?1, ?2)
         ON CONFLICT(download_id) DO UPDATE SET proof = excluded.proof",
        params![download_id, proof],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn get_archive_finalization(conn: &Connection, download_id: i64) -> DbResult<Option<String>> {
    conn.query_row(
        "SELECT proof FROM download_archive_finalizations WHERE download_id = ?1",
        [download_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(map_sqlite_err)
}
