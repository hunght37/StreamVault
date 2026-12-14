use std::process::{Child, Command};

use crate::error::AppError;

/// Win32 process creation flag that suppresses console windows for child tools.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Configures a `std::process::Command` so Windows spawns it without a console flash.
pub fn configure_no_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = command;
    }
}

/// RAII wrapper around a Win32 Job Object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
///
/// Any child process assigned to this guard is automatically terminated by the Windows kernel
/// when the guard is dropped or the parent StreamVault process exits.
pub struct WinJobGuard {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
unsafe impl Send for WinJobGuard {}

#[cfg(windows)]
unsafe impl Sync for WinJobGuard {}

impl WinJobGuard {
    pub fn new() -> Result<Self, AppError> {
        #[cfg(windows)]
        {
            use std::mem::size_of;
            use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
            use windows_sys::Win32::System::JobObjects::{
                CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            };

            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return Err(AppError::io("Failed to create Win32 Job Object"));
            }

            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            let ok = unsafe {
                SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    (&raw const info).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if ok == 0 {
                let err = std::io::Error::last_os_error();
                unsafe {
                    CloseHandle(handle);
                }
                return Err(AppError::io(format!(
                    "Failed to configure JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: {err}"
                )));
            }

            Ok(Self { handle })
        }
        #[cfg(not(windows))]
        {
            Ok(Self {})
        }
    }

    /// Assigns an existing process by PID to this Job Object.
    pub fn assign_pid(&self, pid: u32) -> Result<(), AppError> {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::CloseHandle;
            use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
            use windows_sys::Win32::System::Threading::{
                OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
            };

            let proc_handle =
                unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
            if proc_handle.is_null() {
                let err = std::io::Error::last_os_error();
                return Err(AppError::io(format!(
                    "OpenProcess({pid}) failed for Job assignment: {err}"
                )));
            }

            let assigned = unsafe { AssignProcessToJobObject(self.handle, proc_handle) };
            let err = if assigned == 0 {
                Some(std::io::Error::last_os_error())
            } else {
                None
            };
            unsafe {
                CloseHandle(proc_handle);
            }

            if let Some(err) = err {
                return Err(AppError::io(format!(
                    "AssignProcessToJobObject({pid}) failed: {err}"
                )));
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = pid;
            Ok(())
        }
    }

    /// Assigns a spawned `std::process::Child` to this Job Object.
    pub fn assign_child(&self, child: &Child) -> Result<(), AppError> {
        self.assign_pid(child.id())
    }
}

impl Drop for WinJobGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
            if !self.handle.is_null() && self.handle != INVALID_HANDLE_VALUE {
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }
}
