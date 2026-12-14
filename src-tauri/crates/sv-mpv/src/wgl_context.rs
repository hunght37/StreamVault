//! Offscreen Win32 WGL 3.2 Core OpenGL context + FBO BGRA readback for `mpv_render_context`.

use std::ffi::{c_int, c_void, CString};

use sv_core::AppError;

#[cfg(windows)]
use crate::wgl_gl::{
    create_offscreen_fbo, is_valid_wgl_proc, load_gl_fns, resolve_gl_proc, GlFns,
    WglCreateContextAttribsArbFn, GL_BGRA, GL_COLOR_BUFFER_BIT, GL_FRAMEBUFFER,
    GL_FRAMEBUFFER_COMPLETE, GL_PACK_ALIGNMENT, GL_RGBA, GL_RGBA8, GL_TEXTURE_2D,
    GL_UNSIGNED_BYTE, GL_VERSION, WGL_CONTEXT_CORE_PROFILE_BIT_ARB,
    WGL_CONTEXT_MAJOR_VERSION_ARB, WGL_CONTEXT_MINOR_VERSION_ARB, WGL_CONTEXT_PROFILE_MASK_ARB,
};

#[cfg(windows)]
pub struct WglContext {
    hwnd: windows_sys::Win32::Foundation::HWND,
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    hglrc: windows_sys::Win32::Graphics::OpenGL::HGLRC,
    opengl32: windows_sys::Win32::Foundation::HMODULE,
    gl: GlFns,
    fbo: u32,
    color_tex: u32,
    width: u32,
    height: u32,
    is_core_3_2: bool,
    gl_version: String,
}

#[cfg(not(windows))]
pub struct WglContext {
    width: u32,
    height: u32,
}

impl WglContext {
    /// Creates an offscreen hidden 1x1 Win32 window + WGL 3.2 Core OpenGL context
    /// and initializes an FBO render target for `mpv_render_context`.
    pub fn create_offscreen(width: u32, height: u32) -> Result<Self, AppError> {
        #[cfg(windows)]
        {
            Self::create_offscreen_win32(width.max(1), height.max(1))
        }
        #[cfg(not(windows))]
        {
            let _ = (width, height);
            Err(AppError::validation(
                "WglContext is only supported on Windows",
            ))
        }
    }

    pub fn fbo_id(&self) -> c_int {
        #[cfg(windows)]
        {
            self.fbo as c_int
        }
        #[cfg(not(windows))]
        {
            0
        }
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn is_core_profile(&self) -> bool {
        #[cfg(windows)]
        {
            self.is_core_3_2
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    pub fn gl_version(&self) -> &str {
        #[cfg(windows)]
        {
            &self.gl_version
        }
        #[cfg(not(windows))]
        {
            ""
        }
    }

    pub fn make_current(&self) -> Result<(), AppError> {
        #[cfg(windows)]
        {
            let ok = unsafe {
                windows_sys::Win32::Graphics::OpenGL::wglMakeCurrent(self.hdc, self.hglrc)
            };
            if ok == 0 {
                return Err(AppError::internal(format!(
                    "wglMakeCurrent failed: {}",
                    std::io::Error::last_os_error()
                )));
            }
        }
        Ok(())
    }

    pub fn release_current(&self) {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::Graphics::OpenGL::wglMakeCurrent(
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
        }
    }

    pub fn get_proc_address(&self, name: &str) -> *mut c_void {
        #[cfg(windows)]
        {
            let Ok(cname) = CString::new(name) else {
                return std::ptr::null_mut();
            };
            unsafe { resolve_gl_proc(self.opengl32, cname.as_ptr()) }
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            std::ptr::null_mut()
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), AppError> {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h {
            return Ok(());
        }
        #[cfg(windows)]
        {
            self.make_current()?;
            unsafe {
                (self.gl.bind_texture)(GL_TEXTURE_2D, self.color_tex);
                (self.gl.tex_image_2d)(
                    GL_TEXTURE_2D,
                    0,
                    GL_RGBA8,
                    w as c_int,
                    h as c_int,
                    0,
                    GL_RGBA,
                    GL_UNSIGNED_BYTE,
                    std::ptr::null(),
                );
                (self.gl.bind_texture)(GL_TEXTURE_2D, 0);
            }
            self.width = w;
            self.height = h;
        }
        Ok(())
    }

    pub fn clear_rgba(&self, r: f32, g: f32, b: f32, a: f32) {
        #[cfg(windows)]
        unsafe {
            (self.gl.bind_framebuffer)(GL_FRAMEBUFFER, self.fbo);
            (self.gl.viewport)(0, 0, self.width as c_int, self.height as c_int);
            (self.gl.clear_color)(r, g, b, a);
            (self.gl.clear)(GL_COLOR_BUFFER_BIT);
            (self.gl.bind_framebuffer)(GL_FRAMEBUFFER, 0);
        }
    }

    /// Reads the offscreen FBO into `dest` as tightly packed `BGRA8888`.
    pub fn read_bgra_into(&self, dest: &mut Vec<u8>) -> Result<(), AppError> {
        let needed = (self.width as usize)
            .saturating_mul(self.height as usize)
            .saturating_mul(4);
        dest.resize(needed, 0);
        #[cfg(windows)]
        unsafe {
            (self.gl.bind_framebuffer)(GL_FRAMEBUFFER, self.fbo);
            (self.gl.pixel_storei)(GL_PACK_ALIGNMENT, 4);
            (self.gl.read_pixels)(
                0,
                0,
                self.width as c_int,
                self.height as c_int,
                GL_BGRA,
                GL_UNSIGNED_BYTE,
                dest.as_mut_ptr().cast::<c_void>(),
            );
            (self.gl.bind_framebuffer)(GL_FRAMEBUFFER, 0);
            (self.gl.finish)();
        }
        Ok(())
    }
}

#[cfg(windows)]
impl WglContext {
    fn create_offscreen_win32(width: u32, height: u32) -> Result<Self, AppError> {
        use std::sync::Once;
        use windows_sys::Win32::Foundation::FreeLibrary;
        use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
        use windows_sys::Win32::Graphics::OpenGL::{
            wglCreateContext, wglDeleteContext, wglGetProcAddress, wglMakeCurrent,
            ChoosePixelFormat, SetPixelFormat, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW,
            PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR,
        };
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, WNDCLASSEXW,
            WS_OVERLAPPED,
        };

        static REG: Once = Once::new();
        let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };

        REG.call_once(|| {
            let cname = wide("StreamVaultWglHiddenHost");
            let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0x0020, // CS_OWNDC
                lpfnWndProc: Some(DefWindowProcW),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: cname.as_ptr(),
                hIconSm: std::ptr::null_mut(),
            };
            unsafe { RegisterClassExW(&raw const wc) };
        });

        let cname = wide("StreamVaultWglHiddenHost");
        let title = wide("StreamVault WGL");
        let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                cname.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(AppError::internal("Failed to create hidden 1x1 WGL window"));
        }

        let hdc = unsafe { GetDC(hwnd) };
        if hdc.is_null() {
            unsafe { DestroyWindow(hwnd) };
            return Err(AppError::internal("GetDC failed for hidden WGL window"));
        }

        let mut pfd: PIXELFORMATDESCRIPTOR = unsafe { std::mem::zeroed() };
        pfd.nSize = std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16;
        pfd.nVersion = 1;
        pfd.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
        pfd.iPixelType = PFD_TYPE_RGBA as u8;
        pfd.cColorBits = 32;
        pfd.cAlphaBits = 8;

        let pf = unsafe { ChoosePixelFormat(hdc, &raw const pfd) };
        if pf == 0 || unsafe { SetPixelFormat(hdc, pf, &raw const pfd) } == 0 {
            unsafe {
                ReleaseDC(hwnd, hdc);
                DestroyWindow(hwnd);
            }
            return Err(AppError::internal("SetPixelFormat failed for WGL context"));
        }

        let opengl32 = unsafe { LoadLibraryW(wide("opengl32.dll").as_ptr()) };
        if opengl32.is_null() {
            unsafe {
                ReleaseDC(hwnd, hdc);
                DestroyWindow(hwnd);
            }
            return Err(AppError::internal("LoadLibraryW(opengl32.dll) failed"));
        }

        let temp_rc = unsafe { wglCreateContext(hdc) };
        if temp_rc.is_null() || unsafe { wglMakeCurrent(hdc, temp_rc) } == 0 {
            if !temp_rc.is_null() {
                unsafe { wglDeleteContext(temp_rc) };
            }
            unsafe {
                FreeLibrary(opengl32);
                ReleaseDC(hwnd, hdc);
                DestroyWindow(hwnd);
            }
            return Err(AppError::internal("Failed to create bootstrap WGL context"));
        }

        let mut hglrc = temp_rc;
        let mut is_core_3_2 = false;
        let proc_ptr = unsafe { wglGetProcAddress(c"wglCreateContextAttribsARB".as_ptr().cast()) };
        if is_valid_wgl_proc(proc_ptr) {
            let create_attribs: WglCreateContextAttribsArbFn =
                unsafe { std::mem::transmute(proc_ptr) };
            let attribs = [
                WGL_CONTEXT_MAJOR_VERSION_ARB,
                3,
                WGL_CONTEXT_MINOR_VERSION_ARB,
                2,
                WGL_CONTEXT_PROFILE_MASK_ARB,
                WGL_CONTEXT_CORE_PROFILE_BIT_ARB,
                0,
            ];
            let core_rc = unsafe { create_attribs(hdc, std::ptr::null_mut(), attribs.as_ptr()) };
            if !core_rc.is_null() {
                if unsafe { wglMakeCurrent(hdc, core_rc) } != 0 {
                    unsafe { wglDeleteContext(temp_rc) };
                    hglrc = core_rc;
                    is_core_3_2 = true;
                } else {
                    unsafe { wglDeleteContext(core_rc) };
                }
            }
        }

        let gl = match unsafe { load_gl_fns(opengl32) } {
            Ok(fns) => fns,
            Err(e) => {
                unsafe {
                    wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut());
                    wglDeleteContext(hglrc);
                    FreeLibrary(opengl32);
                    ReleaseDC(hwnd, hdc);
                    DestroyWindow(hwnd);
                }
                return Err(e);
            }
        };

        let ver_ptr = unsafe { (gl.get_string)(GL_VERSION) };
        let gl_version = if ver_ptr.is_null() {
            String::new()
        } else {
            unsafe { std::ffi::CStr::from_ptr(ver_ptr.cast()) }
                .to_string_lossy()
                .into_owned()
        };

        let (fbo, color_tex, status) = unsafe { create_offscreen_fbo(&gl, width, height) };
        if status != GL_FRAMEBUFFER_COMPLETE {
            unsafe {
                (gl.delete_framebuffers)(1, &raw const fbo);
                (gl.delete_textures)(1, &raw const color_tex);
                wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut());
                wglDeleteContext(hglrc);
                FreeLibrary(opengl32);
                ReleaseDC(hwnd, hdc);
                DestroyWindow(hwnd);
            }
            return Err(AppError::internal(format!(
                "Offscreen WGL FBO incomplete (status=0x{status:X}, GL={gl_version})"
            )));
        }

        Ok(Self {
            hwnd,
            hdc,
            hglrc,
            opengl32,
            gl,
            fbo,
            color_tex,
            width,
            height,
            is_core_3_2,
            gl_version,
        })
    }
}

#[cfg(windows)]
impl Drop for WglContext {
    fn drop(&mut self) {
        unsafe {
            let _ = self.make_current();
            if self.fbo != 0 {
                (self.gl.delete_framebuffers)(1, &raw const self.fbo);
            }
            if self.color_tex != 0 {
                (self.gl.delete_textures)(1, &raw const self.color_tex);
            }
            windows_sys::Win32::Graphics::OpenGL::wglMakeCurrent(
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if !self.hglrc.is_null() {
                windows_sys::Win32::Graphics::OpenGL::wglDeleteContext(self.hglrc);
            }
            if !self.opengl32.is_null() {
                windows_sys::Win32::Foundation::FreeLibrary(self.opengl32);
            }
            if !self.hdc.is_null() && !self.hwnd.is_null() {
                windows_sys::Win32::Graphics::Gdi::ReleaseDC(self.hwnd, self.hdc);
            }
            if !self.hwnd.is_null() {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.hwnd);
            }
        }
    }
}
