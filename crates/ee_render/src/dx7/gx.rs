//! The GX bridge for the DX7 display plug-in: calls `crate::gx::ffi` directly in safe Rust.
//! Not compiled in `cargo test` (no wgpu in the test binary): the logic is tested through [`crate::dx7::api::Gx`]
//! with a recorder.
#![allow(clippy::unnecessary_cast)] // c_ulong differs per target

use crate::dx7::api::*;
use crate::gx::abi::{GxColorKey, GxPixelFormat, GxRect, GxSCaps, GxSurfaceDesc, GxViewport, Rect};
use crate::gx::ffi as gxffi;
use crate::renderer::system::System;

use ee_base::plat_core::time::sleep;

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

/// The plug-in's calls on GX over the graphics system a caller holds: nothing locks.
pub struct SystemGx<'a>(pub(crate) &'a mut System);

impl System {
    /// The plug-in's calls on GX over this system.
    pub fn gx(&mut self) -> SystemGx<'_> {
        SystemGx(self)
    }
}

impl SystemGx<'_> {
    /// A locked surface's bytes, read while the lock lasts.
    pub fn with_surface_bytes<R>(&mut self, s: GxSurface, read: impl FnOnce(&[u8]) -> Option<R>) -> Option<R> {
        read(self.0.display.surface_bytes(s.index())?)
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

impl Gx for SystemGx<'_> {
    // ---- the displays and devices, by typed id
    fn create_display(&mut self) -> Result<GxDisplay, GxError> {
        self.0.display.dd_create().map_err(GxError)
    }
    fn release_display(&mut self, dd: GxDisplay) {
        self.0.display.dd_release(dd);
    }
    fn direct3d(&mut self, dd: GxDisplay) -> Result<GxDisplay, GxError> {
        self.0.display.dd_query_interface(dd, IID_DIRECT3D7).map_err(GxError)
    }
    fn display_caps(&mut self, _dd: GxDisplay) -> Result<Caps, GxError> {
        let caps = gxffi::dd_get_caps();
        Ok(Caps { dwCaps: caps.dwCaps, dwFXCaps: caps.dwFXCaps })
    }
    fn available_video_memory(&mut self, _dd: GxDisplay, _caps: u32) -> Result<(u32, u32), GxError> {
        Ok(gxffi::dd_get_available_vid_mem())
    }
    fn device_identifier(&mut self, _dd: GxDisplay) -> Result<Identifier, GxError> {
        let (text, vendor, device) = self.0.display.dd_get_device_identifier();
        Ok(Identifier { description: text.into_bytes().into_iter().take(511).collect(), vendor, device })
    }
    fn devices(&mut self, _direct3d: GxDisplay, f: &mut dyn FnMut(DevCaps) -> bool) -> Result<(), GxError> {
        let _ = f(device_caps());
        Ok(())
    }
    fn create_device(&mut self, _direct3d: GxDisplay, _iid: u32, target: GxSurface) -> Result<GxDevice, GxError> {
        Ok(self.0.display.dd_create_device(target.index()))
    }
    fn release_device(&mut self, d: GxDevice) {
        self.0.display.device_release(d);
    }
    fn remove_all_lights(&mut self, _d: GxDevice) {
        self.0.renderer.scene_lights_mut().clear();
    }
    fn begin_scene(&mut self, _d: GxDevice) -> Result<(), GxError> {
        GxError::check(self.0.device_begin_scene())
    }
    fn end_scene(&mut self, _d: GxDevice) -> Result<(), GxError> {
        Ok(())
    }
    fn set_render_target(&mut self, d: GxDevice, target: GxSurface) -> Result<(), GxError> {
        GxError::check(self.0.display.device_set_render_target(d, target.index()))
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
        self.0.display.device_set_viewport(d, viewport);
        Ok(())
    }
    fn clear_device(&mut self, d: GxDevice, rect: IRect, flags: u32, color: u32, z: f32) -> Result<(), GxError> {
        GxError::check(self.0.display.device_clear(d, Some(&[rect_c(rect)]), flags, color, z))
    }
    fn display_modes(&mut self, _dd: GxDisplay, f: &mut dyn FnMut(&SurfaceDesc)) -> Result<(), GxError> {
        gxffi::dd_enum_display_modes(|desc| f(&surface_desc(desc)));
        Ok(())
    }
    fn display_mode(&mut self, dd: GxDisplay) -> Result<SurfaceDesc, GxError> {
        Ok(surface_desc(&self.0.display.dd_get_display_mode(dd)))
    }
    fn set_display_mode(&mut self, dd: GxDisplay, mode: &DisplayModeRequest) -> Result<(), GxError> {
        let mode = crate::gx::directdraw::DisplayMode { width: mode.width, height: mode.height, bits: mode.bits };
        self.0.display.dd_set_display_mode(dd, mode);
        Ok(())
    }
    fn set_cooperative_level(&mut self, dd: GxDisplay, window: Option<GameWindow>, flags: u32) -> Result<(), GxError> {
        self.0.display.dd_set_cooperative_level(dd, window, flags);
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
        self.0.surface_release(s.index());
    }
    fn attach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError> {
        GxError::check(self.0.display.surface_add_attached(s.index(), o.index()))
    }
    fn detach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError> {
        GxError::check(self.0.display.surface_delete_attached(s.index(), o.index()))
    }
    fn attached_surface(&mut self, s: GxSurface, caps: u32) -> Option<GxSurface> {
        self.0.display.surface_get_attached(s.index(), caps).map(GxSurface::of_index)
    }
    fn fill_surface(&mut self, s: GxSurface, rect: Option<IRect>, color: u32) -> Result<(), GxError> {
        GxError::check(self.0.surface_blt(s.index(), rect.map(win_rect), None, None, GXBLT_COLORFILL, color))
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
        GxError::check(self.0.surface_blt(target.index(), destination, Some(source.index()), source_rect, flags, 0))
    }
    fn flip_surface(&mut self, s: GxSurface, flags: u32) -> Result<(), GxError> {
        GxError::check(self.0.surface_flip(s.index(), flags))
    }
    fn lock_surface(&mut self, s: GxSurface) -> Result<SurfaceLock, GxError> {
        self.0.display.surface_lock(s.index(), None, 0).map(|pitch| SurfaceLock { pitch }).map_err(GxError)
    }
    fn with_locked_pixels(&mut self, s: GxSurface, other: Option<GxSurface>, access: &mut PixelAccess<'_>) {
        self.0.display.gx.with_locked_pixels(s.index(), other.map(GxSurface::index), access);
    }
    fn unlock_surface(&mut self, s: GxSurface) -> Result<(), GxError> {
        GxError::check(self.0.display.surface_unlock(s.index()))
    }
    fn set_surface_key(&mut self, s: GxSurface, color: u32) {
        self.0.display.surface_set_color_key(s.index(), Some(color));
    }
    fn restore_surface(&mut self, _s: GxSurface) -> Result<(), GxError> {
        Ok(())
    }
    fn create_surface(&mut self, dd: GxDisplay, desc: &SurfaceDesc) -> Result<Option<GxSurface>, GxError> {
        self.0
            .display
            .dd_create_surface(dd, &surface_desc_c(desc))
            .map(|s| Some(GxSurface::of_index(s)))
            .map_err(GxError)
    }
    fn capture_state(&mut self) -> CaptureState {
        self.0.display.capture_state()
    }
    fn set_capture_state(&mut self, state: CaptureState) {
        self.0.display.set_capture_state(state);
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
