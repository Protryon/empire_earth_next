//! The GX bridge for the DX7 display plug-in: calls `crate::gx::ffi` directly in safe Rust.
//! Not compiled in `cargo test` (no wgpu in the test binary): the logic is tested through [`crate::dx7::state::Device`]
//! and [`crate::dx7::api::Gx`] with a recorder.
#![allow(clippy::unnecessary_cast)] // c_ulong differs per target

use core::ffi::{c_char, c_void};

use crate::dx7::api::*;
use crate::dx7::state::Device;
use crate::gx::abi::{GxColorKey, GxMatrix, GxPixelFormat, GxRect, GxResult, GxSCaps, GxSurfaceDesc, GxViewport, Rect};
use crate::gx::consts::{GXERR_INVALIDPARAMS, GXERR_NOTFOUND};
use crate::gx::ffi::{self as gxffi, DeviceId, DirectDrawId, VertexBufferId};
use crate::gx::surface::SurfaceId;

use ee_base::plat_core::time::PlatSleep;

// ---- the DX7 layer's `H` for a GX object: its typed id as a number (`dx7::api::H` is still the plug-in's
// untyped slot; these are its only conversions)

fn h_of(raw: usize) -> H {
    core::ptr::without_provenance_mut(raw)
}

fn surface(h: H) -> SurfaceId {
    h.addr().checked_sub(1).expect("a live GX surface")
}

fn surface_or_none(h: H) -> Option<SurfaceId> {
    h.addr().checked_sub(1)
}

fn surface_h(id: SurfaceId) -> H {
    h_of(id + 1)
}

/// GX's id of a plug-in surface, and back.
fn id(s: GxSurface) -> SurfaceId {
    s.get() - 1
}

fn gx_surface(id: SurfaceId) -> GxSurface {
    GxSurface::new(id + 1).expect("id + 1 is not zero")
}

fn direct_draw(h: H) -> DirectDrawId {
    DirectDrawId::new(h.addr()).expect("a live GX display")
}

fn device(h: H) -> DeviceId {
    DeviceId::new(h.addr()).expect("a live GX device")
}

fn vertex_buffer(h: H) -> VertexBufferId {
    VertexBufferId::new(h.addr()).expect("a live GX vertex buffer")
}

fn status<T>(result: Result<T, GxResult>, h: impl FnOnce(T) -> H) -> (i32, H) {
    match result {
        Ok(value) => (GX_OK, h(value)),
        Err(error) => (error, NULL),
    }
}

/// `GXDevice*`.
#[derive(Clone, Copy)]
pub struct RawDevice(pub *mut c_void);

impl RawDevice {
    pub fn draw_primitive(self, primitive: u32, buffer: *mut c_void, start: u32, count: u32) -> i32 {
        let buffer = VertexBufferId::new(buffer.addr());
        gxffi::device_draw(device(self.0), primitive, buffer, start, count, None)
    }
}

/// A locked surface's bytes, read while the lock lasts.
pub fn with_surface_bytes<R>(s: H, read: impl FnOnce(&[u8]) -> Option<R>) -> Option<R> {
    gxffi::with_surface_bytes(surface_or_none(s)?, read)
}

/// `PlatSleep(0)`.
pub fn yield_now() {
    PlatSleep(0);
}

impl Device for RawDevice {
    fn set_render_state(&mut self, state: u32, value: u32) -> i32 {
        gxffi::device_set_render_state(device(self.0), state, u64::from(value))
    }

    fn set_stage_state(&mut self, stage: u32, state: u32, value: u32) -> i32 {
        gxffi::device_set_stage_state(device(self.0), stage, state, u64::from(value))
    }

    fn set_texture(&mut self, stage: u32, texture: *mut c_void) -> i32 {
        gxffi::device_set_texture(device(self.0), stage, surface_or_none(texture))
    }
}

pub struct RawHost;

impl Host for RawHost {
    fn sleep(&mut self, milliseconds: u32) {
        PlatSleep(milliseconds)
    }
    fn record_native_error(&mut self, error: i32) {
        ee_base::error::ee_error_record_native(error as i32 as u32);
    }
}

/// The GX shim's behaviour for the plug-in's calls.
pub struct RawGx;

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
        lpSurface: NULL,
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

impl Gx for RawGx {
    fn surface_release(&mut self, s: H) {
        gxffi::surface_release(surface(s));
    }
    fn surface_add_attached(&mut self, s: H, o: H) -> i32 {
        match surface_or_none(o) {
            Some(o) => gxffi::surface_add_attached(surface(s), o),
            None => GXERR_INVALIDPARAMS,
        }
    }
    fn surface_delete_attached(&mut self, s: H, o: H) -> i32 {
        match surface_or_none(o) {
            Some(o) => gxffi::surface_delete_attached(surface(s), o),
            None => GXERR_NOTFOUND,
        }
    }
    fn surface_get_attached(&mut self, s: H, caps: u32) -> H {
        gxffi::surface_get_attached(surface(s), caps).map_or(NULL, surface_h)
    }
    fn surface_blt(
        &mut self,
        s: H,
        dst: Option<IRect>,
        src: H,
        src_rect: Option<IRect>,
        flags: u32,
        fill: Option<u32>,
    ) -> i32 {
        let (dst, src_rect) = (dst.map(win_rect), src_rect.map(win_rect));
        gxffi::surface_blt(surface(s), dst, surface_or_none(src), src_rect, flags, fill.unwrap_or(0))
    }
    fn surface_flip(&mut self, s: H, flags: u32) -> i32 {
        gxffi::surface_flip(surface(s), flags)
    }
    fn surface_lock(&mut self, s: H) -> Locked {
        match gxffi::surface_lock(surface(s), None, 0) {
            Ok(desc) => Locked { result: GX_OK, memory: desc.lpSurface, pitch: desc.lPitch },
            Err(result) => Locked { result, memory: NULL, pitch: 0 },
        }
    }
    fn surface_unlock(&mut self, s: H) -> i32 {
        gxffi::surface_unlock(surface(s))
    }
    fn surface_set_color_key(&mut self, s: H, color: u32) -> i32 {
        gxffi::surface_set_color_key(surface(s), Some(color))
    }
    fn surface_restore(&mut self, _s: H) -> i32 {
        GX_OK
    }
    fn vb_release(&mut self, b: H) {
        gxffi::vb_release(vertex_buffer(b));
    }
    fn vb_lock(&mut self, b: H, _flags: u32) -> (i32, *mut c_void) {
        (GX_OK, gxffi::vb_lock(vertex_buffer(b)))
    }
    fn vb_unlock(&mut self, _b: H) -> i32 {
        GX_OK
    }
    fn dd_create(&mut self) -> (i32, H) {
        status(gxffi::dd_create(), |dd| h_of(dd.get()))
    }
    fn dd_release(&mut self, dd: H) {
        gxffi::dd_release(direct_draw(dd));
    }
    fn dd_query_interface(&mut self, dd: H, iid: u32) -> (i32, H) {
        status(gxffi::dd_query_interface(direct_draw(dd), iid), |dd| h_of(dd.get()))
    }
    fn dd_get_caps(&mut self, _dd: H) -> (i32, Caps) {
        let caps = gxffi::dd_get_caps();
        (GX_OK, Caps { dwCaps: caps.dwCaps, dwFXCaps: caps.dwFXCaps })
    }
    fn dd_enum_display_modes(&mut self, _dd: H, f: &mut dyn FnMut(&SurfaceDesc)) -> i32 {
        gxffi::dd_enum_display_modes(|desc| f(&surface_desc(desc)));
        GX_OK
    }
    fn dd_get_display_mode(&mut self, dd: H) -> (i32, SurfaceDesc) {
        (GX_OK, surface_desc(&gxffi::dd_get_display_mode(direct_draw(dd))))
    }
    fn dd_set_display_mode(&mut self, dd: H, w: u32, h: u32, bits: u32, _rate: u32, _flags: u32) -> i32 {
        gxffi::dd_set_display_mode(direct_draw(dd), w, h, bits);
        GX_OK
    }
    fn dd_set_cooperative_level(&mut self, dd: H, window: H, flags: u32) -> i32 {
        gxffi::dd_set_cooperative_level(direct_draw(dd), window, flags);
        GX_OK
    }
    fn dd_create_surface(&mut self, dd: H, desc: &SurfaceDesc) -> (i32, H) {
        status(gxffi::dd_create_surface(direct_draw(dd), &surface_desc_c(desc)), surface_h)
    }
    fn dd_get_available_vid_mem(&mut self, _dd: H, _caps: u32) -> (i32, u32, u32) {
        let (total, free) = gxffi::dd_get_available_vid_mem();
        (GX_OK, total, free)
    }
    fn dd_get_device_identifier(&mut self, _dd: H) -> (i32, Identifier) {
        let (text, vendor, device) = gxffi::dd_get_device_identifier();
        (GX_OK, Identifier { description: text.into_bytes().into_iter().take(511).collect(), vendor, device })
    }
    fn dd_test_cooperative_level(&mut self, _dd: H) -> i32 {
        GX_OK
    }
    fn dd_restore_all_surfaces(&mut self, _dd: H) -> i32 {
        GX_OK
    }
    fn dd_enum_devices(&mut self, _dd: H, f: &mut dyn FnMut(DevCaps) -> bool) -> i32 {
        let _ = f(device_caps());
        GX_OK
    }
    fn dd_create_device(&mut self, _dd: H, _iid: u32, target: H) -> (i32, H) {
        match surface_or_none(target) {
            Some(target) => (GX_OK, h_of(gxffi::dd_create_device(target).get())),
            None => (GXERR_INVALIDPARAMS, NULL),
        }
    }
    fn dd_create_vertex_buffer(&mut self, _dd: H, _caps: u32, fvf: u32, count: u32) -> (i32, H) {
        (GX_OK, h_of(gxffi::dd_create_vertex_buffer(fvf, count).get()))
    }
    fn device_release(&mut self, d: H) {
        gxffi::device_release(device(d));
    }
    fn device_get_caps(&mut self, _d: H) -> DevCaps {
        device_caps()
    }
    fn device_enum_texture_formats(&mut self, _d: H, f: &mut dyn FnMut(&PixelFormat) -> bool) -> i32 {
        gxffi::device_enum_texture_formats(|fmt| f(&pixel_format(fmt)));
        GX_OK
    }
    fn device_begin_scene(&mut self, _d: H) -> i32 {
        gxffi::device_begin_scene()
    }
    fn device_end_scene(&mut self, _d: H) -> i32 {
        GX_OK
    }
    fn device_set_render_target(&mut self, d: H, s: H) -> i32 {
        match surface_or_none(s) {
            Some(target) => gxffi::device_set_render_target(device(d), target),
            None => GXERR_INVALIDPARAMS,
        }
    }
    fn device_set_viewport(&mut self, d: H, v: &Viewport) -> i32 {
        let viewport = GxViewport {
            dwX: v.dwX,
            dwY: v.dwY,
            dwWidth: v.dwWidth,
            dwHeight: v.dwHeight,
            dvMinZ: v.dvMinZ,
            dvMaxZ: v.dvMaxZ,
        };
        gxffi::device_set_viewport(device(d), viewport);
        GX_OK
    }
    fn device_clear(&mut self, d: H, rect: IRect, flags: u32, color: u32, z: f32) -> i32 {
        gxffi::device_clear(device(d), Some(&[rect_c(rect)]), flags, color, z)
    }
    fn device_set_transform(&mut self, d: H, state: u32, m: &[f32; 16]) -> i32 {
        gxffi::device_set_transform(device(d), state, &GxMatrix { m: *m })
    }
    fn device_set_render_state(&mut self, d: H, state: u32, value: u32) -> i32 {
        gxffi::device_set_render_state(device(d), state, u64::from(value))
    }
    fn device_set_stage_state(&mut self, d: H, stage: u32, state: u32, value: u32) -> i32 {
        gxffi::device_set_stage_state(device(d), stage, state, u64::from(value))
    }
    fn device_validate(&mut self, _d: H) -> (i32, u32) {
        (GX_OK, 1)
    }
    fn release_surface(&mut self, s: GxSurface) {
        gxffi::surface_release(id(s));
    }
    fn attach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError> {
        GxError::check(gxffi::surface_add_attached(id(s), id(o)))
    }
    fn detach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError> {
        GxError::check(gxffi::surface_delete_attached(id(s), id(o)))
    }
    fn attached_surface(&mut self, s: GxSurface, caps: u32) -> Option<GxSurface> {
        gxffi::surface_get_attached(id(s), caps).map(gx_surface)
    }
    fn fill_surface(&mut self, s: GxSurface, rect: Option<IRect>, color: u32) -> Result<(), GxError> {
        GxError::check(gxffi::surface_blt(id(s), rect.map(win_rect), None, None, GXBLT_COLORFILL, color))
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
        GxError::check(gxffi::surface_blt(id(target), destination, Some(id(source)), source_rect, flags, 0))
    }
    fn flip_surface(&mut self, s: GxSurface, flags: u32) -> Result<(), GxError> {
        GxError::check(gxffi::surface_flip(id(s), flags))
    }
    fn lock_surface(&mut self, s: GxSurface) -> Result<SurfaceLock, GxError> {
        gxffi::surface_lock(id(s), None, 0)
            .map(|desc| SurfaceLock { memory: desc.lpSurface, pitch: desc.lPitch })
            .map_err(GxError)
    }
    fn unlock_surface(&mut self, s: GxSurface) -> Result<(), GxError> {
        GxError::check(gxffi::surface_unlock(id(s)))
    }
    fn set_surface_key(&mut self, s: GxSurface, color: u32) {
        gxffi::surface_set_color_key(id(s), Some(color));
    }
    fn restore_surface(&mut self, _s: GxSurface) -> Result<(), GxError> {
        Ok(())
    }
    fn create_surface(&mut self, dd: H, desc: &SurfaceDesc) -> Result<Option<GxSurface>, GxError> {
        gxffi::dd_create_surface(direct_draw(dd), &surface_desc_c(desc)).map(|s| Some(gx_surface(s))).map_err(GxError)
    }
    fn capture_state(&mut self) -> CaptureState {
        gxffi::capture_state()
    }
    fn set_capture_state(&mut self, state: CaptureState) {
        gxffi::set_capture_state(state);
    }
}

fn device_caps() -> DevCaps {
    let caps = gxffi::device_caps();
    DevCaps { dwDevCaps: caps.dwDevCaps, dwDeviceRenderBitDepth: caps.dwDeviceRenderBitDepth }
}

/// `GXDirectDrawEnumerateEx`.
pub(crate) unsafe fn direct_draw_enumerate(
    callback: unsafe extern "C" fn(*mut c_void, *mut c_char, *mut c_char, *mut c_void, *mut c_void) -> i32,
    context: *mut c_void,
) -> i32 {
    static PRIMARY_DISPLAY: u8 = 0;
    let mut description = *b"wgpu display\0";
    let mut name = *b"display\0";
    // SAFETY: the caller's contract: `callback` takes these for the one display
    unsafe {
        callback(
            NULL,
            description.as_mut_ptr().cast(),
            name.as_mut_ptr().cast(),
            context,
            (&raw const PRIMARY_DISPLAY).cast_mut().cast(),
        );
    }
    GX_OK
}
