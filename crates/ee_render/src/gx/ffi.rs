//! GX's objects behind one lock: the display and its devices by typed id, the surfaces by [`SurfaceId`], the display
//! settings, the test present hook and its read-back. `dx7::gx` and ee_game call these
//! safe functions; the graphics system that owns them is [`crate::renderer::system`].
//! Compiled out of `cargo test` (it imports the platform layer, absent from a test binary).

use crate::dx7::screen::CaptureState;
use std::num::NonZeroUsize;
use std::sync::{Arc, OnceLock};

use crate::gx::abi::*;
use crate::gx::device::{self, Device};
use crate::gx::directdraw::{self, DirectDraw};
use crate::gx::gpu::WgpuBackend;
use crate::gx::gx::*;
use crate::gx::modes;
use crate::gx::plat::RealPlatform;
use crate::gx::surface::SurfaceId;
use crate::renderer::system::{self, System};

pub use crate::gx::gx::{FrameImage, PresentHook, PresentedFrame};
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
    /// the screens' capture count (`DX7Screen`'s `sScreensCaptured`, `sFirstCaptureWasAttachedToDesktop`)
    capture: CaptureState,
}

impl Display {
    pub(crate) fn new() -> Display {
        Display {
            gx: Gx::with_settings(WgpuBackend::default(), RealPlatform, settings().clone()),
            displays: Slots::default(),
            devices: Slots::default(),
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

/// `f` on the graphics system, locked (`dx7::gx::RawGx`'s way in until the system is handed down).
pub(crate) fn with<R>(f: impl FnOnce(&mut System) -> R) -> R {
    f(&mut system::lock())
}

/// The window size the game plays at for a render percentage (windowed: 4/5 of the display).
pub fn game_size(percent: u32, windowed: bool) -> (u32, u32) {
    modes::game_size(&RealPlatform.display_info(), percent, windowed) // no lock: as the C++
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
            f(&directdraw::DisplayMode { width: w, height: h, bits }.description());
        }
    }
}

/// `(total, free)` video memory, as the original reported it.
pub fn dd_get_available_vid_mem() -> (u32, u32) {
    (512 << 20, 448 << 20)
}

pub fn device_caps() -> GxDeviceDesc {
    GxDeviceDesc {
        dwDevCaps: GXDEVCAPS_HWRASTERIZATION | GXDEVCAPS_HWTRANSFORMANDLIGHT | GXDEVCAPS_FLOATTLVERTEX,
        dwDeviceRenderBitDepth: GXBD_16 | GXBD_32,
    }
}

pub fn device_enum_texture_formats(mut f: impl FnMut(&GxPixelFormat) -> bool) {
    for format in directdraw::texture_formats() {
        if f(&format) {
            break;
        }
    }
}

/// A locked surface: the first pixel of the locked rectangle in its CPU memory and the row pitch in bytes.
#[derive(Clone, Copy, Debug)]
pub struct LockedMemory {
    pub memory: *mut u8,
    pub pitch: i32,
}

impl Display {
    /// The screens' capture count.
    pub(crate) fn capture_state(&self) -> CaptureState {
        self.capture
    }

    pub(crate) fn set_capture_state(&mut self, state: CaptureState) {
        self.capture = state;
    }

    // ---- the display object

    pub(crate) fn dd_create(&mut self) -> Result<DirectDrawId, GxResult> {
        if !self.gx.start() {
            return Err(GXERR_GENERIC);
        }
        let info = self.gx.plat.display_info();
        Ok(DirectDrawId::of_index(self.displays.insert(DirectDraw::new(&info))))
    }

    pub(crate) fn dd_add_ref(&mut self, dd: DirectDrawId) -> u32 {
        let object = self.displays.get_mut(dd.index());
        object.references += 1;
        object.references
    }

    pub(crate) fn dd_release(&mut self, dd: DirectDrawId) -> u32 {
        let object = self.displays.get_mut(dd.index());
        object.references -= 1;
        let count = object.references;
        if count == 0 {
            self.displays.remove(dd.index());
        }
        count
    }

    pub(crate) fn dd_query_interface(&mut self, dd: DirectDrawId, iid: u32) -> Result<DirectDrawId, GxResult> {
        if iid != GXIID_DIRECT3D7 {
            return Err(GXERR_UNSUPPORTED);
        }
        self.dd_add_ref(dd);
        Ok(dd)
    }

    pub(crate) fn dd_get_display_mode(&self, dd: DirectDrawId) -> GxSurfaceDesc {
        self.displays.get(dd.index()).display_mode()
    }

    /// No mode switch: the game renders at this size and the frame is scaled to the window.
    pub(crate) fn dd_set_display_mode(&mut self, dd: DirectDrawId, mode: directdraw::DisplayMode) {
        self.displays.get_mut(dd.index()).mode = mode;
    }

    pub(crate) fn dd_set_cooperative_level(
        &mut self,
        dd: DirectDrawId,
        window: Option<ee_base::plat_winit::GameWindow>,
        flags: u32,
    ) {
        let object = self.displays.get_mut(dd.index());
        object.window = window;
        object.cooperative_flags = flags;
    }

    pub(crate) fn dd_create_surface(&mut self, dd: DirectDrawId, desc: &GxSurfaceDesc) -> Result<SurfaceId, GxResult> {
        directdraw::create_surface(&mut self.gx, self.displays.get(dd.index()), desc)
    }

    /// The adapter's description, vendor and device ids.
    pub(crate) fn dd_get_device_identifier(&self) -> (String, u32, u32) {
        (format!("wgpu {}", self.gx.adapter.name), self.gx.adapter.vendor_id, self.gx.adapter.device_id)
    }

    pub(crate) fn dd_create_device(&mut self, target: SurfaceId) -> DeviceId {
        let device = directdraw::create_device(&mut self.gx, target);
        DeviceId::of_index(self.devices.insert(device))
    }

    // ---- surfaces

    pub(crate) fn surface_add_attached(&mut self, surface: SurfaceId, other: SurfaceId) -> GxResult {
        self.gx.add_attached(surface, other)
    }

    pub(crate) fn surface_delete_attached(&mut self, surface: SurfaceId, other: SurfaceId) -> GxResult {
        self.gx.delete_attached(surface, other)
    }

    pub(crate) fn surface_get_attached(&mut self, surface: SurfaceId, caps: u32) -> Option<SurfaceId> {
        self.gx.get_attached(surface, caps)
    }

    /// `Lock`: the surface's CPU memory and pitch.
    pub(crate) fn surface_lock(
        &mut self,
        surface: SurfaceId,
        rect: Option<Rect>,
        flags: u32,
    ) -> Result<LockedMemory, GxResult> {
        let memory = self.gx.lock(surface, rect, flags)?;
        Ok(LockedMemory { memory, pitch: self.gx.surface_desc(surface).lPitch })
    }

    /// The CPU storage, read while the caller has a live surface lock.
    pub(crate) fn surface_bytes(&self, surface: SurfaceId) -> Option<&[u8]> {
        self.gx.s(surface).memory.as_deref()
    }

    pub(crate) fn surface_unlock(&mut self, surface: SurfaceId) -> GxResult {
        self.gx.unlock(surface)
    }

    pub(crate) fn surface_set_color_key(&mut self, surface: SurfaceId, color: Option<u32>) -> GxResult {
        self.gx.set_color_key(surface, color)
    }

    // ---- devices

    pub(crate) fn device_release(&mut self, device: DeviceId) -> u32 {
        let object = self.devices.get_mut(device.index());
        object.references -= 1;
        let count = object.references;
        if count == 0 {
            device::destroy_device(&mut self.gx, object);
            self.devices.remove(device.index());
        }
        count
    }

    pub(crate) fn device_set_render_target(&mut self, device: DeviceId, target: SurfaceId) -> GxResult {
        device::set_render_target(&mut self.gx, self.devices.get_mut(device.index()), target)
    }

    pub(crate) fn device_set_viewport(&mut self, device: DeviceId, viewport: GxViewport) {
        self.devices.get_mut(device.index()).viewport = viewport;
    }

    pub(crate) fn device_clear(
        &mut self,
        device: DeviceId,
        rects: Option<&[GxRect]>,
        flags: u32,
        color: u32,
        z: f32,
    ) -> GxResult {
        device::clear(&mut self.gx, self.devices.get_mut(device.index()), rects, flags, color, z)
    }
}

/// The calls that reach past the display: the presenter (a blit or flip that presents, a primary's release) and the
/// renderer (a scene's begin).
impl System {
    /// Runs a present the display left for the presenter.
    fn run_present(&mut self, outcome: Outcome) -> GxResult {
        if let Some(request) = outcome.present {
            system::present(self, &request);
        }
        outcome.result
    }

    /// `Release`; a primary's last release also drops its window's swap chain.
    pub(crate) fn surface_release(&mut self, surface: SurfaceId) -> u32 {
        let display = &mut self.display;
        let window = display.gx.s(surface).window.filter(|_| display.gx.s(surface).is_primary);
        let left = display.gx.release(surface);
        if let Some(window) = window.filter(|_| left == 0) {
            self.presenter.forget(window);
        }
        left
    }

    /// `Blt`: a copy from `source` (stretched, keyed by `flags`) or, with `GXBLT_COLORFILL`, a fill with `fill`.
    pub(crate) fn surface_blt(
        &mut self,
        surface: SurfaceId,
        destination: Option<Rect>,
        source: Option<SurfaceId>,
        source_rect: Option<Rect>,
        flags: u32,
        fill: u32,
    ) -> GxResult {
        let outcome = self.display.gx.blt(surface, destination, source, source_rect, flags, fill);
        self.run_present(outcome)
    }

    pub(crate) fn surface_flip(&mut self, surface: SurfaceId, flags: u32) -> GxResult {
        let outcome = self.display.gx.flip(surface, flags);
        self.run_present(outcome)
    }

    /// `BeginScene`; the renderer told whether the scene draws the 3D world (the null 3D device's key scenes).
    pub(crate) fn device_begin_scene(&mut self) -> GxResult {
        let result = device::begin_scene(&mut self.display.gx);
        self.renderer.set_world_drawn(self.display.gx.draw_scene);
        result
    }
}

// ---- test hooks

/// TEST ONLY: a callback before every presented frame (ee_game's fixture writes `frame.bmp` from it).
pub fn test_set_present_hook(hook: Option<PresentHook>) {
    system::set_capture_hook(hook);
}
