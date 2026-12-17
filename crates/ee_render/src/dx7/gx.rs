//! The GX bridge for the DX7 display plug-in: calls `crate::gx::ffi` directly in safe Rust.
//! Not compiled in `cargo test` (no wgpu in the test binary): the logic is tested through [`crate::dx7::api::Gx`]
//! with a recorder.
#![allow(clippy::unnecessary_cast)] // c_ulong differs per target

use crate::dx7::api::*;
use crate::gx::abi::{GxColorKey, GxPixelFormat, GxRect, GxSCaps, GxSurfaceDesc, GxViewport, Rect};
use crate::gx::ffi::{self as gxffi, DeviceId, DirectDrawId};
use crate::gx::surface::SurfaceId;
use crate::renderer::system::System;

use ee_base::plat_core::time::sleep;

// ---- the DX7 layer's `H` for a GX object: its typed id as a number (`dx7::api::H` is still the plug-in's
// untyped slot; these are its only conversions)

/// GX's id of a plug-in surface, and back.
fn id(s: GxSurface) -> SurfaceId {
    s.get() - 1
}

fn gx_surface(id: SurfaceId) -> GxSurface {
    GxSurface::new(id + 1).expect("id + 1 is not zero")
}

/// GX's ids of the plug-in's displays and devices (the same numbers), and back.
fn direct_draw(dd: GxDisplay) -> DirectDrawId {
    DirectDrawId::new(dd.get()).expect("a display id is not zero")
}

fn gx_display(dd: DirectDrawId) -> GxDisplay {
    GxDisplay::new(dd.get()).expect("a display id is not zero")
}

fn device(d: GxDevice) -> DeviceId {
    DeviceId::new(d.get()).expect("a device id is not zero")
}

fn gx_device_of(d: DeviceId) -> GxDevice {
    GxDevice::new(d.get()).expect("a device id is not zero")
}

/// A locked surface's bytes, read while the lock lasts.
pub fn with_surface_bytes<R>(s: GxSurface, read: impl FnOnce(&[u8]) -> Option<R>) -> Option<R> {
    gxffi::with(|system| read(system.display.surface_bytes(id(s))?))
}

/// `PlatSleep(0)`.
pub fn yield_now() {
    sleep(0);
}

pub struct RawHost;

impl Host for RawHost {
    fn sleep(&mut self, milliseconds: u32) {
        sleep(milliseconds)
    }
    fn record_native_error(&mut self, error: i32) {
        ee_base::error::record_native_error(error as i32 as u32);
    }
}

/// The plug-in's calls on GX, locking the graphics system for each call: for the callers not yet handed the
/// system (design note "the graphics system without a global", step (b); deleted in (d)).
pub struct RawGx;

/// The plug-in's calls on GX over the graphics system a caller holds: nothing locks.
pub struct SystemGx<'a>(pub(crate) &'a mut System);

/// `f` with the graphics system locked once and lent as a [`SystemGx`]: a top-level caller's way in until the frame
/// driver hands the system down. Nothing `f` calls may lock again (no [`RawGx`] inside).
pub fn with_gx<R>(f: impl FnOnce(&mut SystemGx<'_>) -> R) -> R {
    gxffi::with(|system| f(&mut SystemGx(system)))
}

impl System {
    /// The plug-in's calls on GX over this system.
    pub fn gx(&mut self) -> SystemGx<'_> {
        SystemGx(self)
    }
}

impl SystemGx<'_> {
    /// A locked surface's bytes, read while the lock lasts.
    pub fn with_surface_bytes<R>(&mut self, s: GxSurface, read: impl FnOnce(&[u8]) -> Option<R>) -> Option<R> {
        read(self.0.display.surface_bytes(id(s))?)
    }
}

/// How a [`Gx`] reaches the graphics system: locking it for the call, or through the caller's borrow.
trait SystemAccess {
    fn system<R>(&mut self, f: impl FnOnce(&mut System) -> R) -> R;
}

impl SystemAccess for RawGx {
    fn system<R>(&mut self, f: impl FnOnce(&mut System) -> R) -> R {
        gxffi::with(f)
    }
}

impl SystemAccess for SystemGx<'_> {
    fn system<R>(&mut self, f: impl FnOnce(&mut System) -> R) -> R {
        f(self.0)
    }
}

fn rect_c(r: IRect) -> GxRect {
    GxRect { x1: r.left as i32, y1: r.top as i32, x2: r.right as i32, y2: r.bottom as i32 }
}

fn win_rect(r: IRect) -> Rect {
    Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

fn pixel_format(p: &GxPixelFormat) -> PixelFormat {
    PixelFormat {
        dwFlags: p.dwFlags as u32,
        dwFourCC: p.dwFourCC as u32,
        dwRGBBitCount: p.dwRGBBitCount as u32,
        dwRBitMask: p.dwRBitMask as u32,
        dwGBitMask: p.dwGBitMask as u32,
        dwBBitMask: p.dwBBitMask as u32,
        dwRGBAlphaBitMask: p.dwRGBAlphaBitMask as u32,
    }
}

fn surface_desc_c(desc: &SurfaceDesc) -> GxSurfaceDesc {
    GxSurfaceDesc {
        dwSize: core::mem::size_of::<GxSurfaceDesc>() as u32,
        dwFlags: desc.dwFlags as u32,
        dwHeight: desc.dwHeight as u32,
        dwWidth: desc.dwWidth as u32,
        lPitch: 0,
        dwBackBufferCount: desc.dwBackBufferCount as u32,
        dwMipMapCount: desc.dwMipMapCount as u32,
        dwRefreshRate: desc.dwRefreshRate as u32,
        ddckCKSrcBlt: GxColorKey::default(),
        ddpfPixelFormat: GxPixelFormat {
            dwSize: core::mem::size_of::<GxPixelFormat>() as u32,
            dwFlags: desc.format.dwFlags as u32,
            dwFourCC: desc.format.dwFourCC as u32,
            dwRGBBitCount: desc.format.dwRGBBitCount as u32,
            dwRBitMask: desc.format.dwRBitMask as u32,
            dwGBitMask: desc.format.dwGBitMask as u32,
            dwBBitMask: desc.format.dwBBitMask as u32,
            dwRGBAlphaBitMask: desc.format.dwRGBAlphaBitMask as u32,
        },
        ddsCaps: GxSCaps { dwCaps: desc.ddsCaps as u32, dwCaps2: desc.ddsCaps2 as u32 },
    }
}

fn surface_desc(desc: &GxSurfaceDesc) -> SurfaceDesc {
    SurfaceDesc {
        dwFlags: desc.dwFlags as u32,
        dwHeight: desc.dwHeight as u32,
        dwWidth: desc.dwWidth as u32,
        dwBackBufferCount: desc.dwBackBufferCount as u32,
        dwMipMapCount: desc.dwMipMapCount as u32,
        dwRefreshRate: desc.dwRefreshRate as u32,
        format: pixel_format(&desc.ddpfPixelFormat),
        ddsCaps: desc.ddsCaps.dwCaps as u32,
        ddsCaps2: desc.ddsCaps.dwCaps2 as u32,
    }
}

impl<A: SystemAccess> Gx for A {
    // ---- the displays and devices, by typed id
    fn create_display(&mut self) -> Result<GxDisplay, GxError> {
        self.system(|g| g.display.dd_create()).map(gx_display).map_err(GxError)
    }
    fn release_display(&mut self, dd: GxDisplay) {
        self.system(|g| g.display.dd_release(direct_draw(dd)));
    }
    fn direct3d(&mut self, dd: GxDisplay) -> Result<GxDisplay, GxError> {
        self.system(|g| g.display.dd_query_interface(direct_draw(dd), IID_DIRECT3D7)).map(gx_display).map_err(GxError)
    }
    fn display_caps(&mut self, _dd: GxDisplay) -> Result<Caps, GxError> {
        let caps = gxffi::dd_get_caps();
        Ok(Caps { dwCaps: caps.dwCaps, dwFXCaps: caps.dwFXCaps })
    }
    fn available_video_memory(&mut self, _dd: GxDisplay, _caps: u32) -> Result<(u32, u32), GxError> {
        Ok(gxffi::dd_get_available_vid_mem())
    }
    fn device_identifier(&mut self, _dd: GxDisplay) -> Result<Identifier, GxError> {
        let (text, vendor, device) = self.system(|g| g.display.dd_get_device_identifier());
        Ok(Identifier { description: text.into_bytes().into_iter().take(511).collect(), vendor, device })
    }
    fn devices(&mut self, _direct3d: GxDisplay, f: &mut dyn FnMut(DevCaps) -> bool) -> Result<(), GxError> {
        let _ = f(device_caps());
        Ok(())
    }
    fn create_device(&mut self, _direct3d: GxDisplay, _iid: u32, target: GxSurface) -> Result<GxDevice, GxError> {
        Ok(gx_device_of(self.system(|g| g.display.dd_create_device(id(target)))))
    }
    fn release_device(&mut self, d: GxDevice) {
        self.system(|g| g.display.device_release(device(d)));
    }
    fn remove_all_lights(&mut self, _d: GxDevice) {
        self.system(|g| g.renderer.scene_lights_mut().clear());
    }
    fn begin_scene(&mut self, _d: GxDevice) -> Result<(), GxError> {
        GxError::check(self.system(|g| g.device_begin_scene()))
    }
    fn end_scene(&mut self, _d: GxDevice) -> Result<(), GxError> {
        Ok(())
    }
    fn set_render_target(&mut self, d: GxDevice, target: GxSurface) -> Result<(), GxError> {
        GxError::check(self.system(|g| g.display.device_set_render_target(device(d), id(target))))
    }
    fn set_viewport(&mut self, d: GxDevice, v: &Viewport) -> Result<(), GxError> {
        let viewport = GxViewport {
            dwX: v.dwX,
            dwY: v.dwY,
            dwWidth: v.dwWidth,
            dwHeight: v.dwHeight,
            dvMinZ: v.dvMinZ,
            dvMaxZ: v.dvMaxZ,
        };
        self.system(|g| g.display.device_set_viewport(device(d), viewport));
        Ok(())
    }
    fn clear_device(&mut self, d: GxDevice, rect: IRect, flags: u32, color: u32, z: f32) -> Result<(), GxError> {
        GxError::check(self.system(|g| g.display.device_clear(device(d), Some(&[rect_c(rect)]), flags, color, z)))
    }
    fn display_modes(&mut self, _dd: GxDisplay, f: &mut dyn FnMut(&SurfaceDesc)) -> Result<(), GxError> {
        gxffi::dd_enum_display_modes(|desc| f(&surface_desc(desc)));
        Ok(())
    }
    fn display_mode(&mut self, dd: GxDisplay) -> Result<SurfaceDesc, GxError> {
        Ok(surface_desc(&self.system(|g| g.display.dd_get_display_mode(direct_draw(dd)))))
    }
    fn set_display_mode(&mut self, dd: GxDisplay, mode: &DisplayModeRequest) -> Result<(), GxError> {
        let mode = crate::gx::directdraw::DisplayMode { width: mode.width, height: mode.height, bits: mode.bits };
        self.system(|g| g.display.dd_set_display_mode(direct_draw(dd), mode));
        Ok(())
    }
    fn set_cooperative_level(&mut self, dd: GxDisplay, window: Option<GameWindow>, flags: u32) -> Result<(), GxError> {
        self.system(|g| g.display.dd_set_cooperative_level(direct_draw(dd), window, flags));
        Ok(())
    }
    fn test_cooperative_level(&mut self, _dd: GxDisplay) -> Result<(), GxError> {
        Ok(())
    }
    fn restore_all_surfaces(&mut self, _dd: GxDisplay) -> Result<(), GxError> {
        Ok(())
    }
    fn device_caps(&mut self, _d: GxDevice) -> DevCaps {
        device_caps()
    }
    fn texture_formats(&mut self, _d: GxDevice, f: &mut dyn FnMut(&PixelFormat) -> bool) -> Result<(), GxError> {
        gxffi::device_enum_texture_formats(|fmt| f(&pixel_format(fmt)));
        Ok(())
    }
    fn release_surface(&mut self, s: GxSurface) {
        self.system(|g| g.surface_release(id(s)));
    }
    fn attach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError> {
        GxError::check(self.system(|g| g.display.surface_add_attached(id(s), id(o))))
    }
    fn detach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError> {
        GxError::check(self.system(|g| g.display.surface_delete_attached(id(s), id(o))))
    }
    fn attached_surface(&mut self, s: GxSurface, caps: u32) -> Option<GxSurface> {
        self.system(|g| g.display.surface_get_attached(id(s), caps)).map(gx_surface)
    }
    fn fill_surface(&mut self, s: GxSurface, rect: Option<IRect>, color: u32) -> Result<(), GxError> {
        GxError::check(self.system(|g| g.surface_blt(id(s), rect.map(win_rect), None, None, GXBLT_COLORFILL, color)))
    }
    fn copy_surface(
        &mut self,
        target: GxSurface,
        destination: IRect,
        source: GxSurface,
        source_rect: IRect,
        flags: u32,
    ) -> Result<(), GxError> {
        let (destination, source_rect) = (Some(win_rect(destination)), Some(win_rect(source_rect)));
        GxError::check(self.system(|g| g.surface_blt(id(target), destination, Some(id(source)), source_rect, flags, 0)))
    }
    fn flip_surface(&mut self, s: GxSurface, flags: u32) -> Result<(), GxError> {
        GxError::check(self.system(|g| g.surface_flip(id(s), flags)))
    }
    fn lock_surface(&mut self, s: GxSurface) -> Result<SurfaceLock, GxError> {
        self.system(|g| g.display.surface_lock(id(s), None, 0))
            .map(|locked| SurfaceLock { memory: locked.memory, pitch: locked.pitch })
            .map_err(GxError)
    }
    fn unlock_surface(&mut self, s: GxSurface) -> Result<(), GxError> {
        GxError::check(self.system(|g| g.display.surface_unlock(id(s))))
    }
    fn set_surface_key(&mut self, s: GxSurface, color: u32) {
        self.system(|g| g.display.surface_set_color_key(id(s), Some(color)));
    }
    fn restore_surface(&mut self, _s: GxSurface) -> Result<(), GxError> {
        Ok(())
    }
    fn create_surface(&mut self, dd: GxDisplay, desc: &SurfaceDesc) -> Result<Option<GxSurface>, GxError> {
        self.system(|g| g.display.dd_create_surface(direct_draw(dd), &surface_desc_c(desc)))
            .map(|s| Some(gx_surface(s)))
            .map_err(GxError)
    }
    fn capture_state(&mut self) -> CaptureState {
        self.system(|g| g.display.capture_state())
    }
    fn set_capture_state(&mut self, state: CaptureState) {
        self.system(|g| g.display.set_capture_state(state));
    }
}

fn device_caps() -> DevCaps {
    let caps = gxffi::device_caps();
    DevCaps { dwDevCaps: caps.dwDevCaps, dwDeviceRenderBitDepth: caps.dwDeviceRenderBitDepth }
}

/// `GXDirectDrawEnumerateEx`: `device` called for the one display, with whether its GUID is null (yes: the primary
/// display's), its description and whether its monitor is null (no).
pub(crate) fn direct_draw_enumerate(mut device: impl FnMut(bool, &[u8], bool)) -> i32 {
    device(true, b"wgpu display", false);
    GX_OK
}
