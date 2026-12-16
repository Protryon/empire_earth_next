//! GX's objects behind one lock: the display, its devices and vertex buffers by typed id, the surfaces by
//! [`SurfaceId`], the display settings, the test present hook and its read-back. `dx7::gx` and ee_game call these
//! safe functions; the graphics system that owns them is [`crate::renderer::system`].
//! Compiled out of `cargo test` (it imports the platform layer, absent from a test binary).

use crate::dx7::screen::CaptureState;
use std::ffi::c_void;
use std::num::NonZeroUsize;
use std::sync::{Arc, OnceLock};

use parking_lot::ReentrantMutexGuard;

use crate::gx::abi::*;
use crate::gx::device::{self, Device, VertexBuffer};
use crate::gx::directdraw::{self, DirectDraw};
use crate::gx::gpu::WgpuBackend;
use crate::gx::gx::*;
use crate::gx::modes;
use crate::gx::plat::RealPlatform;
use crate::gx::surface::SurfaceId;
use crate::renderer::system::{self, System};

pub use crate::gx::gx::{PresentHook, PresentedFrame};
// The graphics system's entry points, here until their callers import them from `renderer::system`.
pub use crate::renderer::system::{
    draw_into_frame, draw_overlay, log_line, with_active_renderer, with_initialized_renderer, with_renderer,
};

pub(crate) type GxCore = Gx<WgpuBackend, RealPlatform>;

macro_rules! slot_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct $name(NonZeroUsize);

        impl $name {
            fn index(self) -> usize {
                self.0.get() - 1
            }

            fn of_index(index: usize) -> Self {
                $name(NonZeroUsize::MIN.saturating_add(index))
            }

            /// The id as a number, for the DX7 layer's untyped object slots (`dx7::api::H`).
            pub fn get(self) -> usize {
                self.0.get()
            }

            /// The id a number from [`Self::get`] names; `None` for 0.
            pub fn new(raw: usize) -> Option<Self> {
                NonZeroUsize::new(raw).map($name)
            }
        }
    };
}

slot_id!(
    /// A display object (`GXDirectDraw`).
    DirectDrawId
);
slot_id!(
    /// A 3D device (`GXDevice`).
    DeviceId
);
slot_id!(
    /// A vertex buffer (`GXVertexBuffer`).
    VertexBufferId
);

/// A table of reference-counted objects; a freed slot is reused.
pub(crate) struct Slots<T>(Vec<Option<T>>);

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots(Vec::new())
    }
}

impl<T> Slots<T> {
    fn insert(&mut self, value: T) -> usize {
        if let Some(index) = self.0.iter().position(Option::is_none) {
            self.0[index] = Some(value);
            index
        } else {
            self.0.push(Some(value));
            self.0.len() - 1
        }
    }

    fn get(&self, index: usize) -> &T {
        self.0.get(index).and_then(Option::as_ref).expect("a live GX object")
    }

    fn get_mut(&mut self, index: usize) -> &mut T {
        self.0.get_mut(index).and_then(Option::as_mut).expect("a live GX object")
    }

    fn remove(&mut self, index: usize) {
        self.0[index] = None;
    }

    fn any(&self) -> bool {
        self.0.iter().any(Option::is_some)
    }
}

/// GX's state: the core over wgpu and its object tables.
pub(crate) struct Display {
    pub(crate) gx: GxCore,
    displays: Slots<DirectDraw>,
    devices: Slots<Device>,
    buffers: Slots<VertexBuffer>,
    /// the screens' capture count (`DX7Screen`'s `sScreensCaptured`, `sFirstCaptureWasAttachedToDesktop`)
    capture: CaptureState,
}

impl Display {
    pub(crate) fn new() -> Display {
        Display {
            gx: Gx::with_settings(WgpuBackend::default(), RealPlatform, settings().clone()),
            displays: Slots::default(),
            devices: Slots::default(),
            buffers: Slots::default(),
            capture: CaptureState::default(),
        }
    }

    /// Whether a display object is live (the game has a graphics device).
    pub(crate) fn active(&self) -> bool {
        self.displays.any()
    }
}

static SETTINGS: OnceLock<Arc<DisplaySettings>> = OnceLock::new();

/// The display settings (render scale, frame limit, filtering, brightness). The game's settings code sets them
/// without GX's lock.
pub fn settings() -> &'static Arc<DisplaySettings> {
    SETTINGS.get_or_init(Arc::default)
}

fn with<R>(f: impl FnOnce(&mut Display) -> R) -> R {
    let guard = system::lock();
    let mut display = guard.display.borrow_mut();
    f(&mut display)
}

fn with_gx<R>(f: impl FnOnce(&mut GxCore) -> R) -> R {
    with(|display| f(&mut display.gx))
}

/// Runs a present left for this layer (the system's presenter).
fn run_present(guard: &ReentrantMutexGuard<'static, System>, outcome: Outcome) -> GxResult {
    if let Some(request) = outcome.present {
        system::present(guard, &request);
    }
    outcome.result
}

/// The screens' capture count.
pub fn capture_state() -> CaptureState {
    with(|display| display.capture)
}

pub fn set_capture_state(state: CaptureState) {
    with(|display| display.capture = state);
}

/// The window size the game plays at for a render percentage (windowed: 4/5 of the display).
pub fn game_size(percent: u32, windowed: bool) -> (u32, u32) {
    modes::game_size(&RealPlatform.display_info(), percent, windowed) // no lock: as the C++
}

// ---- the display object

pub fn dd_create() -> Result<DirectDrawId, GxResult> {
    with(|display| {
        if !display.gx.start() {
            return Err(GXERR_GENERIC);
        }
        let info = display.gx.plat.display_info();
        Ok(DirectDrawId::of_index(display.displays.insert(DirectDraw::new(&info))))
    })
}

pub fn dd_add_ref(dd: DirectDrawId) -> u32 {
    with(|display| {
        let object = display.displays.get_mut(dd.index());
        object.references += 1;
        object.references
    })
}

pub fn dd_release(dd: DirectDrawId) -> u32 {
    with(|display| {
        let object = display.displays.get_mut(dd.index());
        object.references -= 1;
        let count = object.references;
        if count == 0 {
            display.displays.remove(dd.index());
        }
        count
    })
}

pub fn dd_query_interface(dd: DirectDrawId, iid: u32) -> Result<DirectDrawId, GxResult> {
    if iid != GXIID_DIRECT3D7 {
        return Err(GXERR_UNSUPPORTED);
    }
    dd_add_ref(dd);
    Ok(dd)
}

pub fn dd_get_caps() -> GxCaps {
    GxCaps {
        dwSize: std::mem::size_of::<GxCaps>() as u32,
        dwCaps: GXCAPS_3D,
        dwFXCaps: GXFXCAPS_BLTARITHSTRETCHY
            | GXFXCAPS_BLTSHRINKX
            | GXFXCAPS_BLTSHRINKY
            | GXFXCAPS_BLTSTRETCHX
            | GXFXCAPS_BLTSTRETCHY,
    }
}

pub fn dd_enum_display_modes(mut f: impl FnMut(&GxSurfaceDesc)) {
    let info = RealPlatform.display_info(); // no lock: as the C++
    let sizes = modes::display_mode_sizes(&info);
    for bits in [16, 32] {
        for &(w, h) in &sizes {
            f(&directdraw::mode_description(w, h, bits));
        }
    }
}

pub fn dd_get_display_mode(dd: DirectDrawId) -> GxSurfaceDesc {
    with(|display| display.displays.get(dd.index()).display_mode())
}

/// No mode switch: the game renders at this size and the frame is scaled to the window.
pub fn dd_set_display_mode(dd: DirectDrawId, width: u32, height: u32, bits: u32) {
    with(|display| {
        let object = display.displays.get_mut(dd.index());
        object.mode_width = width;
        object.mode_height = height;
        object.mode_bits = bits;
    })
}

pub fn dd_set_cooperative_level(dd: DirectDrawId, window: *mut c_void, flags: u32) {
    with(|display| {
        let object = display.displays.get_mut(dd.index());
        object.window = window;
        object.cooperative_flags = flags;
    })
}

pub fn dd_create_surface(dd: DirectDrawId, desc: &GxSurfaceDesc) -> Result<SurfaceId, GxResult> {
    with(|display| directdraw::create_surface(&mut display.gx, display.displays.get(dd.index()), desc))
}

/// `(total, free)` video memory, as the original reported it.
pub fn dd_get_available_vid_mem() -> (u32, u32) {
    (512 << 20, 448 << 20)
}

/// The adapter's description, vendor and device ids.
pub fn dd_get_device_identifier() -> (String, u32, u32) {
    with_gx(|gx| (format!("wgpu {}", gx.adapter.name), gx.adapter.vendor_id, gx.adapter.device_id))
}

pub fn device_caps() -> GxDeviceDesc {
    GxDeviceDesc {
        dwDevCaps: GXDEVCAPS_HWRASTERIZATION | GXDEVCAPS_HWTRANSFORMANDLIGHT | GXDEVCAPS_FLOATTLVERTEX,
        dwDeviceRenderBitDepth: GXBD_16 | GXBD_32,
    }
}

pub fn dd_create_vertex_buffer(fvf: u32, count: u32) -> VertexBufferId {
    with(|display| VertexBufferId::of_index(display.buffers.insert(VertexBuffer::new(fvf, count))))
}

pub fn dd_create_device(target: SurfaceId) -> DeviceId {
    with(|display| {
        let device = directdraw::create_device(&mut display.gx, target);
        DeviceId::of_index(display.devices.insert(device))
    })
}

// ---- surfaces

/// `Release`; a primary's last release also drops its window's swap chain.
pub fn surface_release(surface: SurfaceId) -> u32 {
    let guard = system::lock();
    let mut display = guard.display.borrow_mut();
    let window = display.gx.s(surface).is_primary.then_some(display.gx.s(surface).native);
    let left = display.gx.release(surface);
    if let Some(window) = window.filter(|w| left == 0 && !w.window.is_null()) {
        guard.presenter.borrow_mut().forget(&window);
    }
    left
}

pub fn surface_add_attached(surface: SurfaceId, other: SurfaceId) -> GxResult {
    with_gx(|gx| gx.add_attached(surface, other))
}

pub fn surface_delete_attached(surface: SurfaceId, other: SurfaceId) -> GxResult {
    with_gx(|gx| gx.delete_attached(surface, other))
}

pub fn surface_get_attached(surface: SurfaceId, caps: u32) -> Option<SurfaceId> {
    with_gx(|gx| gx.get_attached(surface, caps))
}

/// `Blt`: a copy from `source` (stretched, keyed by `flags`) or, with `GXBLT_COLORFILL`, a fill with `fill`.
pub fn surface_blt(
    surface: SurfaceId,
    destination: Option<Rect>,
    source: Option<SurfaceId>,
    source_rect: Option<Rect>,
    flags: u32,
    fill: u32,
) -> GxResult {
    let guard = system::lock();
    let outcome = guard.display.borrow_mut().gx.blt(surface, destination, source, source_rect, flags, fill);
    run_present(&guard, outcome)
}

pub fn surface_flip(surface: SurfaceId, flags: u32) -> GxResult {
    let guard = system::lock();
    let outcome = guard.display.borrow_mut().gx.flip(surface, flags);
    run_present(&guard, outcome)
}

/// `Lock`: the surface's description with its CPU memory (`lpSurface`) and pitch.
pub fn surface_lock(surface: SurfaceId, rect: Option<Rect>, flags: u32) -> Result<GxSurfaceDesc, GxResult> {
    with_gx(|gx| {
        let memory = gx.lock(surface, rect, flags)?;
        let mut description = gx.surface_desc(surface);
        description.lpSurface = memory.cast();
        Ok(description)
    })
}

/// Reads the CPU storage while the caller has a live surface lock.
pub fn with_surface_bytes<R>(surface: SurfaceId, read: impl FnOnce(&[u8]) -> Option<R>) -> Option<R> {
    with_gx(|gx| read(gx.s(surface).memory.as_deref()?))
}

pub fn surface_unlock(surface: SurfaceId) -> GxResult {
    with_gx(|gx| gx.unlock(surface))
}

pub fn surface_set_color_key(surface: SurfaceId, color: Option<u32>) -> GxResult {
    with_gx(|gx| gx.set_color_key(surface, color))
}

// ---- vertex buffers and devices

pub fn vb_release(buffer: VertexBufferId) -> u32 {
    with(|display| {
        let object = display.buffers.get_mut(buffer.index());
        object.references -= 1;
        let count = object.references;
        if count == 0 {
            display.buffers.remove(buffer.index());
        }
        count
    })
}

/// The buffer's vertices, for the caller to fill: valid until the buffer is released (its storage never moves).
pub fn vb_lock(buffer: VertexBufferId) -> *mut c_void {
    with(|display| display.buffers.get_mut(buffer.index()).vertices.as_mut_ptr().cast())
}

pub fn device_enum_texture_formats(mut f: impl FnMut(&GxPixelFormat) -> bool) {
    for format in directdraw::texture_formats() {
        if f(&format) {
            break;
        }
    }
}

pub fn device_release(device: DeviceId) -> u32 {
    with(|display| {
        let object = display.devices.get_mut(device.index());
        object.references -= 1;
        let count = object.references;
        if count == 0 {
            device::destroy_device(&mut display.gx, object);
            display.devices.remove(device.index());
        }
        count
    })
}

/// `BeginScene`; the renderer told whether the scene draws the 3D world (the null 3D device's key scenes).
pub fn device_begin_scene() -> GxResult {
    let guard = system::lock();
    let mut display = guard.display.borrow_mut();
    let result = device::begin_scene(&mut display.gx);
    guard.renderer.borrow_mut().set_world_drawn(display.gx.draw_scene);
    result
}

pub fn device_set_render_target(device: DeviceId, target: SurfaceId) -> GxResult {
    with(|display| device::set_render_target(&mut display.gx, display.devices.get_mut(device.index()), target))
}

pub fn device_set_viewport(device: DeviceId, viewport: GxViewport) {
    with(|display| {
        let object = display.devices.get_mut(device.index());
        object.viewport = viewport;
        object.uniform_dirty = true;
    })
}

pub fn device_clear(device: DeviceId, rects: Option<&[GxRect]>, flags: u32, color: u32, z: f32) -> GxResult {
    with(|display| device::clear(&mut display.gx, display.devices.get_mut(device.index()), rects, flags, color, z))
}

pub fn device_set_transform(device: DeviceId, state: u32, matrix: &GxMatrix) -> GxResult {
    with(|display| display.devices.get_mut(device.index()).set_transform(state, matrix))
}

pub fn device_set_render_state(device: DeviceId, state: u32, value: u64) -> GxResult {
    with(|display| display.devices.get_mut(device.index()).set_render_state(state, value))
}

pub fn device_set_stage_state(device: DeviceId, stage: u32, state: u32, value: u64) -> GxResult {
    with(|display| display.devices.get_mut(device.index()).set_stage_state(stage, state, value))
}

pub fn device_set_texture(device: DeviceId, stage: u32, texture: Option<SurfaceId>) -> GxResult {
    with(|display| device::set_texture(&mut display.gx, display.devices.get_mut(device.index()), stage, texture))
}

pub fn device_draw(
    device: DeviceId,
    primitive: u32,
    buffer: Option<VertexBufferId>,
    start: u32,
    count: u32,
    indices: Option<&[u16]>,
) -> GxResult {
    with(|display| {
        let Display { gx, devices, buffers, .. } = display;
        let vb = buffer.map(|b| buffers.get(b.index()));
        device::draw(gx, devices.get_mut(device.index()), primitive, vb, start, count, indices)
    })
}

// ---- test hooks

/// TEST ONLY: a callback before every presented frame (ee_game's fixture writes `frame.bmp` from it).
pub fn test_set_present_hook(hook: Option<PresentHook>) {
    system::set_capture_hook(hook);
}

/// A frame read back from the GPU: 32-bit BGRA rows, top down.
pub struct FrameImage {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// TEST ONLY: a read-back of the frame the present hook was handed.
pub fn read_frame(frame: PresentedFrame) -> Option<FrameImage> {
    with_gx(|gx| {
        let surface = frame.0;
        let (width, height) = (gx.s(surface).width, gx.s(surface).height);
        if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
            return None;
        }
        let size = width.checked_mul(height)?.checked_mul(4)?;
        let mut bgra = vec![0; size as usize];
        let (result, _, _) = gx.test_read_frame(surface, Some(&mut bgra), size);
        (result == 0).then_some(FrameImage { width, height, bgra })
    })
}
