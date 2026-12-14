use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Once};
use std::thread::{self, JoinHandle};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use sv_core::AppError;

use crate::types::PhysicalBounds;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParentHwnd(pub isize);

impl ParentHwnd {
    pub fn from_raw(hwnd: isize) -> Result<Self, AppError> {
        if hwnd == 0 {
            return Err(AppError::validation("Parent HWND must be non-zero"));
        }
        Ok(Self(hwnd))
    }

    pub fn from_window_handle<W: HasWindowHandle>(window: &W) -> Result<Self, AppError> {
        let handle = window
            .window_handle()
            .map_err(|e| AppError::internal(format!("Failed to read window handle: {e}")))?;
        match handle.as_raw() {
            RawWindowHandle::Win32(win32) => Ok(Self(win32.hwnd.get())),
            _ => Err(AppError::validation(
                "StreamVault NativeHwnd requires a Win32 HWND",
            )),
        }
    }
}

/// Manages a Win32 child `HWND` (`WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN`,
/// `WS_EX_TRANSPARENT`, `WM_NCHITTEST -> HTTRANSPARENT`) on a dedicated Win32 message-pumping
/// thread so child creation and window messages never stall on un-pumped Tokio threads.
pub struct NativeHwndHost {
    hwnd_raw: isize,
    hidden: AtomicBool,
    destroyed: AtomicBool,
    thread: Option<JoinHandle<()>>,
}

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        PostMessageW, PostQuitMessage, RegisterClassExW, SetWindowPos, ShowWindow,
        TranslateMessage, HTTRANSPARENT, HWND_TOP, MSG, SWP_HIDEWINDOW, SWP_NOACTIVATE,
        SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNA, WM_APP, WM_ERASEBKGND, WM_NCHITTEST, WM_NCDESTROY,
        WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_NOPARENTNOTIFY,
        WS_EX_TRANSPARENT, WS_VISIBLE,
    };

    const WM_APP_DESTROY: u32 = WM_APP + 1;
    static REGISTER_CLASS: Once = Once::new();

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe extern "system" fn child_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            WM_ERASEBKGND => 1,
            WM_APP_DESTROY => {
                DestroyWindow(hwnd);
                0
            }
            WM_NCDESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    fn ensure_class_registered() -> Result<(), AppError> {
        let mut reg_error: Option<String> = None;
        REGISTER_CLASS.call_once(|| {
            let class_name = wide("StreamVaultMpvChildHost");
            // SAFETY: Null module name returns current process HINSTANCE.
            let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
            // SAFETY: BLACK_BRUSH is a valid stock brush index.
            let bg_brush = unsafe { GetStockObject(BLACK_BRUSH) };
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(child_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: bg_brush,
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: std::ptr::null_mut(),
            };
            // SAFETY: `wc` is fully initialized with static/valid pointers.
            let atom = unsafe { RegisterClassExW(&raw const wc) };
            if atom == 0 {
                let err = std::io::Error::last_os_error();
                // ERROR_CLASS_ALREADY_EXISTS (1410) is benign across test binaries.
                if err.raw_os_error() != Some(1410) {
                    reg_error = Some(format!("RegisterClassExW failed: {err}"));
                }
            }
        });
        if let Some(err) = reg_error {
            return Err(AppError::io(err));
        }
        Ok(())
    }

    pub fn spawn_child_host(
        parent: ParentHwnd,
        bounds: PhysicalBounds,
    ) -> Result<(isize, JoinHandle<()>), AppError> {
        ensure_class_registered()?;
        let (tx, rx) = mpsc::sync_channel::<Result<isize, AppError>>(1);
        let parent_raw = parent.0;

        let handle = thread::Builder::new()
            .name("sv-mpv-hwnd".to_string())
            .spawn(move || {
                let class_name = wide("StreamVaultMpvChildHost");
                let title = wide("StreamVault Video");
                // SAFETY: Null returns current process HINSTANCE.
                let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
                let style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
                let ex_style = WS_EX_TRANSPARENT | WS_EX_NOPARENTNOTIFY;
                // SAFETY: Valid Win32 parameters; `parent_raw` validated non-zero by caller.
                let hwnd = unsafe {
                    CreateWindowExW(
                        ex_style,
                        class_name.as_ptr(),
                        title.as_ptr(),
                        style,
                        bounds.x,
                        bounds.y,
                        bounds.width.max(1),
                        bounds.height.max(1),
                        parent_raw as HWND,
                        std::ptr::null_mut(),
                        hinstance,
                        std::ptr::null::<c_void>(),
                    )
                };
                if hwnd.is_null() {
                    let err = std::io::Error::last_os_error();
                    let _ = tx.send(Err(AppError::io(format!(
                        "CreateWindowExW failed for NativeHwnd child: {err}"
                    ))));
                    return;
                }

                let _ = tx.send(Ok(hwnd as isize));

                let mut msg: MSG = unsafe { std::mem::zeroed() };
                // SAFETY: Standard Win32 GetMessageW message pump on owning thread.
                while unsafe { GetMessageW(&raw mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
                    unsafe {
                        TranslateMessage(&raw const msg);
                        DispatchMessageW(&raw const msg);
                    }
                }
            })
            .map_err(|e| AppError::io(format!("Failed to spawn NativeHwnd thread: {e}")))?;

        match rx.recv() {
            Ok(Ok(hwnd_raw)) => Ok((hwnd_raw, handle)),
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                let _ = handle.join();
                Err(AppError::io("NativeHwnd creation thread exited prematurely"))
            }
        }
    }

    pub fn set_window_bounds(
        hwnd_raw: isize,
        bounds: PhysicalBounds,
        hidden: bool,
    ) -> Result<(), AppError> {
        let flags = if hidden {
            SWP_NOACTIVATE | SWP_HIDEWINDOW
        } else {
            SWP_NOACTIVATE | SWP_SHOWWINDOW
        };
        // SAFETY: `hwnd_raw` is a live child HWND owned by our pumping thread.
        let ok = unsafe {
            SetWindowPos(
                hwnd_raw as HWND,
                HWND_TOP,
                bounds.x,
                bounds.y,
                bounds.width.max(1),
                bounds.height.max(1),
                flags,
            )
        };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            return Err(AppError::io(format!("SetWindowPos failed: {err}")));
        }
        Ok(())
    }

    pub fn set_window_hidden(hwnd_raw: isize, hidden: bool) -> Result<(), AppError> {
        let cmd = if hidden { SW_HIDE } else { SW_SHOWNA };
        // SAFETY: `hwnd_raw` is a live child HWND owned by our pumping thread.
        unsafe {
            ShowWindow(hwnd_raw as HWND, cmd);
        }
        Ok(())
    }

    pub fn destroy_window_and_wait(hwnd_raw: isize, handle: JoinHandle<()>) {
        // SAFETY: Posts custom destroy message to owning thread's message queue.
        let posted = unsafe { PostMessageW(hwnd_raw as HWND, WM_APP_DESTROY, 0, 0) };
        if posted != 0 {
            let _ = handle.join();
        }
    }
}

impl NativeHwndHost {
    pub fn new(parent: ParentHwnd, bounds: PhysicalBounds) -> Result<Self, AppError> {
        #[cfg(windows)]
        {
            let (hwnd_raw, thread) = win32::spawn_child_host(parent, bounds)?;
            Ok(Self {
                hwnd_raw,
                hidden: AtomicBool::new(false),
                destroyed: AtomicBool::new(false),
                thread: Some(thread),
            })
        }
        #[cfg(not(windows))]
        {
            let _ = (parent, bounds);
            Err(AppError::validation(
                "NativeHwndHost is only supported on Windows",
            ))
        }
    }

    pub fn hwnd_raw(&self) -> isize {
        self.hwnd_raw
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden.load(Ordering::Acquire)
    }

    pub fn set_bounds(&self, bounds: PhysicalBounds) -> Result<(), AppError> {
        if self.destroyed.load(Ordering::Acquire) {
            return Err(AppError::validation("NativeHwndHost is already destroyed"));
        }
        #[cfg(windows)]
        {
            win32::set_window_bounds(self.hwnd_raw, bounds, self.hidden.load(Ordering::Acquire))
        }
        #[cfg(not(windows))]
        {
            let _ = bounds;
            Ok(())
        }
    }

    pub fn set_hidden(&self, hidden: bool) -> Result<(), AppError> {
        if self.destroyed.load(Ordering::Acquire) {
            return Err(AppError::validation("NativeHwndHost is already destroyed"));
        }
        self.hidden.store(hidden, Ordering::Release);
        #[cfg(windows)]
        {
            win32::set_window_hidden(self.hwnd_raw, hidden)
        }
        #[cfg(not(windows))]
        {
            Ok(())
        }
    }

    pub fn destroy(&mut self) {
        if self.destroyed.swap(true, Ordering::AcqRel) {
            return;
        }
        #[cfg(windows)]
        if let Some(handle) = self.thread.take() {
            win32::destroy_window_and_wait(self.hwnd_raw, handle);
        }
    }
}

impl Drop for NativeHwndHost {
    fn drop(&mut self) {
        self.destroy();
    }
}
