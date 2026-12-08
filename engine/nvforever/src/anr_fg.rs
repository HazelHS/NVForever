//! Experimental Apex Neural Rendering (`ANR FG-V.B20`) Vulkan frame generation runtime.
//!
//! Activated ONLY when the player explicitly selects `ANR (Experimental)` under
//! `Display → Frame generation` (off by default; vanilla and FSR/DLSS paths are untouched).
//!
//! Security and lifecycle invariants:
//! - Never bundles any ANR binaries or weights in git.
//! - Loads ONLY from `<exe_dir>/anr/nvngx_dlssg.dll` after `nvf_dlss_files::anr::Bundle::open`
//!   verifies all 30 pinned files by byte size and SHA-256, rejects reparse points, hard links,
//!   and `<exe>.local` DLL redirection, and pins a read-only handle on the DLL.
//! - Refuses to load if another `nvngx_dlssg.dll` (such as NVIDIA DLSS-G) is already loaded
//!   in this process, logging an explicit restart message rather than colliding.
//! - Every failure (absent files, hash mismatch, Vulkan init failure, feature creation failure,
//!   or evaluation error) logs the exact diagnostic once, disables ANR for the session, and
//!   falls back cleanly without crashing or disturbing Vulkan/FSR/DLSS.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;

use bevy::camera::{CameraMainTextureUsages, NormalizedRenderTarget};
use bevy::core_pipeline::{prepass::ViewPrepassTextures, upscaling::upscaling, Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::{
    camera::{ExtractedCamera, TemporalJitter},
    renderer::{RenderAdapter, RenderContext, RenderDevice, RenderInstance, RenderQueue, ViewQuery},
    sync_world::MainEntity,
    view::{prepare_view_targets, DeferredSwapchain, ExtractedWindow, ViewTarget, STAND_INS},
    Render, RenderSystems,
};
use bevy::ui_render::{ui_pass, UiCameraView};

use crate::frame_gen::{
    frame_texture, supports_size, Capture, FrameGenKind, FrameGenRequest, GeneratedFrames, PendingGenerated, PendingReal, Stats, FRAME_FORMAT,
};
use crate::upscaler::prep::PreparedUpscale;

/// `NVF_ANR_FG=0` disables the experimental ANR runtime loader even when `ANR (Experimental)` is selected.
static ALLOWED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| !std::env::var("NVF_ANR_FG").is_ok_and(|v| v.trim() == "0"));

/// Session-scoped failure reason (0 = ok/untested).
const FAIL_NONE: u8 = 0;
const FAIL_DISABLED_ENV: u8 = 1;
const FAIL_CONFLICT_DLSSG: u8 = 2;
const FAIL_VERIFY: u8 = 3;
const FAIL_LOAD: u8 = 4;
const FAIL_INIT: u8 = 5;
const FAIL_EVALUATE: u8 = 6;

static SESSION_FAIL: AtomicU8 = AtomicU8::new(FAIL_NONE);
static ANR_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Whether the experimental ANR runtime is allowed by environment policy (`NVF_ANR_FG != 0`).
pub(crate) fn allowed() -> bool {
    *ALLOWED
}

/// If ANR failed earlier in this session, returns the concise settings-row reason.
pub(crate) fn session_failed() -> Option<&'static str> {
    if !allowed() {
        return Some("Disabled by NVF_ANR_FG=0");
    }
    match SESSION_FAIL.load(Ordering::Relaxed) {
        FAIL_NONE => None,
        FAIL_DISABLED_ENV => Some("Disabled by NVF_ANR_FG=0"),
        FAIL_CONFLICT_DLSSG => Some("Restart for ANR"),
        FAIL_VERIFY => Some("ANR files failed verification"),
        FAIL_LOAD => Some("ANR DLL failed to load"),
        FAIL_INIT => Some("ANR Vulkan init failed"),
        FAIL_EVALUATE => Some("ANR evaluation failed"),
        _ => Some("ANR unavailable"),
    }
}

/// True once ANR has actively generated at least one frame and has not failed this session.
#[allow(dead_code)]
pub(crate) fn active() -> bool {
    ANR_ACTIVE.load(Ordering::Relaxed) && SESSION_FAIL.load(Ordering::Relaxed) == FAIL_NONE
}

fn mark_failed(code: u8, detail: impl std::fmt::Display) {
    ANR_ACTIVE.store(false, Ordering::Relaxed);
    if SESSION_FAIL.compare_exchange(FAIL_NONE, code, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
        warn!("anr: disabled for this session: {detail}");
    }
}

/// Cleanly releases the ANR NGX feature, shuts down NGX, and unloads `nvngx_dlssg.dll`
/// while the Vulkan device and instance are still alive. No-op when ANR was never initialized.
pub(crate) fn shutdown() {
    #[cfg(windows)]
    ngx::shutdown();
}

/// Quiesces the render thread and shuts down an active ANR session before an immediate
/// process exit (`handoff.rs`), so `nvngx_dlssg.dll` never runs static Vulkan destructors
/// during `LdrShutdownProcess`. No-op when no ANR session was initialized (or when
/// `dlss::end_now` already shut down ANR while quiescing Streamline).
pub(crate) fn end_now(main_world: &mut World) {
    #[cfg(windows)]
    if ngx::has_session() {
        use bevy::ecs::schedule::MainThreadExecutor;
        use bevy::render::pipelined_rendering::RenderAppChannels;
        use bevy::tasks::ComputeTaskPool;

        let mut render_app = main_world.get_resource::<MainThreadExecutor>().cloned().and_then(|executor| {
            let mut channels = main_world.remove_resource::<RenderAppChannels>()?;
            ComputeTaskPool::get()
                .scope_with_executor(true, Some(&*executor.0), |s| {
                    s.spawn(async { channels.recv().await });
                })
                .pop()
                .flatten()
        });
        if let Some(app) = render_app.as_mut() {
            let _ = crate::frame_gen::stop_presenters(app.world_mut());
        }
        let quiet = crate::gpu_poll::quiet();
        ngx::shutdown();
        std::mem::forget(render_app);
        std::mem::forget(quiet);
    }
    #[cfg(not(windows))]
    let _ = main_world;
}

/// Registers the ANR render-world systems inside `FrameGenPlugin`.
pub(crate) fn add_systems(render: &mut SubApp) {
    render
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareViews).after(crate::upscaler::prep::prepare).before(prepare_view_targets))
        .add_systems(Core3d, capture_hudless.after(Core3dSystems::PostProcess).before(ui_pass))
        .add_systems(Core3d, generate.after(ui_pass).before(upscaling));
}

#[derive(Component)]
pub(crate) struct PreparedAnrFrameGen {
    render_size: UVec2,
    output_size: UVec2,
    /// Two HUD-less copies of the main texture (`Rgba16Float`), ping-ponged per frame.
    hudless: [wgpu::Texture; 2],
    hudless_at: AtomicUsize,
    /// Generated frame outputs (`STAND_INS` ring, matching `fg_presenter`).
    outputs: [wgpu::Texture; STAND_INS],
    output_next: AtomicU64,
    /// Fallback real-frame ring when presenting on the render thread (`NVF_FG_PRESENTER=0`).
    reals: std::sync::OnceLock<[wgpu::Texture; STAND_INS]>,
    real_next: AtomicU64,
    /// 4-byte storage buffer for `DLSSG.OutputDisableInterpolation`.
    disable_buf: wgpu::Buffer,
    frame_id: AtomicU64,
    captured: AtomicBool,
    history: AtomicBool,
    playing: bool,
    logged: AtomicBool,
    ui_layer: Option<(wgpu::Texture, wgpu::TextureView)>,
    composite: Mutex<Option<crate::fg_ui_layer::Composite>>,
    ui_said: AtomicBool,
}

impl PreparedAnrFrameGen {
    fn new(device: &wgpu::Device, render_size: UVec2, output_size: UVec2, playing: bool) -> Self {
        use wgpu::TextureUsages as U;
        let texture = |label, usage| frame_texture(device, output_size, label, usage);
        let disable_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("anr_disable_interpolation"),
            size: 16,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        Self {
            render_size,
            output_size,
            hudless: std::array::from_fn(|_| texture("anr_fg_hudless", U::TEXTURE_BINDING | U::COPY_DST | U::COPY_SRC)),
            hudless_at: AtomicUsize::new(0),
            outputs: std::array::from_fn(|_| texture("anr_fg_output", U::STORAGE_BINDING | U::TEXTURE_BINDING | U::COPY_SRC | U::COPY_DST | U::RENDER_ATTACHMENT)),
            output_next: AtomicU64::new(0),
            reals: std::sync::OnceLock::new(),
            real_next: AtomicU64::new(0),
            disable_buf,
            frame_id: AtomicU64::new(0),
            captured: AtomicBool::new(false),
            history: AtomicBool::new(false),
            playing,
            logged: AtomicBool::new(false),
            ui_layer: crate::fg_ui_layer::ENABLED.then(|| {
                let size = wgpu::Extent3d { width: output_size.x, height: output_size.y, depth_or_array_layers: 1 };
                let layer = crate::fg_ui_layer::layer_texture(device, size, FRAME_FORMAT, "anr_fg_ui_layer");
                let view = layer.create_view(&wgpu::TextureViewDescriptor::default());
                (layer, view)
            }),
            composite: Mutex::new(None),
            ui_said: AtomicBool::new(false),
        }
    }
}

#[allow(clippy::type_complexity)]
fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    request: Res<FrameGenRequest>,
    mut views: Query<(Entity, Option<&PreparedUpscale>, &mut CameraMainTextureUsages, Option<&mut PreparedAnrFrameGen>)>,
) {
    let want_anr = request.on() && request.mode() == Some(FrameGenKind::Anr) && session_failed().is_none();
    for (entity, prepared, mut usages, old) in &mut views {
        let Some(upscale) = prepared.filter(|u| want_anr && supports_size(u.output_size)) else {
            if old.is_some() {
                commands.entity(entity).remove::<PreparedAnrFrameGen>();
            }
            continue;
        };
        usages.0 |= wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC;
        match old {
            Some(mut old) if old.render_size == upscale.render_size && old.output_size == upscale.output_size => {
                old.playing = request.playing();
            }
            _ => {
                info!(
                    "anr: preparing experimental frame generation {}x{} -> {}x{}",
                    upscale.render_size.x, upscale.render_size.y, upscale.output_size.x, upscale.output_size.y
                );
                commands.entity(entity).insert(PreparedAnrFrameGen::new(device.wgpu_device(), upscale.render_size, upscale.output_size, request.playing()));
            }
        }
    }
}

fn capture_hudless(view: ViewQuery<(&ViewTarget, &PreparedAnrFrameGen, &PreparedUpscale)>, mut ctx: RenderContext) {
    let (target, fg, upscale) = view.into_inner();
    if !fg.playing || !upscale.history_valid.load(Ordering::Relaxed) || session_failed().is_some() {
        fg.captured.store(false, Ordering::Relaxed);
        return;
    }
    let hudless = &fg.hudless[fg.hudless_at.load(Ordering::Relaxed)];
    ctx.command_encoder().copy_texture_to_texture(target.main_texture().as_image_copy(), hudless.as_image_copy(), hudless.size());
    fg.captured.store(true, Ordering::Relaxed);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn generate(
    world: &World,
    view: ViewQuery<(&ViewTarget, &PreparedUpscale, &PreparedAnrFrameGen, &ExtractedCamera, Option<&ViewPrepassTextures>, &TemporalJitter, Option<&UiCameraView>)>,
    pending: Res<PendingReal>,
    pending_generated: Res<PendingGenerated>,
    stats: Res<Stats>,
    generated: Res<GeneratedFrames>,
    capture: Res<Capture>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    adapter: Res<RenderAdapter>,
    instance: Res<RenderInstance>,
    windows: Query<(MainEntity, &ExtractedWindow, Option<&DeferredSwapchain>)>,
    mut ctx: RenderContext,
) {
    let (target, upscale, fg, camera, prepass, jitter, ui) = view.into_inner();
    if !fg.captured.swap(false, Ordering::Relaxed) || !fg.playing || session_failed().is_some() {
        fg.history.store(false, Ordering::Relaxed);
        return;
    }
    let Some(NormalizedRenderTarget::Window(window)) = camera.target.as_ref() else {
        fg.history.store(false, Ordering::Relaxed);
        return;
    };
    let Some(motion) = prepass.and_then(|p| p.motion_vectors.as_ref()) else {
        fg.history.store(false, Ordering::Relaxed);
        return;
    };

    #[cfg(not(windows))]
    {
        let _ = (world, target, upscale, jitter, ui, pending, pending_generated, stats, generated, capture, device, queue, adapter, instance, windows, ctx, window, motion);
        mark_failed(FAIL_LOAD, "ANR FG-V.B20 is only available on Windows");
        return;
    }

    #[cfg(windows)]
    {
        let reset = upscale.reset || !fg.history.load(Ordering::Relaxed);
        let main: &wgpu::Texture = target.main_texture();
        let ui_layer = fg
            .ui_layer
            .as_ref()
            .filter(|(layer, _)| !reset && layer.format() == main.format() && layer.size() == main.size())
            .and_then(|(_, view)| match crate::fg_ui_layer::draw(world, ui, camera, &mut ctx, view) {
                Ok(()) => Some(view),
                Err(why) => {
                    if !fg.ui_said.swap(true, Ordering::Relaxed) {
                        warn!("anr: {why}; HUD overlay skipped on this frame (said once)");
                    }
                    None
                }
            });

        let at = fg.hudless_at.load(Ordering::Relaxed);
        let hudless = &fg.hudless[at];
        fg.hudless_at.store(1 - at, Ordering::Relaxed);
        let output = &fg.outputs[(fg.output_next.fetch_add(1, Ordering::Relaxed) % STAND_INS as u64) as usize];
        let frame_id = fg.frame_id.fetch_add(1, Ordering::Relaxed);

        let eval_result = ngx::evaluate_frame(
            device.wgpu_device(),
            &queue,
            &adapter,
            &instance,
            &mut ctx,
            ngx::EvalInputs {
                hudless,
                depth: &upscale.depth,
                motion: &motion.texture.texture,
                output,
                disable_buf: &fg.disable_buf,
                render_size: upscale.render_size,
                output_size: upscale.output_size,
                jitter_offset: -jitter.offset,
                camera_near: upscale.camera.near,
                camera_fov_y: upscale.camera.fov,
                reset,
                frame_id,
            },
        );
        if let Err(err) = eval_result {
            fg.history.store(false, Ordering::Relaxed);
            mark_failed(err.code, err.message);
            return;
        }

        if let Some(layer) = ui_layer {
            let mut composite = fg.composite.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let composite = composite.get_or_insert_with(|| crate::fg_ui_layer::Composite::new(device.wgpu_device(), FRAME_FORMAT));
            let output_view = output.create_view(&wgpu::TextureViewDescriptor::default());
            composite.draw(device.wgpu_device(), ctx.command_encoder(), layer, &output_view);
        }

        fg.history.store(true, Ordering::Relaxed);
        ANR_ACTIVE.store(true, Ordering::Relaxed);
        stats.real.fetch_add(1, Ordering::Relaxed);

        let out = target.out_texture();
        let found = windows.iter().find(|(w, ..)| *w == window.entity());
        let deferred = found.and_then(|(_, _, deferred)| deferred);
        let to_presenter = deferred.and_then(DeferredSwapchain::stand_in).zip(out).is_some_and(|((_, stand_in), out)| stand_in.id() == out.id());
        let to_window = deferred.is_none() && found.and_then(|(_, w, _)| w.swap_chain_texture_view.as_ref()).zip(out).is_some_and(|(image, out)| image.id() == out.id());

        let shown = || {
            stats.generated.fetch_add(1, Ordering::Relaxed);
            generated.0.fetch_add(1, Ordering::Relaxed);
            if !fg.logged.swap(true, Ordering::Relaxed) {
                info!(
                    "anr: active {}x{} -> {}x{} (FG-V.B20 Vulkan NGX, generated frame presented first, real frame second)",
                    fg.render_size.x, fg.render_size.y, fg.output_size.x, fg.output_size.y
                );
            }
        };

        if reset {
            // First frame after reset seeds ANR history without presenting a generated frame.
        } else if to_presenter {
            pending_generated.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((window.entity(), output.clone()));
            capture.record(device.wgpu_device(), ctx.command_encoder(), &[("0-hudless", hudless), ("1-generated", output), ("2-real", main)]);
            shown();
        } else if to_window {
            use wgpu::TextureUsages as U;
            let reals = fg.reals.get_or_init(|| std::array::from_fn(|_| frame_texture(device.wgpu_device(), fg.output_size, "anr_fg_real", U::TEXTURE_BINDING | U::COPY_DST | U::COPY_SRC)));
            let real = &reals[(fg.real_next.fetch_add(1, Ordering::Relaxed) % STAND_INS as u64) as usize];
            let size = real.size();
            let encoder = ctx.command_encoder();
            encoder.copy_texture_to_texture(main.as_image_copy(), real.as_image_copy(), size);
            encoder.copy_texture_to_texture(output.as_image_copy(), main.as_image_copy(), size);
            pending.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((window.entity(), real.clone()));
            capture.record(device.wgpu_device(), encoder, &[("0-hudless", hudless), ("1-generated", output), ("2-real", real)]);
            shown();
        } else {
            info!("anr: camera draws into a screenshot this frame; real frame presented alone");
        }
    }
}

#[cfg(windows)]
mod ngx {
    use std::collections::HashMap;
    use std::ffi::{c_char, c_void, CStr, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::panic::AssertUnwindSafe;
    use std::path::Path;
    use std::sync::{Mutex, PoisonError};

    use ash::vk;
    use bevy::log::info;
    use bevy::math::{UVec2, Vec2};
    use bevy::render::renderer::RenderContext;
    use nvf_dlss_files::anr::{self, Bundle};
    use windows_sys::Win32::Foundation::{FreeLibrary, GetLastError, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SAFE_CURRENT_DIRS, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };

    use super::{FAIL_CONFLICT_DLSSG, FAIL_DISABLED_ENV, FAIL_EVALUATE, FAIL_INIT, FAIL_LOAD, FAIL_VERIFY};

    /// NGX SDK API version (`NVSDK_NGX_VERSION_API_MACRO` = `0x0000015`).
    const NGX_VERSION_API: u32 = 0x0000_0015;
    /// `NVSDK_NGX_Feature_FrameGeneration = 11` (`nvsdk_ngx_defs.h`).
    const NGX_FEATURE_FRAME_GENERATION: u32 = 11;
    /// `NVSDK_NGX_Result_Success = 0x1` (`nvsdk_ngx_defs.h`).
    pub(super) const NGX_RESULT_SUCCESS: u32 = 0x1;
    /// `NVSDK_NGX_Result_Fail = 0xBAD00000` (`nvsdk_ngx_defs.h`).
    pub(super) const NGX_RESULT_FAIL: u32 = 0xBAD0_0000;
    const NGX_RESOURCE_VK_TYPE_IMAGEVIEW: u32 = 0;
    const NGX_RESOURCE_VK_TYPE_BUFFER: u32 = 1;

    /// Restricted search flags for loading the verified `<exe_dir>/anr/nvngx_dlssg.dll` by full path.
    const LOAD_FLAGS: u32 = LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SAFE_CURRENT_DIRS;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct NgxResult(pub(super) u32);

    impl NgxResult {
        pub(super) fn is_ok(self) -> bool {
            (self.0 & 0xFFF0_0000) != NGX_RESULT_FAIL
        }

        pub(super) fn hex(self) -> String {
            format!("0x{:08x}", self.0)
        }
    }

    #[derive(Debug)]
    pub(super) struct Fail {
        pub(super) code: u8,
        pub(super) message: String,
    }

    impl Fail {
        fn new(code: u8, message: impl Into<String>) -> Self {
            Self { code, message: message.into() }
        }
    }

    // -------------------------------------------------------------------------
    // NVSDK_NGX_Resource_VK structs (nvsdk_ngx_defs_vk.h)
    // -------------------------------------------------------------------------

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ImageViewInfoVk {
        image_view: vk::ImageView,
        image: vk::Image,
        subresource_range: vk::ImageSubresourceRange,
        format: vk::Format,
        width: u32,
        height: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct BufferInfoVk {
        buffer: vk::Buffer,
        size_in_bytes: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union ResourceVkUnion {
        image_view: ImageViewInfoVk,
        buffer: BufferInfoVk,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ResourceVk {
        resource: ResourceVkUnion,
        ty: u32,
        read_write: bool,
    }

    impl ResourceVk {
        fn image(
            image: vk::Image,
            image_view: vk::ImageView,
            format: vk::Format,
            width: u32,
            height: u32,
            aspect_mask: vk::ImageAspectFlags,
            read_write: bool,
        ) -> Self {
            Self {
                resource: ResourceVkUnion {
                    image_view: ImageViewInfoVk {
                        image_view,
                        image,
                        subresource_range: vk::ImageSubresourceRange {
                            aspect_mask,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        },
                        format,
                        width,
                        height,
                    },
                },
                ty: NGX_RESOURCE_VK_TYPE_IMAGEVIEW,
                read_write,
            }
        }

        fn buffer(buffer: vk::Buffer, size_in_bytes: u32, read_write: bool) -> Self {
            Self {
                resource: ResourceVkUnion { buffer: BufferInfoVk { buffer, size_in_bytes } },
                ty: NGX_RESOURCE_VK_TYPE_BUFFER,
                read_write,
            }
        }
    }

    // -------------------------------------------------------------------------
    // NVSDK_NGX_Parameter MSVC x64 C++ vtable (nvsdk_ngx_params.h)
    //
    // MSVC places overloaded virtual methods with the same name in reverse
    // declaration order within each overload group (`Set` × 8, `Get` × 8, `Reset` × 1).
    // -------------------------------------------------------------------------

    #[derive(Clone, Copy, Debug)]
    enum ParamValue {
        Number(f64),
        U64(u64),
        Pointer(*mut c_void),
    }

    // SAFETY: ParameterMap is only accessed while holding the SESSION mutex.
    unsafe impl Send for ParamValue {}

    #[repr(C)]
    pub(super) struct ParameterVtable {
        set_ptr: unsafe extern "C" fn(*mut ParameterMap, *const c_char, *mut c_void),
        set_d3d12: unsafe extern "C" fn(*mut ParameterMap, *const c_char, *mut c_void),
        set_d3d11: unsafe extern "C" fn(*mut ParameterMap, *const c_char, *mut c_void),
        set_i32: unsafe extern "C" fn(*mut ParameterMap, *const c_char, i32),
        set_u32: unsafe extern "C" fn(*mut ParameterMap, *const c_char, u32),
        set_f64: unsafe extern "C" fn(*mut ParameterMap, *const c_char, f64),
        set_f32: unsafe extern "C" fn(*mut ParameterMap, *const c_char, f32),
        set_u64: unsafe extern "C" fn(*mut ParameterMap, *const c_char, u64),
        get_ptr: unsafe extern "C" fn(*const ParameterMap, *const c_char, *mut *mut c_void) -> u32,
        get_d3d12: unsafe extern "C" fn(*const ParameterMap, *const c_char, *mut *mut c_void) -> u32,
        get_d3d11: unsafe extern "C" fn(*const ParameterMap, *const c_char, *mut *mut c_void) -> u32,
        get_i32: unsafe extern "C" fn(*const ParameterMap, *const c_char, *mut i32) -> u32,
        get_u32: unsafe extern "C" fn(*const ParameterMap, *const c_char, *mut u32) -> u32,
        get_f64: unsafe extern "C" fn(*const ParameterMap, *const c_char, *mut f64) -> u32,
        get_f32: unsafe extern "C" fn(*const ParameterMap, *const c_char, *mut f32) -> u32,
        get_u64: unsafe extern "C" fn(*const ParameterMap, *const c_char, *mut u64) -> u32,
        reset: unsafe extern "C" fn(*mut ParameterMap),
    }

    static PARAMETER_VTABLE: ParameterVtable = ParameterVtable {
        set_ptr: vt_set_ptr,
        set_d3d12: vt_set_ptr,
        set_d3d11: vt_set_ptr,
        set_i32: vt_set_i32,
        set_u32: vt_set_u32,
        set_f64: vt_set_f64,
        set_f32: vt_set_f32,
        set_u64: vt_set_u64,
        get_ptr: vt_get_ptr,
        get_d3d12: vt_get_ptr,
        get_d3d11: vt_get_ptr,
        get_i32: vt_get_i32,
        get_u32: vt_get_u32,
        get_f64: vt_get_f64,
        get_f32: vt_get_f32,
        get_u64: vt_get_u64,
        reset: vt_reset,
    };

    #[repr(C)]
    pub(super) struct ParameterMap {
        vtable: &'static ParameterVtable,
        values: HashMap<String, ParamValue>,
    }

    impl ParameterMap {
        pub(super) fn new() -> Box<Self> {
            Box::new(Self { vtable: &PARAMETER_VTABLE, values: HashMap::new() })
        }

        pub(super) fn as_ngx_ptr(&mut self) -> *mut c_void {
            std::ptr::from_mut(self).cast()
        }

        pub(super) fn set_u32(&mut self, name: &str, v: u32) {
            self.values.insert(name.to_string(), ParamValue::Number(f64::from(v)));
        }

        pub(super) fn set_u64(&mut self, name: &str, v: u64) {
            self.values.insert(name.to_string(), ParamValue::U64(v));
        }

        pub(super) fn set_f32(&mut self, name: &str, v: f32) {
            self.values.insert(name.to_string(), ParamValue::Number(f64::from(v)));
        }

        pub(super) fn set_ptr(&mut self, name: &str, v: *mut c_void) {
            self.values.insert(name.to_string(), ParamValue::Pointer(v));
        }

        pub(super) fn get_i32(&self, name: &str) -> Option<i32> {
            match self.values.get(name) {
                Some(ParamValue::Number(v)) => Some(*v as i32),
                Some(ParamValue::U64(v)) => Some(*v as i32),
                _ => None,
            }
        }

        pub(super) fn get_u32(&self, name: &str) -> Option<u32> {
            match self.values.get(name) {
                Some(ParamValue::Number(v)) => Some(*v as u32),
                Some(ParamValue::U64(v)) => Some(*v as u32),
                _ => None,
            }
        }

        pub(super) fn clear(&mut self) {
            self.values.clear();
        }
    }

    unsafe fn name_str<'a>(name: *const c_char) -> Option<&'a str> {
        if name.is_null() {
            return None;
        }
        unsafe { CStr::from_ptr(name) }.to_str().ok()
    }

    unsafe extern "C" fn vt_set_ptr(this: *mut ParameterMap, name: *const c_char, value: *mut c_void) {
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            if let (Some(map), Some(key)) = (this.as_mut(), name_str(name)) {
                map.values.insert(key.to_string(), ParamValue::Pointer(value));
            }
        }));
    }

    unsafe extern "C" fn vt_set_i32(this: *mut ParameterMap, name: *const c_char, value: i32) {
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            if let (Some(map), Some(key)) = (this.as_mut(), name_str(name)) {
                map.values.insert(key.to_string(), ParamValue::Number(f64::from(value)));
            }
        }));
    }

    unsafe extern "C" fn vt_set_u32(this: *mut ParameterMap, name: *const c_char, value: u32) {
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            if let (Some(map), Some(key)) = (this.as_mut(), name_str(name)) {
                map.values.insert(key.to_string(), ParamValue::Number(f64::from(value)));
            }
        }));
    }

    unsafe extern "C" fn vt_set_f64(this: *mut ParameterMap, name: *const c_char, value: f64) {
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            if let (Some(map), Some(key)) = (this.as_mut(), name_str(name)) {
                map.values.insert(key.to_string(), ParamValue::Number(value));
            }
        }));
    }

    unsafe extern "C" fn vt_set_f32(this: *mut ParameterMap, name: *const c_char, value: f32) {
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            if let (Some(map), Some(key)) = (this.as_mut(), name_str(name)) {
                map.values.insert(key.to_string(), ParamValue::Number(f64::from(value)));
            }
        }));
    }

    unsafe extern "C" fn vt_set_u64(this: *mut ParameterMap, name: *const c_char, value: u64) {
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            if let (Some(map), Some(key)) = (this.as_mut(), name_str(name)) {
                map.values.insert(key.to_string(), ParamValue::U64(value));
            }
        }));
    }

    unsafe extern "C" fn vt_get_ptr(this: *const ParameterMap, name: *const c_char, out: *mut *mut c_void) -> u32 {
        std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            let (Some(map), Some(key), Some(slot)) = (this.as_ref(), name_str(name), out.as_mut()) else {
                return NGX_RESULT_FAIL;
            };
            match map.values.get(key) {
                Some(ParamValue::Pointer(p)) => {
                    *slot = *p;
                    NGX_RESULT_SUCCESS
                }
                _ => NGX_RESULT_FAIL,
            }
        }))
        .unwrap_or(NGX_RESULT_FAIL)
    }

    unsafe extern "C" fn vt_get_i32(this: *const ParameterMap, name: *const c_char, out: *mut i32) -> u32 {
        std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            let (Some(map), Some(key), Some(slot)) = (this.as_ref(), name_str(name), out.as_mut()) else {
                return NGX_RESULT_FAIL;
            };
            match map.values.get(key) {
                Some(ParamValue::Number(n)) => {
                    *slot = *n as i32;
                    NGX_RESULT_SUCCESS
                }
                Some(ParamValue::U64(n)) => {
                    *slot = *n as i32;
                    NGX_RESULT_SUCCESS
                }
                _ => NGX_RESULT_FAIL,
            }
        }))
        .unwrap_or(NGX_RESULT_FAIL)
    }

    unsafe extern "C" fn vt_get_u32(this: *const ParameterMap, name: *const c_char, out: *mut u32) -> u32 {
        std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            let (Some(map), Some(key), Some(slot)) = (this.as_ref(), name_str(name), out.as_mut()) else {
                return NGX_RESULT_FAIL;
            };
            match map.values.get(key) {
                Some(ParamValue::Number(n)) => {
                    *slot = *n as u32;
                    NGX_RESULT_SUCCESS
                }
                Some(ParamValue::U64(n)) => {
                    *slot = *n as u32;
                    NGX_RESULT_SUCCESS
                }
                _ => NGX_RESULT_FAIL,
            }
        }))
        .unwrap_or(NGX_RESULT_FAIL)
    }

    unsafe extern "C" fn vt_get_f64(this: *const ParameterMap, name: *const c_char, out: *mut f64) -> u32 {
        std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            let (Some(map), Some(key), Some(slot)) = (this.as_ref(), name_str(name), out.as_mut()) else {
                return NGX_RESULT_FAIL;
            };
            match map.values.get(key) {
                Some(ParamValue::Number(n)) => {
                    *slot = *n;
                    NGX_RESULT_SUCCESS
                }
                Some(ParamValue::U64(n)) => {
                    *slot = *n as f64;
                    NGX_RESULT_SUCCESS
                }
                _ => NGX_RESULT_FAIL,
            }
        }))
        .unwrap_or(NGX_RESULT_FAIL)
    }

    unsafe extern "C" fn vt_get_f32(this: *const ParameterMap, name: *const c_char, out: *mut f32) -> u32 {
        std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            let (Some(map), Some(key), Some(slot)) = (this.as_ref(), name_str(name), out.as_mut()) else {
                return NGX_RESULT_FAIL;
            };
            match map.values.get(key) {
                Some(ParamValue::Number(n)) => {
                    *slot = *n as f32;
                    NGX_RESULT_SUCCESS
                }
                Some(ParamValue::U64(n)) => {
                    *slot = *n as f32;
                    NGX_RESULT_SUCCESS
                }
                _ => NGX_RESULT_FAIL,
            }
        }))
        .unwrap_or(NGX_RESULT_FAIL)
    }

    unsafe extern "C" fn vt_get_u64(this: *const ParameterMap, name: *const c_char, out: *mut u64) -> u32 {
        std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            let (Some(map), Some(key), Some(slot)) = (this.as_ref(), name_str(name), out.as_mut()) else {
                return NGX_RESULT_FAIL;
            };
            match map.values.get(key) {
                Some(ParamValue::U64(n)) => {
                    *slot = *n;
                    NGX_RESULT_SUCCESS
                }
                Some(ParamValue::Number(n)) => {
                    *slot = *n as u64;
                    NGX_RESULT_SUCCESS
                }
                _ => NGX_RESULT_FAIL,
            }
        }))
        .unwrap_or(NGX_RESULT_FAIL)
    }

    unsafe extern "C" fn vt_reset(this: *mut ParameterMap) {
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            if let Some(map) = this.as_mut() {
                map.values.clear();
            }
        }));
    }

    // -------------------------------------------------------------------------
    // NGX Vulkan DLL export signatures (apex-compute/ANR record/capture/capture.cpp)
    // -------------------------------------------------------------------------

    type VkInitExt2Fn = unsafe extern "C" fn(
        app_id: u64,
        data_path: *const u16,
        instance: vk::Instance,
        physical: vk::PhysicalDevice,
        device: vk::Device,
        gipa: *const c_void,
        gdpa: *const c_void,
        version: u32,
        common_info: *const c_void,
    ) -> u32;
    type VkShutdown1Fn = unsafe extern "C" fn(device: vk::Device) -> u32;
    type VkPopulateFn = unsafe extern "C" fn(params: *mut c_void) -> u32;
    type VkCreateFeature1Fn = unsafe extern "C" fn(
        device: vk::Device,
        cmd_buf: vk::CommandBuffer,
        feature: u32,
        params: *mut c_void,
        out_handle: *mut *mut c_void,
    ) -> u32;
    type VkEvaluateFeatureFn = unsafe extern "C" fn(
        cmd_buf: vk::CommandBuffer,
        handle: *const c_void,
        params: *mut c_void,
        callback: *const c_void,
    ) -> u32;
    type VkReleaseFeatureFn = unsafe extern "C" fn(handle: *mut c_void) -> u32;

    pub(super) struct Library {
        module: HMODULE,
        init_ext2: VkInitExt2Fn,
        shutdown1: Option<VkShutdown1Fn>,
        populate: Option<VkPopulateFn>,
        create_feature1: VkCreateFeature1Fn,
        evaluate_feature: VkEvaluateFeatureFn,
        release_feature: VkReleaseFeatureFn,
        bundle: Bundle,
    }

    impl Drop for Library {
        fn drop(&mut self) {
            if !self.module.is_null() {
                // SAFETY: `self.module` was loaded via `LoadLibraryExW` and has not been freed.
                // Unloading before `Held` drops ensures `nvngx_dlssg.dll`'s `DLL_PROCESS_DETACH`
                // static destructors run while the Vulkan device and instance are still alive.
                unsafe { FreeLibrary(self.module) };
                self.module = std::ptr::null_mut();
            }
        }
    }

    // SAFETY: Library holds an OS module handle, its resolved exports, and owned file handles,
    // and is only accessed while holding the SESSION mutex.
    unsafe impl Send for Library {}

    #[derive(Debug)]
    pub(super) enum LoadError {
        Disabled,
        NotInstalled,
        ConflictDlssg,
        VerificationFailed(String),
        LoadFailed(String),
    }

    impl From<LoadError> for Fail {
        fn from(err: LoadError) -> Self {
            match err {
                LoadError::Disabled => Fail::new(FAIL_DISABLED_ENV, "disabled by NVF_ANR_FG=0"),
                LoadError::NotInstalled => Fail::new(FAIL_VERIFY, "anr folder is not installed beside nvforever.exe"),
                LoadError::ConflictDlssg => Fail::new(
                    FAIL_CONFLICT_DLSSG,
                    "another nvngx_dlssg.dll (DLSS-G) is already loaded in this process; restart with Frame generation set to ANR (Experimental)",
                ),
                LoadError::VerificationFailed(why) => Fail::new(FAIL_VERIFY, why),
                LoadError::LoadFailed(why) => Fail::new(FAIL_LOAD, why),
            }
        }
    }

    pub(super) fn load_from_exe(executable: &Path, allow_runtime: bool) -> Result<Library, LoadError> {
        if !allow_runtime {
            return Err(LoadError::Disabled);
        }
        let started = std::time::Instant::now();
        let bundle = Bundle::open(executable)
            .map_err(|e| LoadError::VerificationFailed(e.to_string()))?
            .ok_or(LoadError::NotInstalled)?;
        info!(
            "anr: verified 30 pinned FG-V.B20 files in {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );

        let dll_name_wide: Vec<u16> = anr::PROVIDER_DLL.encode_utf16().chain([0]).collect();
        // SAFETY: NUL-terminated DLL name; queries process module table only.
        if !unsafe { GetModuleHandleW(dll_name_wide.as_ptr()) }.is_null() {
            return Err(LoadError::ConflictDlssg);
        }

        bundle.check_redirection().map_err(|e| LoadError::VerificationFailed(e.to_string()))?;
        let full_path_wide: Vec<u16> = bundle.dll_path().as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: NUL-terminated verified canonical path; bundle holds the file open read-only.
        let module = unsafe { LoadLibraryExW(full_path_wide.as_ptr(), std::ptr::null_mut(), LOAD_FLAGS) };
        if module.is_null() {
            // SAFETY: reads calling thread's last Win32 error.
            let code = unsafe { GetLastError() };
            return Err(LoadError::LoadFailed(format!("LoadLibraryExW failed with Windows error {code}")));
        }

        if !module_matches_bundle(module, &bundle) {
            // SAFETY: balance LoadLibraryExW reference before returning error.
            unsafe { FreeLibrary(module) };
            return Err(LoadError::VerificationFailed("Windows redirected the pinned ANR provider DLL path".into()));
        }

        let symbol = |name: &CStr| -> Result<unsafe extern "system" fn() -> isize, LoadError> {
            // SAFETY: loaded module and NUL-terminated export name.
            unsafe { GetProcAddress(module, name.as_ptr().cast()) }
                .ok_or_else(|| LoadError::LoadFailed(format!("missing required Vulkan NGX export {}", name.to_string_lossy())))
        };
        let opt_symbol = |name: &CStr| -> Option<unsafe extern "system" fn() -> isize> {
            // SAFETY: loaded module and NUL-terminated export name.
            unsafe { GetProcAddress(module, name.as_ptr().cast()) }
        };

        let resolved = (|| {
            let init_ext2 = symbol(c"NVSDK_NGX_VULKAN_Init_Ext2")?;
            let create_feature1 = symbol(c"NVSDK_NGX_VULKAN_CreateFeature1")?;
            let evaluate_feature = symbol(c"NVSDK_NGX_VULKAN_EvaluateFeature")?;
            let release_feature = symbol(c"NVSDK_NGX_VULKAN_ReleaseFeature")?;
            let shutdown1 = opt_symbol(c"NVSDK_NGX_VULKAN_Shutdown1");
            let populate = opt_symbol(c"NVSDK_NGX_VULKAN_PopulateParameters_Impl");
            Ok::<_, LoadError>((init_ext2, shutdown1, populate, create_feature1, evaluate_feature, release_feature))
        })();

        let (init_ext2, shutdown1, populate, create_feature1, evaluate_feature, release_feature) = match resolved {
            Ok(fns) => fns,
            Err(err) => {
                // SAFETY: balance LoadLibraryExW reference; no function was invoked.
                unsafe { FreeLibrary(module) };
                return Err(err);
            }
        };

        info!(
            "anr: loaded verified {} provider ({}, SHA-256 {})",
            anr::RELEASE_VERSION,
            anr::PROVIDER_DLL,
            anr::PROVIDER_SHA256
        );

        // SAFETY: function pointer signatures match NVSDK_NGX_VULKAN_* exports documented in
        // NVIDIA/DLSS nvsdk_ngx_vk.h and apex-compute/ANR record/capture/capture.cpp.
        unsafe {
            Ok(Library {
                module,
                init_ext2: std::mem::transmute::<unsafe extern "system" fn() -> isize, VkInitExt2Fn>(init_ext2),
                shutdown1: shutdown1.map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, VkShutdown1Fn>(f)),
                populate: populate.map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, VkPopulateFn>(f)),
                create_feature1: std::mem::transmute::<unsafe extern "system" fn() -> isize, VkCreateFeature1Fn>(create_feature1),
                evaluate_feature: std::mem::transmute::<unsafe extern "system" fn() -> isize, VkEvaluateFeatureFn>(evaluate_feature),
                release_feature: std::mem::transmute::<unsafe extern "system" fn() -> isize, VkReleaseFeatureFn>(release_feature),
                bundle,
            })
        }
    }

    fn module_matches_bundle(module: HMODULE, bundle: &Bundle) -> bool {
        let mut buf = vec![0u16; 32_768];
        // SAFETY: loaded module handle and writable buffer of `buf.len()` UTF-16 code units.
        let len = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
        len != 0 && len < buf.len() && bundle.matches_dll(Path::new(&OsString::from_wide(&buf[..len]))).unwrap_or(false)
    }

    fn loader_gipa() -> Option<*const c_void> {
        let name: Vec<u16> = "vulkan-1.dll".encode_utf16().chain([0]).collect();
        // SAFETY: searches System32 for the Vulkan loader DLL and looks up vkGetInstanceProcAddr.
        let module = unsafe {
            let existing = GetModuleHandleW(name.as_ptr());
            if !existing.is_null() {
                existing
            } else {
                LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32)
            }
        };
        if module.is_null() {
            return None;
        }
        // SAFETY: valid loaded vulkan-1.dll handle and NUL-terminated symbol name.
        unsafe { GetProcAddress(module, c"vkGetInstanceProcAddr".as_ptr().cast()) }.map(|f| f as *const c_void)
    }

    // -------------------------------------------------------------------------
    // Session state (Vulkan device lifetime + active NGX feature handle)
    // -------------------------------------------------------------------------

    struct Held {
        queue: wgpu::Queue,
        device: wgpu::Device,
        adapter: wgpu::Adapter,
        instance: wgpu::Instance,
    }

    struct Session {
        lib: Library,
        params: Box<ParameterMap>,
        raw_device: ash::Device,
        vk_device: vk::Device,
        feature: Option<Feature>,
        held: Held,
    }

    struct Feature {
        handle: *mut c_void,
        render_size: UVec2,
        output_size: UVec2,
        format: vk::Format,
    }

    // SAFETY: Session is strictly serialized behind SESSION Mutex.
    unsafe impl Send for Session {}

    static SESSION: Mutex<Option<Session>> = Mutex::new(None);

    pub(super) fn has_session() -> bool {
        SESSION.lock().unwrap_or_else(PoisonError::into_inner).is_some()
    }

    pub(super) struct EvalInputs<'a> {
        pub(super) hudless: &'a wgpu::Texture,
        pub(super) depth: &'a wgpu::Texture,
        pub(super) motion: &'a wgpu::Texture,
        pub(super) output: &'a wgpu::Texture,
        pub(super) disable_buf: &'a wgpu::Buffer,
        pub(super) render_size: UVec2,
        pub(super) output_size: UVec2,
        pub(super) jitter_offset: Vec2,
        pub(super) camera_near: f32,
        pub(super) camera_fov_y: f32,
        pub(super) reset: bool,
        pub(super) frame_id: u64,
    }

    fn ensure_session<'a>(
        slot: &'a mut Option<Session>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        adapter: &wgpu::Adapter,
        instance: &wgpu::Instance,
    ) -> Result<&'a mut Session, Fail> {
        if slot.is_some() {
            return Ok(slot.as_mut().unwrap());
        }
        let exe = std::env::current_exe().map_err(|e| Fail::new(FAIL_VERIFY, e.to_string()))?;
        let lib = load_from_exe(&exe, super::allowed()).map_err(Fail::from)?;

        // SAFETY: read-only access to wgpu-hal Vulkan handles while device/adapter/instance are live.
        let (vk_instance, vk_physical, raw_device, gdpa) = unsafe {
            let hal_adapter = adapter
                .as_hal::<wgpu::hal::api::Vulkan>()
                .ok_or_else(|| Fail::new(FAIL_INIT, "render adapter is not Vulkan"))?;
            let hal_device = device
                .as_hal::<wgpu::hal::api::Vulkan>()
                .ok_or_else(|| Fail::new(FAIL_INIT, "render device is not Vulkan"))?;
            let raw_inst = hal_adapter.shared_instance().raw_instance();
            let vk_inst = raw_inst.handle();
            let vk_phys = hal_adapter.raw_physical_device();
            let raw_dev = hal_device.raw_device().clone();
            let gdpa = raw_inst.fp_v1_0().get_device_proc_addr as *const c_void;
            (vk_inst, vk_phys, raw_dev, gdpa)
        };
        let vk_device = raw_device.handle();
        let gipa = loader_gipa().unwrap_or(std::ptr::null());
        let data_path: Vec<u16> = lib.bundle.folder_path().as_os_str().encode_wide().chain([0]).collect();

        // SAFETY: valid Vulkan handles, NUL-terminated UTF-16 path, standard NGX API version.
        let init_res = NgxResult(unsafe { (lib.init_ext2)(1, data_path.as_ptr(), vk_instance, vk_physical, vk_device, gipa, gdpa, NGX_VERSION_API, std::ptr::null()) });
        if !init_res.is_ok() {
            return Err(Fail::new(FAIL_INIT, format!("NVSDK_NGX_VULKAN_Init_Ext2 failed with {}", init_res.hex())));
        }

        let mut params = ParameterMap::new();
        if let Some(populate) = lib.populate {
            // SAFETY: valid ParameterMap implementing NVSDK_NGX_Parameter MSVC x64 vtable.
            let pop_res = NgxResult(unsafe { populate(params.as_ngx_ptr()) });
            let avail = params.get_i32("FrameGeneration.Available");
            let max_gen = params.get_u32("DLSSG.MultiFrameCountMax");
            info!(
                "anr: Vulkan NGX initialized (Init_Ext2={}, Populate={}, FrameGeneration.Available={:?}, MultiFrameCountMax={:?})",
                init_res.hex(),
                pop_res.hex(),
                avail,
                max_gen
            );
            if avail == Some(0) {
                if let Some(shutdown1) = lib.shutdown1 {
                    // SAFETY: balances successful Init_Ext2 on failure.
                    unsafe { shutdown1(vk_device) };
                }
                drop(lib);
                let dll_name_wide: Vec<u16> = anr::PROVIDER_DLL.encode_utf16().chain([0]).collect();
                // SAFETY: NUL-terminated DLL name; queries process module table only.
                if !unsafe { GetModuleHandleW(dll_name_wide.as_ptr()) }.is_null() {
                    std::mem::forget(Held {
                        queue: queue.clone(),
                        device: device.clone(),
                        adapter: adapter.clone(),
                        instance: instance.clone(),
                    });
                }
                return Err(Fail::new(FAIL_INIT, "ANR reported FrameGeneration.Available = 0 on this GPU/driver"));
            }
        } else {
            info!("anr: Vulkan NGX initialized (Init_Ext2={})", init_res.hex());
        }

        *slot = Some(Session {
            lib,
            params,
            raw_device,
            vk_device,
            feature: None,
            held: Held { queue: queue.clone(), device: device.clone(), adapter: adapter.clone(), instance: instance.clone() },
        });
        Ok(slot.as_mut().unwrap())
    }

    fn vk_format_of(format: wgpu::TextureFormat) -> Option<vk::Format> {
        match format {
            wgpu::TextureFormat::Rgba16Float => Some(vk::Format::R16G16B16A16_SFLOAT),
            wgpu::TextureFormat::Rgba8Unorm => Some(vk::Format::R8G8B8A8_UNORM),
            wgpu::TextureFormat::Rg16Float => Some(vk::Format::R16G16_SFLOAT),
            wgpu::TextureFormat::Depth32Float => Some(vk::Format::D32_SFLOAT),
            wgpu::TextureFormat::R32Float => Some(vk::Format::R32_SFLOAT),
            _ => None,
        }
    }

    fn raw_image(texture: &wgpu::Texture) -> Option<vk::Image> {
        // SAFETY: reads the raw VkImage handle; the texture stays alive across GPU submission.
        unsafe { texture.as_hal::<wgpu::hal::api::Vulkan>() }.map(|t| unsafe { t.raw_handle() })
    }

    fn raw_image_view(view: &wgpu::TextureView) -> Option<vk::ImageView> {
        // SAFETY: reads the raw VkImageView handle; the view stays alive across GPU submission.
        unsafe { view.as_hal::<wgpu::hal::api::Vulkan>() }.map(|v| unsafe { v.raw_handle() })
    }

    fn raw_buffer(buffer: &wgpu::Buffer) -> Option<vk::Buffer> {
        // SAFETY: reads the raw VkBuffer handle; the buffer stays alive across GPU submission.
        unsafe { buffer.as_hal::<wgpu::hal::api::Vulkan>() }.map(|b| unsafe { b.raw_handle() })
    }

    fn image_barrier(
        image: vk::Image,
        aspect_mask: vk::ImageAspectFlags,
        old_layout: vk::ImageLayout,
        new_layout: vk::ImageLayout,
    ) -> vk::ImageMemoryBarrier<'static> {
        vk::ImageMemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
            .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
            .old_layout(old_layout)
            .new_layout(new_layout)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            })
    }

    pub(super) fn evaluate_frame(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        adapter: &wgpu::Adapter,
        instance: &wgpu::Instance,
        ctx: &mut RenderContext,
        inputs: EvalInputs<'_>,
    ) -> Result<(), Fail> {
        let mut guard = SESSION.lock().unwrap_or_else(PoisonError::into_inner);
        let session = ensure_session(&mut guard, device, queue, adapter, instance)?;

        let out_fmt = vk_format_of(inputs.output.format()).ok_or_else(|| Fail::new(FAIL_EVALUATE, "unsupported ANR output format"))?;
        let hudless_fmt = vk_format_of(inputs.hudless.format()).ok_or_else(|| Fail::new(FAIL_EVALUATE, "unsupported ANR hudless format"))?;
        let depth_fmt = vk_format_of(inputs.depth.format()).ok_or_else(|| Fail::new(FAIL_EVALUATE, "unsupported ANR depth format"))?;
        let motion_fmt = vk_format_of(inputs.motion.format()).ok_or_else(|| Fail::new(FAIL_EVALUATE, "unsupported ANR motion format"))?;

        let hudless_view = inputs.hudless.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = inputs.depth.create_view(&wgpu::TextureViewDescriptor::default());
        let motion_view = inputs.motion.create_view(&wgpu::TextureViewDescriptor::default());
        let output_view = inputs.output.create_view(&wgpu::TextureViewDescriptor::default());

        // Mark `output` initialized in wgpu-core's memory-init tracker before raw Vulkan writes
        // (matching `dlss/evaluate.rs`), otherwise wgpu inserts a lazy clear after ANR evaluates.
        // Then transition inputs/output on Bevy's encoder into known wgpu states.
        {
            let encoder = ctx.command_encoder();
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("anr_output_clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &output_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let to = |texture, state| wgpu::TextureTransition { texture, selector: None, state };
            encoder.transition_resources(
                std::iter::empty(),
                [
                    to(inputs.hudless, wgpu::TextureUses::RESOURCE),
                    to(inputs.depth, wgpu::TextureUses::RESOURCE),
                    to(inputs.motion, wgpu::TextureUses::RESOURCE),
                    to(inputs.output, wgpu::TextureUses::STORAGE_READ_WRITE),
                ]
                .into_iter(),
            );
        }

        let (Some(hudless_img), Some(hudless_iv)) = (raw_image(inputs.hudless), raw_image_view(&hudless_view)) else {
            return Err(Fail::new(FAIL_EVALUATE, "hudless texture is not a Vulkan image"));
        };
        let (Some(depth_img), Some(depth_iv)) = (raw_image(inputs.depth), raw_image_view(&depth_view)) else {
            return Err(Fail::new(FAIL_EVALUATE, "depth texture is not a Vulkan image"));
        };
        let (Some(motion_img), Some(motion_iv)) = (raw_image(inputs.motion), raw_image_view(&motion_view)) else {
            return Err(Fail::new(FAIL_EVALUATE, "motion texture is not a Vulkan image"));
        };
        let (Some(output_img), Some(output_iv)) = (raw_image(inputs.output), raw_image_view(&output_view)) else {
            return Err(Fail::new(FAIL_EVALUATE, "output texture is not a Vulkan image"));
        };
        let Some(disable_vk_buf) = raw_buffer(inputs.disable_buf) else {
            return Err(Fail::new(FAIL_EVALUATE, "disable buffer is not a Vulkan buffer"));
        };

        let mut backbuffer_res = ResourceVk::image(hudless_img, hudless_iv, hudless_fmt, inputs.output_size.x, inputs.output_size.y, vk::ImageAspectFlags::COLOR, false);
        let mut depth_res = ResourceVk::image(depth_img, depth_iv, depth_fmt, inputs.render_size.x, inputs.render_size.y, vk::ImageAspectFlags::DEPTH, false);
        let mut motion_res = ResourceVk::image(motion_img, motion_iv, motion_fmt, inputs.render_size.x, inputs.render_size.y, vk::ImageAspectFlags::COLOR, false);
        let mut output_res = ResourceVk::image(output_img, output_iv, out_fmt, inputs.output_size.x, inputs.output_size.y, vk::ImageAspectFlags::COLOR, true);
        let mut disable_res = ResourceVk::buffer(disable_vk_buf, inputs.disable_buf.size() as u32, true);

        let need_recreate = session.feature.as_ref().is_none_or(|f| {
            f.render_size != inputs.render_size || f.output_size != inputs.output_size || f.format != out_fmt
        });
        if need_recreate {
            if let Some(old) = session.feature.take() {
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
                // SAFETY: GPU drained; old handle belongs to this session.
                unsafe { (session.lib.release_feature)(old.handle) };
            }
        }

        let mut anr_encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("anr_fg_evaluate") });
        let raw_device = &session.raw_device;
        let vk_device = session.vk_device;
        let create_fn = session.lib.create_feature1;
        let eval_fn = session.lib.evaluate_feature;
        let params = &mut session.params;

        // SAFETY: dedicated encoder with raw Vulkan commands only; all ResourceVk structs live
        // through the synchronous CreateFeature1 / EvaluateFeature calls.
        let outcome: Result<(), Fail> = unsafe {
            anr_encoder
                .as_hal_mut::<wgpu::hal::api::Vulkan, _, _>(|hal| {
                    let Some(hal) = hal else {
                        return Err(Fail::new(FAIL_EVALUATE, "ANR command encoder is not Vulkan"));
                    };
                    let cb = hal.raw_handle();

                    // 1. Lazily create the NGX FrameGeneration feature on this command buffer.
                    if session.feature.is_none() {
                        params.clear();
                        params.set_u32("CreationNodeMask", 1);
                        params.set_u32("VisibilityNodeMask", 1);
                        params.set_u32("Width", inputs.output_size.x);
                        params.set_u32("Height", inputs.output_size.y);
                        params.set_u32("DLSSG.Width", inputs.output_size.x);
                        params.set_u32("DLSSG.Height", inputs.output_size.y);
                        params.set_u32("DLSSG.BackbufferFormat", out_fmt.as_raw() as u32);
                        params.set_u32("DLSSG.InternalWidth", inputs.render_size.x);
                        params.set_u32("DLSSG.InternalHeight", inputs.render_size.y);
                        params.set_u32("DLSSG.DynamicResolution", 0);
                        params.set_u32("DLSSG.ColorBuffersHDR", u32::from(out_fmt == vk::Format::R16G16B16A16_SFLOAT));
                        let mut handle: *mut c_void = std::ptr::null_mut();
                        let res = NgxResult(create_fn(vk_device, cb, NGX_FEATURE_FRAME_GENERATION, params.as_ngx_ptr(), &mut handle));
                        if !res.is_ok() || handle.is_null() {
                            return Err(Fail::new(
                                FAIL_INIT,
                                format!("NVSDK_NGX_VULKAN_CreateFeature1(FrameGeneration) failed with {}", res.hex()),
                            ));
                        }
                        info!(
                            "anr: created Vulkan FrameGeneration feature ({}x{}, format={:?})",
                            inputs.output_size.x, inputs.output_size.y, out_fmt
                        );
                        session.feature = Some(Feature {
                            handle,
                            render_size: inputs.render_size,
                            output_size: inputs.output_size,
                            format: out_fmt,
                        });
                    }
                    let handle = session.feature.as_ref().unwrap().handle;

                    // 2. Transition depth and motion into TRANSFER_DST_OPTIMAL as expected by
                    //    Vulkan NGX DLSS-G hosts (apex-compute/ANR record/capture/capture.cpp).
                    let mem_barrier = [vk::MemoryBarrier::default()
                        .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
                        .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)];
                    let pre_barriers = [
                        image_barrier(depth_img, vk::ImageAspectFlags::DEPTH, vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL, vk::ImageLayout::TRANSFER_DST_OPTIMAL),
                        image_barrier(motion_img, vk::ImageAspectFlags::COLOR, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::ImageLayout::TRANSFER_DST_OPTIMAL),
                    ];
                    raw_device.cmd_pipeline_barrier(
                        cb,
                        vk::PipelineStageFlags::ALL_COMMANDS,
                        vk::PipelineStageFlags::ALL_COMMANDS,
                        vk::DependencyFlags::empty(),
                        &mem_barrier,
                        &[],
                        &pre_barriers,
                    );

                    // 3. Populate per-frame NGX parameters and evaluate 1 generated frame (2x).
                    params.clear();
                    params.set_u32("Width", inputs.output_size.x);
                    params.set_u32("Height", inputs.output_size.y);
                    params.set_u32("DLSSG.Width", inputs.output_size.x);
                    params.set_u32("DLSSG.Height", inputs.output_size.y);
                    params.set_u32("DLSSG.BackbufferFormat", out_fmt.as_raw() as u32);
                    params.set_u32("DLSSG.InternalWidth", inputs.render_size.x);
                    params.set_u32("DLSSG.InternalHeight", inputs.render_size.y);
                    params.set_u32("DLSSG.DynamicResolution", 0);
                    params.set_u32("DLSSG.ColorBuffersHDR", u32::from(out_fmt == vk::Format::R16G16B16A16_SFLOAT));
                    params.set_u32("DLSSG.DepthInverted", 1);
                    params.set_u32("DLSSG.CameraMotionIncluded", 1);
                    params.set_u32("DLSSG.Reset", u32::from(inputs.reset));
                    params.set_u32("DLSSG.MultiFrameCount", 1);
                    params.set_u32("DLSSG.MultiFrameIndex", 1);
                    params.set_u64("DLSSG.BackbufferFrameID", inputs.frame_id);
                    params.set_f32("DLSSG.JitterOffsetX", inputs.jitter_offset.x);
                    params.set_f32("DLSSG.JitterOffsetY", inputs.jitter_offset.y);
                    params.set_f32("DLSSG.MvecScaleX", -1.0);
                    params.set_f32("DLSSG.MvecScaleY", -1.0);
                    params.set_f32("DLSSG.CameraNear", inputs.camera_near);
                    params.set_f32("DLSSG.CameraFar", 10_000.0);
                    params.set_f32("DLSSG.CameraFOV", inputs.camera_fov_y);
                    params.set_f32("DLSSG.CameraAspectRatio", inputs.output_size.x as f32 / inputs.output_size.y.max(1) as f32);
                    params.set_ptr("DLSSG.Backbuffer", std::ptr::from_mut(&mut backbuffer_res).cast());
                    params.set_ptr("DLSSG.HUDLess", std::ptr::null_mut());
                    params.set_ptr("DLSSG.UI", std::ptr::null_mut());
                    params.set_ptr("DLSSG.UIAlpha", std::ptr::null_mut());
                    params.set_ptr("DLSSG.Depth", std::ptr::from_mut(&mut depth_res).cast());
                    params.set_ptr("DLSSG.MVecs", std::ptr::from_mut(&mut motion_res).cast());
                    params.set_ptr("DLSSG.OutputInterpolated", std::ptr::from_mut(&mut output_res).cast());
                    params.set_ptr("DLSSG.OutputReal", std::ptr::null_mut());
                    params.set_ptr("DLSSG.OutputDisableInterpolation", std::ptr::from_mut(&mut disable_res).cast());

                    let eval_res = NgxResult(eval_fn(cb, handle, params.as_ngx_ptr(), std::ptr::null()));

                    // 4. Restore depth and motion back to wgpu's tracked layouts.
                    let post_barriers = [
                        image_barrier(depth_img, vk::ImageAspectFlags::DEPTH, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL),
                        image_barrier(motion_img, vk::ImageAspectFlags::COLOR, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                    ];
                    raw_device.cmd_pipeline_barrier(
                        cb,
                        vk::PipelineStageFlags::ALL_COMMANDS,
                        vk::PipelineStageFlags::ALL_COMMANDS,
                        vk::DependencyFlags::empty(),
                        &mem_barrier,
                        &[],
                        &post_barriers,
                    );

                    if !eval_res.is_ok() {
                        return Err(Fail::new(FAIL_EVALUATE, format!("NVSDK_NGX_VULKAN_EvaluateFeature failed with {}", eval_res.hex())));
                    }
                    Ok(())
                })
        };

        // Always finish and submit the encoder so any barriers recorded before a failure complete cleanly,
        // keeping referenced views/textures alive until the GPU finishes executing this command buffer.
        let cmd_buf = anr_encoder.finish();
        let kept = (
            inputs.hudless.clone(),
            inputs.depth.clone(),
            inputs.motion.clone(),
            inputs.output.clone(),
            inputs.disable_buf.clone(),
            hudless_view,
            depth_view,
            motion_view,
            output_view,
        );
        cmd_buf.on_submitted_work_done(move || drop(kept));
        ctx.add_command_buffer(cmd_buf);

        outcome
    }

    pub(super) fn shutdown() {
        let Some(mut session) = SESSION.lock().unwrap_or_else(PoisonError::into_inner).take() else {
            return;
        };
        let _ = session.held.device.poll(wgpu::PollType::wait_indefinitely());
        // SAFETY: render thread has stopped and GPU is drained; queue/device/adapter/instance
        // are kept alive by `session.held`.
        unsafe {
            let _ = session.raw_device.device_wait_idle();
            if let Some(feature) = session.feature.take() {
                let res = NgxResult((session.lib.release_feature)(feature.handle));
                info!("anr: shutdown NVSDK_NGX_VULKAN_ReleaseFeature: {}", res.hex());
            }
            if let Some(shutdown1) = session.lib.shutdown1 {
                let res = NgxResult(shutdown1(session.vk_device));
                info!("anr: shutdown NVSDK_NGX_VULKAN_Shutdown1: {}", res.hex());
            }
            let _ = session.raw_device.device_wait_idle();
        }
        // Unload `nvngx_dlssg.dll` while the Vulkan device and instance are still alive.
        let Session { lib, params, raw_device: _, vk_device: _, feature: _, held } = session;
        drop(lib);
        drop(params);

        // Check whether `nvngx_dlssg.dll` actually unloaded or pinned itself in the process.
        // If it stayed resident, its C++ static destructors (including its NRI Vulkan wrapper)
        // will still run during `ExitProcess` (`LdrShutdownProcess`) before `nvoglv64.dll`
        // detaches; destroying `VkDevice` beforehand causes a use-after-free in `nvoglv64.dll`.
        let dll_name_wide: Vec<u16> = anr::PROVIDER_DLL.encode_utf16().chain([0]).collect();
        // SAFETY: NUL-terminated DLL name; queries process module table only.
        let still_loaded = !unsafe { GetModuleHandleW(dll_name_wide.as_ptr()) }.is_null();
        if still_loaded {
            info!("anr: shutdown complete (provider remains resident until process exit; keeping Vulkan device handles alive for DLL_PROCESS_DETACH)");
            std::mem::forget(held);
        } else {
            let Held { queue, device, adapter, instance } = held;
            drop(queue);
            drop(device);
            drop(adapter);
            drop(instance);
            info!("anr: shutdown complete (provider unloaded before Vulkan device teardown)");
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::ffi::CString;
        use std::fs;

        #[test]
        fn ngx_result_classifies_success_and_failure() {
            assert!(NgxResult(NGX_RESULT_SUCCESS).is_ok());
            assert!(!NgxResult(NGX_RESULT_FAIL).is_ok());
            assert!(!NgxResult(NGX_RESULT_FAIL | 1).is_ok());
            assert_eq!(NgxResult(NGX_RESULT_FAIL | 5).hex(), "0xbad00005");
        }

        #[test]
        fn parameter_map_vtable_roundtrips_numbers_pointers_and_reset() {
            let mut map = ParameterMap::new();
            let raw = std::ptr::from_mut(&mut *map);
            let vt = map.vtable;
            let k_u32 = CString::new("DLSSG.Width").unwrap();
            let k_i32 = CString::new("FrameGeneration.Available").unwrap();
            let k_f32 = CString::new("DLSSG.CameraFOV").unwrap();
            let k_u64 = CString::new("DLSSG.BackbufferFrameID").unwrap();
            let k_ptr = CString::new("DLSSG.Backbuffer").unwrap();
            let k_missing = CString::new("Does.Not.Exist").unwrap();
            let mut dummy: u32 = 42;
            let dummy_ptr = std::ptr::from_mut(&mut dummy).cast::<c_void>();

            unsafe {
                (vt.set_u32)(raw, k_u32.as_ptr(), 1920);
                (vt.set_i32)(raw, k_i32.as_ptr(), 1);
                (vt.set_f32)(raw, k_f32.as_ptr(), 1.25);
                (vt.set_u64)(raw, k_u64.as_ptr(), (1u64 << 55) + 99);
                (vt.set_ptr)(raw, k_ptr.as_ptr(), dummy_ptr);

                let mut out_u32 = 0u32;
                let mut out_i32 = 0i32;
                let mut out_f32 = 0f32;
                let mut out_u64 = 0u64;
                let mut out_ptr = std::ptr::null_mut();
                assert_eq!((vt.get_u32)(raw, k_u32.as_ptr(), &mut out_u32), NGX_RESULT_SUCCESS);
                assert_eq!(out_u32, 1920);
                assert_eq!((vt.get_i32)(raw, k_i32.as_ptr(), &mut out_i32), NGX_RESULT_SUCCESS);
                assert_eq!(out_i32, 1);
                assert_eq!((vt.get_f32)(raw, k_f32.as_ptr(), &mut out_f32), NGX_RESULT_SUCCESS);
                assert!((out_f32 - 1.25).abs() < 1e-6);
                assert_eq!((vt.get_u64)(raw, k_u64.as_ptr(), &mut out_u64), NGX_RESULT_SUCCESS);
                assert_eq!(out_u64, (1u64 << 55) + 99);
                assert_eq!((vt.get_ptr)(raw, k_ptr.as_ptr(), &mut out_ptr), NGX_RESULT_SUCCESS);
                assert_eq!(out_ptr, dummy_ptr);

                // Missing key & null output fail cleanly.
                assert_eq!((vt.get_u32)(raw, k_missing.as_ptr(), &mut out_u32), NGX_RESULT_FAIL);
                assert_eq!((vt.get_u32)(raw, std::ptr::null(), &mut out_u32), NGX_RESULT_FAIL);
                assert_eq!((vt.get_u32)(raw, k_u32.as_ptr(), std::ptr::null_mut()), NGX_RESULT_FAIL);

                (vt.reset)(raw);
                assert_eq!((vt.get_u32)(raw, k_u32.as_ptr(), &mut out_u32), NGX_RESULT_FAIL);
            }
        }

        #[test]
        fn loader_gates_on_config_absent_files_tampering_and_dot_local() {
            let root = std::env::temp_dir().join(format!("nvf-anr-loader-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            let exe = root.join("nvforever.exe");
            fs::write(&exe, b"stub").unwrap();

            // Disabled by config -> Disabled without touching disk.
            assert!(matches!(load_from_exe(&exe, false), Err(LoadError::Disabled)));

            // Absent anr/ folder -> NotInstalled cleanly.
            assert!(matches!(load_from_exe(&exe, true), Err(LoadError::NotInstalled)));

            // Tampered / incomplete anr/ folder -> VerificationFailed without loading any DLL.
            let anr_dir = root.join(anr::FOLDER_NAME);
            fs::create_dir_all(&anr_dir).unwrap();
            fs::write(anr_dir.join(anr::PROVIDER_DLL), b"not-a-valid-anr-dll").unwrap();
            assert!(matches!(load_from_exe(&exe, true), Err(LoadError::VerificationFailed(_))));

            // <exe>.local redirection marker -> VerificationFailed mentioning redirection.
            fs::write(root.join("nvforever.exe.local"), b"").unwrap();
            let err = load_from_exe(&exe, true).err().unwrap();
            assert!(matches!(err, LoadError::VerificationFailed(why) if why.contains("redirection")));

            let _ = fs::remove_dir_all(&root);
        }
    }
}
