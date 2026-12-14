use chrono::Utc;
use sv_core::{AppError, RecordingStatus};
use sv_db::DbHandle;

pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        const STILL_ACTIVE: u32 = 259;

        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return false;
        }
        let mut exit_code: u32 = 0;
        let ok = unsafe { GetExitCodeProcess(handle, &raw mut exit_code) };
        unsafe {
            CloseHandle(handle);
        }
        ok != 0 && exit_code == STILL_ACTIVE
    }
    #[cfg(not(windows))]
    {
        pid == std::process::id()
    }
}

/// Marks any `recording` rows in SQLite whose `owner_pid` is dead or belongs to
/// a prior process as `interrupted` on application startup.
pub async fn recover_stale_recordings_on_startup(db: &DbHandle) -> Result<usize, AppError> {
    let current_pid = std::process::id();
    let active_rows = db
        .read(|conn| {
            let all = sv_db::repos::recordings::list_recordings(conn)?;
            Ok(all
                .into_iter()
                .filter(|r| r.status == RecordingStatus::Recording)
                .collect::<Vec<_>>())
        })
        .await
        .map_err(|e| AppError::database(e.to_string()))?;

    let mut stale_ids = Vec::new();
    for row in active_rows {
        let alive = row
            .owner_pid
            .is_some_and(|pid| pid == current_pid && is_pid_alive(pid));
        if !alive {
            stale_ids.push(row.id);
        }
    }

    if stale_ids.is_empty() {
        return Ok(0);
    }

    let count = db
        .write("dvr-recover-stale", move |conn, _| {
            let mut updated = 0usize;
            for id in stale_ids {
                sv_db::repos::recordings::update_recording_status(
                    conn,
                    id,
                    RecordingStatus::Interrupted,
                    None,
                    Some(&Utc::now().to_rfc3339()),
                    None,
                    Some("Recording interrupted when previous StreamVault process exited"),
                )?;
                updated += 1;
            }
            Ok(updated)
        })
        .await
        .map_err(|e| AppError::database(e.to_string()))?;

    Ok(count)
}
