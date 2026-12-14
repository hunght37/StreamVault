//! Dynamic OpenGL/WGL function pointer definitions and loader for `WglContext`.

#![cfg(windows)]

use std::ffi::{c_char, c_int, c_uint, c_void};

use sv_core::AppError;
use windows_sys::Win32::Foundation::{HMODULE, PROC};
use windows_sys::Win32::Graphics::Gdi::HDC;
use windows_sys::Win32::Graphics::OpenGL::{wglGetProcAddress, HGLRC};
use windows_sys::Win32::System::LibraryLoader::GetProcAddress;

pub const GL_TEXTURE_2D: c_uint = 0x0DE1;
pub const GL_UNSIGNED_BYTE: c_uint = 0x1401;
pub const GL_RGBA: c_uint = 0x1908;
pub const GL_RGBA8: c_int = 0x8058;
pub const GL_BGRA: c_uint = 0x80E1;
pub const GL_TEXTURE_MAG_FILTER: c_uint = 0x2800;
pub const GL_TEXTURE_MIN_FILTER: c_uint = 0x2801;
pub const GL_TEXTURE_WRAP_S: c_uint = 0x2802;
pub const GL_TEXTURE_WRAP_T: c_uint = 0x2803;
pub const GL_LINEAR: c_int = 0x2601;
pub const GL_CLAMP_TO_EDGE: c_int = 0x812F;
pub const GL_PACK_ALIGNMENT: c_uint = 0x0D05;
pub const GL_COLOR_BUFFER_BIT: c_uint = 0x00004000;
pub const GL_FRAMEBUFFER: c_uint = 0x8D40;
pub const GL_COLOR_ATTACHMENT0: c_uint = 0x8CE0;
pub const GL_FRAMEBUFFER_COMPLETE: c_uint = 0x8CD5;
pub const GL_VERSION: c_uint = 0x1F02;

pub const WGL_CONTEXT_MAJOR_VERSION_ARB: c_int = 0x2091;
pub const WGL_CONTEXT_MINOR_VERSION_ARB: c_int = 0x2092;
pub const WGL_CONTEXT_PROFILE_MASK_ARB: c_int = 0x9126;
pub const WGL_CONTEXT_CORE_PROFILE_BIT_ARB: c_int = 0x0001;

pub type WglCreateContextAttribsArbFn =
    unsafe extern "system" fn(hdc: HDC, hshare: HGLRC, attribs: *const c_int) -> HGLRC;

pub type GlGenFramebuffersFn = unsafe extern "system" fn(n: c_int, ids: *mut c_uint);
pub type GlBindFramebufferFn = unsafe extern "system" fn(target: c_uint, fb: c_uint);
pub type GlDeleteFramebuffersFn = unsafe extern "system" fn(n: c_int, ids: *const c_uint);
pub type GlFramebufferTexture2DFn = unsafe extern "system" fn(
    target: c_uint,
    attachment: c_uint,
    textarget: c_uint,
    texture: c_uint,
    level: c_int,
);
pub type GlCheckFramebufferStatusFn = unsafe extern "system" fn(target: c_uint) -> c_uint;
pub type GlGenTexturesFn = unsafe extern "system" fn(n: c_int, textures: *mut c_uint);
pub type GlBindTextureFn = unsafe extern "system" fn(target: c_uint, texture: c_uint);
pub type GlDeleteTexturesFn = unsafe extern "system" fn(n: c_int, textures: *const c_uint);
pub type GlTexImage2DFn = unsafe extern "system" fn(
    target: c_uint,
    level: c_int,
    internalformat: c_int,
    width: c_int,
    height: c_int,
    border: c_int,
    format: c_uint,
    type_: c_uint,
    pixels: *const c_void,
);
pub type GlTexParameteriFn =
    unsafe extern "system" fn(target: c_uint, pname: c_uint, param: c_int);
pub type GlReadPixelsFn = unsafe extern "system" fn(
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    format: c_uint,
    type_: c_uint,
    pixels: *mut c_void,
);
pub type GlPixelStoreiFn = unsafe extern "system" fn(pname: c_uint, param: c_int);
pub type GlViewportFn = unsafe extern "system" fn(x: c_int, y: c_int, width: c_int, height: c_int);
pub type GlClearColorFn = unsafe extern "system" fn(r: f32, g: f32, b: f32, a: f32);
pub type GlClearFn = unsafe extern "system" fn(mask: c_uint);
pub type GlFinishFn = unsafe extern "system" fn();
pub type GlGetStringFn = unsafe extern "system" fn(name: c_uint) -> *const u8;

pub struct GlFns {
    pub gen_framebuffers: GlGenFramebuffersFn,
    pub bind_framebuffer: GlBindFramebufferFn,
    pub delete_framebuffers: GlDeleteFramebuffersFn,
    pub framebuffer_texture_2d: GlFramebufferTexture2DFn,
    pub check_framebuffer_status: GlCheckFramebufferStatusFn,
    pub gen_textures: GlGenTexturesFn,
    pub bind_texture: GlBindTextureFn,
    pub delete_textures: GlDeleteTexturesFn,
    pub tex_image_2d: GlTexImage2DFn,
    pub tex_parameteri: GlTexParameteriFn,
    pub read_pixels: GlReadPixelsFn,
    pub pixel_storei: GlPixelStoreiFn,
    pub viewport: GlViewportFn,
    pub clear_color: GlClearColorFn,
    pub clear: GlClearFn,
    pub finish: GlFinishFn,
    pub get_string: GlGetStringFn,
}

pub fn is_valid_wgl_proc(ptr: PROC) -> bool {
    match ptr {
        None => false,
        Some(f) => {
            let addr = f as usize;
            addr != 0 && addr != 1 && addr != 2 && addr != 3 && addr != usize::MAX
        }
    }
}

pub unsafe fn resolve_gl_proc(opengl32: HMODULE, name: *const c_char) -> *mut c_void {
    let wgl_ptr = wglGetProcAddress(name.cast());
    if is_valid_wgl_proc(wgl_ptr) {
        return wgl_ptr.map_or(std::ptr::null_mut(), |f| f as *mut c_void);
    }
    let dll_ptr = GetProcAddress(opengl32, name.cast());
    dll_ptr.map_or(std::ptr::null_mut(), |f| f as *mut c_void)
}

pub unsafe fn load_gl_fns(opengl32: HMODULE) -> Result<GlFns, AppError> {
    macro_rules! load {
        ($name:literal, $ty:ty) => {{
            let p = resolve_gl_proc(opengl32, concat!($name, "\0").as_ptr().cast());
            if p.is_null() {
                return Err(AppError::internal(concat!(
                    "Missing required OpenGL entry point: ",
                    $name
                )));
            }
            std::mem::transmute::<*mut c_void, $ty>(p)
        }};
    }
    Ok(GlFns {
        gen_framebuffers: load!("glGenFramebuffers", GlGenFramebuffersFn),
        bind_framebuffer: load!("glBindFramebuffer", GlBindFramebufferFn),
        delete_framebuffers: load!("glDeleteFramebuffers", GlDeleteFramebuffersFn),
        framebuffer_texture_2d: load!("glFramebufferTexture2D", GlFramebufferTexture2DFn),
        check_framebuffer_status: load!("glCheckFramebufferStatus", GlCheckFramebufferStatusFn),
        gen_textures: load!("glGenTextures", GlGenTexturesFn),
        bind_texture: load!("glBindTexture", GlBindTextureFn),
        delete_textures: load!("glDeleteTextures", GlDeleteTexturesFn),
        tex_image_2d: load!("glTexImage2D", GlTexImage2DFn),
        tex_parameteri: load!("glTexParameteri", GlTexParameteriFn),
        read_pixels: load!("glReadPixels", GlReadPixelsFn),
        pixel_storei: load!("glPixelStorei", GlPixelStoreiFn),
        viewport: load!("glViewport", GlViewportFn),
        clear_color: load!("glClearColor", GlClearColorFn),
        clear: load!("glClear", GlClearFn),
        finish: load!("glFinish", GlFinishFn),
        get_string: load!("glGetString", GlGetStringFn),
    })
}

pub unsafe fn create_offscreen_fbo(gl: &GlFns, width: u32, height: u32) -> (u32, u32, c_uint) {
    let mut fbo: c_uint = 0;
    let mut color_tex: c_uint = 0;
    (gl.gen_textures)(1, &raw mut color_tex);
    (gl.bind_texture)(GL_TEXTURE_2D, color_tex);
    (gl.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    (gl.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    (gl.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    (gl.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    (gl.tex_image_2d)(
        GL_TEXTURE_2D,
        0,
        GL_RGBA8,
        width as c_int,
        height as c_int,
        0,
        GL_RGBA,
        GL_UNSIGNED_BYTE,
        std::ptr::null(),
    );
    (gl.bind_texture)(GL_TEXTURE_2D, 0);

    (gl.gen_framebuffers)(1, &raw mut fbo);
    (gl.bind_framebuffer)(GL_FRAMEBUFFER, fbo);
    (gl.framebuffer_texture_2d)(
        GL_FRAMEBUFFER,
        GL_COLOR_ATTACHMENT0,
        GL_TEXTURE_2D,
        color_tex,
        0,
    );
    let status = (gl.check_framebuffer_status)(GL_FRAMEBUFFER);
    (gl.bind_framebuffer)(GL_FRAMEBUFFER, 0);
    (fbo, color_tex, status)
}
