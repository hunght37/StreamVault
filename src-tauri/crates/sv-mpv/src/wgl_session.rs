use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use sv_core::AppError;
use tokio::sync::broadcast;

use crate::bounds::bounds_to_physical;
use crate::ffi::{
    mpv_opengl_fbo, mpv_opengl_init_params, mpv_render_context, mpv_render_context_create,
    mpv_render_context_free, mpv_render_context_render, mpv_render_context_report_swap,
    mpv_render_context_set_update_callback, mpv_render_context_update, mpv_render_param,
    mpv_result, MPV_RENDER_API_TYPE_OPENGL, MPV_RENDER_PARAM_ADVANCED_CONTROL,
    MPV_RENDER_PARAM_API_TYPE, MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, MPV_RENDER_PARAM_FLIP_Y,
    MPV_RENDER_PARAM_INVALID, MPV_RENDER_PARAM_OPENGL_FBO, MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
    MPV_RENDER_UPDATE_FRAME,
};
use crate::frame_ring::{FrameRing, FrameSnapshot};
use crate::mpv_instance::MpvCore;
use crate::power_save::PowerSaveGuard;
use crate::types::{
    CssBounds, LoadStreamRequest, MpvCommand, MpvSessionConfig, MpvSessionSnapshot,
};
use crate::wgl_context::WglContext;

struct RenderWake {
    pair: Mutex<bool>,
    cv: Condvar,
}

impl RenderWake {
    fn new() -> Self {
        Self {
            pair: Mutex::new(false),
            cv: Condvar::new(),
        }
    }

    fn notify(&self) {
        if let Ok(mut pending) = self.pair.lock() {
            *pending = true;
            self.cv.notify_one();
        }
    }
}

unsafe extern "C" fn on_mpv_render_update(cb_ctx: *mut c_void) {
    if !cb_ctx.is_null() {
        (&*(cb_ctx as *const RenderWake)).notify();
    }
}

unsafe extern "C" fn get_proc_address_trampoline(
    ctx: *mut c_void,
    name: *const c_char,
) -> *mut c_void {
    if ctx.is_null() || name.is_null() {
        return std::ptr::null_mut();
    }
    let wgl = &*(ctx as *const WglContext);
    let Ok(str_name) = std::ffi::CStr::from_ptr(name).to_str() else {
        return std::ptr::null_mut();
    };
    wgl.get_proc_address(str_name)
}

pub struct WglOffscreenSession {
    pub session_id: String,
    core: Arc<MpvCore>,
    ring: Arc<FrameRing>,
    visible: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    wake: Arc<RenderWake>,
    render_thread: Option<JoinHandle<()>>,
}

impl WglOffscreenSession {
    pub fn create(
        session_id: String,
        css_bounds: CssBounds,
        zoom_factor: f64,
        display_scale_factor: f64,
        config: MpvSessionConfig,
        tx: broadcast::Sender<MpvSessionSnapshot>,
        power_save: Option<Arc<PowerSaveGuard>>,
    ) -> Result<Self, AppError> {
        let phys = bounds_to_physical(css_bounds, zoom_factor, display_scale_factor);
        let width = phys.width.max(1) as u32;
        let height = phys.height.max(1) as u32;

        let core = Arc::new(MpvCore::create_libmpv_render(
            session_id.clone(),
            &config,
            tx,
            power_save,
        )?);
        let ring = Arc::new(FrameRing::new(width, height));
        let visible = Arc::new(AtomicBool::new(true));
        let stop = Arc::new(AtomicBool::new(false));
        let wake = Arc::new(RenderWake::new());

        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Result<(), AppError>>(1);
        let (t_core, t_ring, t_visible, t_stop, t_wake) = (
            Arc::clone(&core),
            Arc::clone(&ring),
            Arc::clone(&visible),
            Arc::clone(&stop),
            Arc::clone(&wake),
        );

        let render_thread = thread::Builder::new()
            .name(format!("sv-wgl-{session_id}"))
            .spawn(move || {
                run_wgl_render_loop(
                    t_core, t_ring, t_visible, t_stop, t_wake, width, height, ready_tx,
                );
            })
            .map_err(|e| AppError::io(format!("Failed to spawn WGL render thread: {e}")))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                session_id,
                core,
                ring,
                visible,
                stop,
                wake,
                render_thread: Some(render_thread),
            }),
            Ok(Err(e)) => {
                stop.store(true, Ordering::Release);
                wake.notify();
                let _ = render_thread.join();
                Err(e)
            }
            Err(_) => {
                stop.store(true, Ordering::Release);
                wake.notify();
                let _ = render_thread.join();
                Err(AppError::internal("WGL render thread exited during startup"))
            }
        }
    }

    pub fn load_stream(&self, req: &LoadStreamRequest) -> Result<(), AppError> {
        self.core.load_stream(req)
    }

    pub fn command(&self, cmd: &MpvCommand) -> Result<MpvSessionSnapshot, AppError> {
        self.core.execute_command(cmd)
    }

    pub fn snapshot(&self) -> MpvSessionSnapshot {
        self.core.snapshot()
    }

    pub fn resize(
        &self,
        css_bounds: CssBounds,
        zoom_factor: f64,
        display_scale_factor: f64,
    ) -> u64 {
        let phys = bounds_to_physical(css_bounds, zoom_factor, display_scale_factor);
        let gen = self.ring.resize(phys.width.max(1) as u32, phys.height.max(1) as u32);
        self.wake.notify();
        gen
    }

    pub fn set_visible(&self, visible: bool) {
        self.visible.store(visible, Ordering::Release);
        if visible {
            self.wake.notify();
        }
    }

    pub fn latest_frame(&self) -> Option<FrameSnapshot> {
        self.ring.read_latest()
    }

    pub fn latest_frame_if_newer(&self, after_seq: u64) -> Option<FrameSnapshot> {
        self.ring.read_if_newer(after_seq)
    }

    pub fn frame_generation(&self) -> u64 {
        self.ring.generation()
    }

    pub fn dispose(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.wake.notify();
        if let Some(join) = self.render_thread.take() {
            let _ = join.join();
        }
    }
}

impl Drop for WglOffscreenSession {
    fn drop(&mut self) {
        self.dispose();
    }
}

#[allow(clippy::too_many_arguments)]
fn run_wgl_render_loop(
    core: Arc<MpvCore>,
    ring: Arc<FrameRing>,
    visible: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    wake: Arc<RenderWake>,
    init_w: u32,
    init_h: u32,
    ready_tx: std::sync::mpsc::SyncSender<Result<(), AppError>>,
) {
    let mut wgl = match WglContext::create_offscreen(init_w, init_h) {
        Ok(ctx) => ctx,
        Err(e) => {
            let _ = ready_tx.send(Err(e));
            return;
        }
    };

    let mut gl_init = mpv_opengl_init_params {
        get_proc_address: Some(get_proc_address_trampoline),
        get_proc_address_ctx: (&raw const wgl as *mut WglContext).cast::<c_void>(),
    };
    let mut adv: c_int = 1;
    let mut create_params = [
        mpv_render_param {
            type_: MPV_RENDER_PARAM_API_TYPE,
            data: MPV_RENDER_API_TYPE_OPENGL.as_ptr() as *mut c_void,
        },
        mpv_render_param {
            type_: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
            data: (&raw mut gl_init).cast::<c_void>(),
        },
        mpv_render_param {
            type_: MPV_RENDER_PARAM_ADVANCED_CONTROL,
            data: (&raw mut adv).cast::<c_void>(),
        },
        mpv_render_param {
            type_: MPV_RENDER_PARAM_INVALID,
            data: std::ptr::null_mut(),
        },
    ];

    let mut render_ctx: *mut mpv_render_context = std::ptr::null_mut();
    let code = unsafe {
        mpv_render_context_create(&raw mut render_ctx, core.raw_handle(), create_params.as_mut_ptr())
    };
    if let Err(e) = mpv_result(code, "mpv_render_context_create") {
        let _ = ready_tx.send(Err(e));
        return;
    }

    let wake_ptr = Arc::as_ptr(&wake) as *mut c_void;
    unsafe {
        mpv_render_context_set_update_callback(render_ctx, Some(on_mpv_render_update), wake_ptr);
    }
    let _ = ready_tx.send(Ok(()));

    while !stop.load(Ordering::Acquire) {
        if let Ok(mut pending) = wake.pair.lock() {
            while !*pending && !stop.load(Ordering::Acquire) {
                pending = match wake.cv.wait(pending) {
                    Ok(g) => g,
                    Err(e) => e.into_inner(),
                };
            }
            *pending = false;
        }
        if stop.load(Ordering::Acquire) {
            break;
        }

        let flags = unsafe { mpv_render_context_update(render_ctx) };
        if (flags & MPV_RENDER_UPDATE_FRAME) == 0 || !visible.load(Ordering::Acquire) {
            continue;
        }

        let (tw, th) = ring.target_dimensions();
        if wgl.resize(tw, th).is_err() {
            continue;
        }
        let mut fbo = mpv_opengl_fbo {
            fbo: wgl.fbo_id(),
            w: tw as c_int,
            h: th as c_int,
            internal_format: 0,
        };
        let mut flip_y: c_int = 0;
        let mut block_time: c_int = 0;
        let mut render_params = [
            mpv_render_param {
                type_: MPV_RENDER_PARAM_OPENGL_FBO,
                data: (&raw mut fbo).cast::<c_void>(),
            },
            mpv_render_param {
                type_: MPV_RENDER_PARAM_FLIP_Y,
                data: (&raw mut flip_y).cast::<c_void>(),
            },
            mpv_render_param {
                type_: MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                data: (&raw mut block_time).cast::<c_void>(),
            },
            mpv_render_param {
                type_: MPV_RENDER_PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];

        if unsafe { mpv_render_context_render(render_ctx, render_params.as_mut_ptr()) } >= 0 {
            let _ = ring.write_frame(tw, th, |buf| wgl.read_bgra_into(buf).is_ok());
            unsafe { mpv_render_context_report_swap(render_ctx) };
        }
    }

    unsafe {
        mpv_render_context_set_update_callback(render_ctx, None, std::ptr::null_mut());
        mpv_render_context_free(render_ctx);
    }
    wgl.release_current();
}
