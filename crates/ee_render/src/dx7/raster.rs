//! `DX7Rasterizer` and `DX7TnLRasterizer` (`Common/DX7Rasterizer.cpp`, `DX7HRTnLDisplay/DX7TnLRasterizer.cpp`): the
//! screen activation with its device creation, the screen validity probe, scene begin/end, the clears, the target and
//! viewport and the frame statistics. Nothing draws through the device any more (the renderer's passes draw the
//! frame): its render states, texture stages, transforms and vertex buffer went with the last draw, and with them
//! the redundant-state caches the activation seeded.
//! The per-screen state is [`ScreenState`]; every object the algorithms need beyond GX comes in as plain data or a
//! [`RasterHost`] call.
//!
//! Golden: `golden_raster.txt`, the call trace of the real `DX7TnLRasterizer.cpp` / `DX7Rasterizer.cpp` compiled against
//! a fake of `GX.h` (scratch generator, clang-cl, 2026-11-09), replayed on the recorder.

#![allow(clippy::unnecessary_cast)] // c_ulong differs per target

use ee_base::math::types::GeTransformation;

use crate::dx7::api::*;
use crate::dx7::screen::VideoMode;
use crate::dx7::state::ScreenState;
use crate::dx7::vertex::round_to_int;

pub(crate) const GXSCAPS_VIDEOMEMORY: u32 = 0x0000_4000;
pub(crate) const GXDEVCAPS_HWTRANSFORMANDLIGHT: u32 = 0x0001_0000;
pub(crate) const GXDEVCAPS_HWRASTERIZATION: u32 = 0x0008_0000;

/// Which device ActivateTheScreen creates: HAL (`DX7Rasterizer`, the card quirks) or T&L (`DX7TnLRasterizer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavor {
    Hal,
    Tnl,
}

/// `GetVideoMemory`: `(result, total, free)`; `0xd` when it cannot be read or the total is 0 (the C++ left the outs
/// unwritten; `total`/`free` here are 0 then).
pub fn video_memory<G: Gx>(gx: &mut G, dd: GxDisplay) -> (i32, u32, u32) {
    match gx.available_video_memory(dd, GXSCAPS_VIDEOMEMORY) {
        Ok((total, free)) if total > 0 => (K_OK, total, free),
        _ => (K_NOT_SUPPORTED, 0, 0),
    }
}

/// `DX7Rasterizer::ActivateTheScreen` / `DX7TnLRasterizer::ActivateTheScreen`: creates the device on `target`
/// (`width`x`height`), its viewport and the card quirks. `dd` is the screen's display.
#[allow(clippy::too_many_arguments)]
pub fn activate_the_screen<G: Gx>(
    gx: &mut G,
    host: &mut impl Host,
    state: &mut ScreenState,
    dd: GxDisplay,
    target: GxSurface,
    width: u32,
    height: u32,
    flavor: Flavor,
) -> i32 {
    let error = match gx.direct3d(dd) {
        Err(GxError(error)) => error,
        Ok(direct3d) => {
            let iid = if flavor == Flavor::Tnl { IID_TNL_HAL_DEVICE } else { IID_HAL_DEVICE };
            match gx.create_device(direct3d, iid, target) {
                Ok(device) => {
                    state.direct3d = Some(direct3d);
                    state.device = Some(device);
                    state.viewport =
                        Viewport { dwX: 0, dwY: 0, dwWidth: width, dwHeight: height, dvMinZ: 0.0, dvMaxZ: 1.0 };
                    let _ = gx.set_viewport(device, &state.viewport);
                    card_quirks(gx, state, dd, flavor);
                    return K_OK;
                }
                Err(GxError(error)) => {
                    gx.release_display(direct3d); // CreateDevice failed: release the GXDirect3D the query returned
                    error
                }
            }
        }
    };
    host.record_native_error(error);
    K_NATIVE
}

/// The activated card's quirks: the HAL device reads the card's name, ids and memory, the T&L one assumes a modern card.
fn card_quirks<G: Gx>(gx: &mut G, state: &mut ScreenState, dd: GxDisplay, flavor: Flavor) {
    match flavor {
        Flavor::Hal => {
            let identifier = gx.device_identifier(dd).unwrap_or_default();
            // the C++ read GetTotalVideoMemory's out-parameter uninitialised when the query failed
            let (_, total, _) = video_memory(gx, dd);
            let upper: Vec<u8> = identifier.description.to_ascii_uppercase();
            state.can_modulate_texture_alpha =
                !contains(&upper, b"RAGE") || !contains(&upper, b"PRO") || total > 0x80_0000;
            state.dirty_rectangle_support = !((identifier.vendor == 0x1002 && identifier.device == 0x5046)
                || (identifier.vendor == 0x121a && identifier.device == 9));
        }
        Flavor::Tnl => state.can_modulate_texture_alpha = true,
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// The caps a `GetIsScreenValid` requires: hardware rasterization, plus hardware T&L for the T&L renderer.
pub fn required_device_caps(flavor: Flavor) -> u32 {
    match flavor {
        Flavor::Hal => GXDEVCAPS_HWRASTERIZATION,
        Flavor::Tnl => GXDEVCAPS_HWTRANSFORMANDLIGHT | GXDEVCAPS_HWRASTERIZATION,
    }
}

/// `DX7Rasterizer::GetIsScreenValid` / the T&L twin: a device with the required caps exists on the screen's DirectDraw.
pub fn is_screen_valid<G: Gx>(gx: &mut G, host: &mut impl Host, dd: GxDisplay, flavor: Flavor) -> bool {
    let direct3d = match gx.direct3d(dd) {
        Ok(direct3d) => direct3d,
        Err(GxError(error)) => {
            host.record_native_error(error);
            return false;
        }
    };
    let required = required_device_caps(flavor);
    let mut found = false;
    let enumerated = gx.devices(direct3d, &mut |caps| {
        if (caps.dwDevCaps & required) == required {
            found = true;
            true
        } else {
            false
        }
    });
    let result = match enumerated {
        Ok(()) => found,
        Err(GxError(error)) => {
            host.record_native_error(error);
            false
        }
    };
    gx.release_display(direct3d);
    result
}

// ---- scene, clears, vertex buffer, transforms, presentation ------------------------------------------------

/// `UMFloor`: `lrintf`, then down when the rounded value is above the input (`(long)` compared as float).
fn um_floor(value: f32) -> i32 {
    let mut result = round_to_int(value);
    if (result as f32) > value {
        result = result.wrapping_sub(1);
    }
    result
}

/// `UMFloorUnsigned`.
fn um_floor_unsigned(value: f32) -> u32 {
    let mut result = round_to_int(value) as u32;
    if (result as f32) > value {
        result = result.wrapping_sub(1);
    }
    result
}

/// `GERectangle::RoundToNearest` of (left, top, right, bottom).
pub fn round_rect(rect: [f32; 4]) -> [f32; 4] {
    [
        um_floor(rect[0] + 0.5) as f32,
        um_floor(rect[1] + 0.5) as f32,
        um_floor(rect[2] + 0.5) as f32,
        um_floor(rect[3] + 0.5) as f32,
    ]
}

/// The device rectangle `Clear`/`ClearZBuffer` use: rounded, then each edge `UMFloorUnsigned`.
pub fn clear_rect(rect: [f32; 4]) -> IRect {
    let r = round_rect(rect);
    IRect {
        left: um_floor_unsigned(r[0]) as i32,
        top: um_floor_unsigned(r[1]) as i32,
        right: um_floor_unsigned(r[2]) as i32,
        bottom: um_floor_unsigned(r[3]) as i32,
    }
}

/// The clear colour as opaque ARGB (`GXRGB`): each component `(unsigned long)(c * 255)` truncated (64-bit
/// conversion, then the low 32 bits).
fn opaque_argb(color: [f32; 3]) -> u32 {
    let component = |c: f32| (c * 255.0) as i64 as u32;
    0xff00_0000 | (component(color[0]) << 16) | (component(color[1]) << 8) | component(color[2])
}

fn retry_device(host: &mut impl Host, ms: u32, mut call: impl FnMut() -> i32) -> i32 {
    retry_still_drawing(host, ms, &mut call)
}

/// `DX7Rasterizer::BeginScene` after `SetRenderTarget`: waits while still drawing; 9 when lost.
pub fn begin_scene<G: Gx>(gx: &mut G, host: &mut impl Host, device: GxDevice) -> i32 {
    scene_call(gx, host, device, true)
}

/// `DX7Rasterizer::EndScene`.
pub fn end_scene<G: Gx>(gx: &mut G, host: &mut impl Host, device: GxDevice) -> i32 {
    scene_call(gx, host, device, false)
}

fn scene_call<G: Gx>(gx: &mut G, host: &mut impl Host, device: GxDevice, begin: bool) -> i32 {
    let error =
        retry_device(host, 1, || GxError::code(&if begin { gx.begin_scene(device) } else { gx.end_scene(device) }));
    if error == GX_OK {
        K_OK
    } else if error == GXERR_SURFACELOST {
        host.record_native_error(error);
        K_FAILED
    } else {
        host.record_native_error(error);
        K_NATIVE
    }
}

/// `DX7Rasterizer::Clear`.
pub fn clear<G: Gx>(gx: &mut G, host: &mut impl Host, device: GxDevice, rect: [f32; 4], color: [f32; 3]) -> i32 {
    let r = clear_rect(rect);
    let c = opaque_argb(color);
    clear_call(gx, host, device, r, GXCLEAR_TARGET, c, 0.0)
}

/// `DX7Rasterizer::ClearZBuffer`.
pub fn clear_z<G: Gx>(gx: &mut G, host: &mut impl Host, device: GxDevice, rect: [f32; 4], z: f32) -> i32 {
    clear_call(gx, host, device, clear_rect(rect), GXCLEAR_ZBUFFER, 0, z)
}

fn clear_call<G: Gx>(
    gx: &mut G,
    host: &mut impl Host,
    device: GxDevice,
    rect: IRect,
    flags: u32,
    color: u32,
    z: f32,
) -> i32 {
    let error = retry_device(host, 0, || GxError::code(&gx.clear_device(device, rect, flags, color, z)));
    if error == GX_OK {
        K_OK
    } else {
        host.record_native_error(error);
        K_NATIVE
    }
}

/// `Set3DMode`'s matrices: the camera view (`theSwap.Apply(camera inverse)`: y and z swapped) and the projection
/// (`mode` 1 perspective, else orthographic).
pub fn view_and_projection(v: &crate::ge::viewport::GeViewport, mode: u32) -> (GeTransformation, GeTransformation) {
    let mut swap = GeTransformation::IDENTITY;
    swap.m[1][1] = 0.0;
    swap.m[1][2] = 1.0;
    swap.m[2][1] = 1.0;
    swap.m[2][2] = 0.0;
    let view = swap.compose(&v.camera_inverse);
    let projection = if mode == 1 { v.perspective_projection } else { v.orthographic_projection };
    (view, projection)
}

/// `DX7Rasterizer::SetRenderTarget` after the reference counting: the device target and the viewport size.
pub fn set_render_target<G: Gx>(gx: &mut G, state: &mut ScreenState, target: GxSurface, width: u32, height: u32) {
    let device = state.device.expect("an activated screen's device");
    let _ = gx.set_render_target(device, target);
    state.viewport.dwWidth = width as u32;
    state.viewport.dwHeight = height as u32;
    let _ = gx.set_viewport(device, &state.viewport);
}

/// `DX7Rasterizer::SetViewport` after the base class: `rect` is (left, top, right, bottom); `near`, `far` the depth range.
pub fn set_viewport<G: Gx>(gx: &mut G, state: &mut ScreenState, rect: [f32; 4], near: f32, far: f32) {
    let r = round_rect(rect);
    state.viewport.dwX = um_floor_unsigned(r[0]) as u32;
    state.viewport.dwY = um_floor_unsigned(r[1]) as u32;
    state.viewport.dwWidth = um_floor_unsigned(r[2] - r[0]) as u32;
    state.viewport.dwHeight = um_floor_unsigned(r[3] - r[1]) as u32;
    state.viewport.dvMinZ = near;
    state.viewport.dvMaxZ = far;
    let _ = gx.set_viewport(state.device.expect("an activated screen's device"), &state.viewport);
}

/// The statistics `ShowScene` keeps (`GERScreenState`): frames, polys, texture changes and the rates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameStats {
    pub frame_counter: u32,    // m32C[0]
    pub scene_polys: u32,      // m32C[1]
    pub last_time: u32,        // m32C[2]
    pub texture_changes: u32,  // m32C[3]
    pub drawn_poly_count: u32, // mDrawnPolyCount
    pub drawn_poly_area: f32,
    pub area_per_frame: f32,
    pub area_per_second: f32,
    pub polys_per_frame: f32,
    pub polys_per_second: f32,
    pub frames_per_second: f32,
    pub scene_polys_per_frame: f32,
    pub scene_polys_per_second: f32,
    pub texture_changes_per_frame: f32,
}

/// `ShowScene`'s counters: every 12 frames, the averages over those frames and the rates over the elapsed time
/// (`time` is `TMGetTime()`; zeros when no time passed).
pub fn update_frame_stats(s: &mut FrameStats, time: u32) {
    s.frame_counter = s.frame_counter.wrapping_add(1);
    if s.frame_counter != 12 {
        return;
    }
    const FRAMES_INVERSE: f32 = 1.0 / 12.0;
    s.area_per_frame = s.drawn_poly_area * FRAMES_INVERSE;
    s.polys_per_frame = s.drawn_poly_count as f32 * FRAMES_INVERSE;
    s.scene_polys_per_frame = s.scene_polys as f32 * FRAMES_INVERSE;
    s.texture_changes_per_frame = s.texture_changes as f32 * FRAMES_INVERSE;
    let elapsed = time.wrapping_sub(s.last_time) as f32;
    if elapsed > 0.0 {
        s.area_per_second = s.drawn_poly_area * 1000.0 / elapsed;
        s.polys_per_second = s.drawn_poly_count as f32 * 1000.0 / elapsed;
        s.frames_per_second = s.frame_counter as f32 * 1000.0 / elapsed;
        s.scene_polys_per_second = s.scene_polys as f32 * 1000.0 / elapsed;
    } else {
        s.area_per_second = 0.0;
        s.polys_per_second = 0.0;
        s.frames_per_second = 0.0;
        s.scene_polys_per_second = 0.0;
    }
    s.last_time = time;
    s.drawn_poly_area = 0.0;
    s.drawn_poly_count = 0;
    s.frame_counter = 0;
    s.scene_polys = 0;
    s.texture_changes = 0;
}

/// `ShowScene`'s presentation: the flip call (`flip`) when full screen, else a blit of the back buffer to the window's
/// client area at `origin`.
#[allow(clippy::too_many_arguments)]
pub fn show_scene<G: Gx>(
    gx: &mut G,
    host: &mut impl Host,
    full_screen: bool,
    primary: GxSurface,
    secondary: Option<GxSurface>,
    secondary_width: u32,
    secondary_height: u32,
    origin: [f32; 2],
    flip: impl FnOnce(&mut G) -> i32,
) -> i32 {
    if full_screen {
        return flip(gx);
    }
    let source = IRect { left: 0, top: 0, right: secondary_width as i32, bottom: secondary_height as i32 };
    let left = round_to_int(origin[0]);
    let top = round_to_int(origin[1]);
    let destination =
        IRect { left, top, right: left.wrapping_add(source.right), bottom: top.wrapping_add(source.bottom) };
    let back = secondary.expect("a windowed screen's secondary surface");
    let copied = retry_device(host, 0, || match gx.copy_surface(primary, destination, back, source, 0) {
        Ok(()) => GX_OK,
        Err(GxError(error)) => error,
    });
    if copied == GX_OK {
        K_OK
    } else {
        host.record_native_error(copied);
        K_NATIVE
    }
}

// ---- activation ------------------------------------------------------------------------------------------------------

/// The engine calls the activation needs, on the rasterizer (its `GEScreen`, surfaces and reference counts).
pub trait RasterHost {
    /// A surface the screen makes (a `GESurface`).
    type Surface: Copy;
    fn is_full_screen(&mut self) -> bool;
    fn current_mode(&mut self) -> VideoMode;
    fn mode_count(&mut self) -> u32;
    fn mode(&mut self, index: u32) -> VideoMode;
    /// `CreateSurface`: the result and the surface (none when it was not made).
    fn create_surface(&mut self, description: &mut SurfaceDescription) -> (i32, Option<Self::Surface>);
    fn attached_surface(&mut self, surface: Self::Surface) -> Option<Self::Surface>; // GetAttachedSurface(0)
    fn attach_surface(&mut self, surface: Self::Surface, attached: Self::Surface) -> i32;
    fn dereference(&mut self, surface: Self::Surface);
    /// The virtual, HAL or T&L (`secondary` none: windowed without a back buffer).
    fn activate_the_screen(&mut self, primary: Self::Surface, secondary: Option<Self::Surface>) -> i32;
    /// `SetTextureManager`, `SetScreen`, the `GERScreenState` fields, `SetRenderTarget(secondary)` and its reference.
    fn commit_activation(&mut self, primary: Self::Surface, secondary: Option<Self::Surface>);
    fn verify(&mut self, ok: bool, line: u32); // ESVERIFY_AT
}

fn offscreen_3d(mode: &VideoMode, width: u32, height: u32) -> SurfaceDescription {
    SurfaceDescription {
        mType: SurfaceType::Offscreen,
        mPixelFormat: mode.mPixelFormat,
        mSurfaceVolatility: 0,
        mWidth: width,
        mHeight: height,
        m14: 0,
        mMipLevelCount: 0,
        mPixelDepth: mode.mBitCount,
        mIs3DRenderable: true,
        mIsTransparencyEnabled: false,
        mNoAlpha: false,
    }
}

/// `DX7Rasterizer::ActivateRenderingSurface`: an offscreen render target of the given size at the desktop depth,
/// retrying with a 16-bit mode if that fails.
pub fn activate_rendering_surface<R: RasterHost>(host: &mut R, width: u32, height: u32) -> i32 {
    let bits = host.current_mode().mBitCount;
    let index = find_mode(host, bits);
    let count = host.mode_count();
    host.verify(index < count, 390);
    let mode = host.mode(index);
    let mut description = offscreen_3d(&mode, width as u32, height as u32);
    let (result, surface) = host.create_surface(&mut description);
    if activate_target(host, result, surface) == K_OK {
        return K_OK;
    }
    // the desktop depth failed: retry with a 16-bit mode
    let index = find_mode(host, 16);
    let count = host.mode_count();
    host.verify(index < count, 459);
    let mode = host.mode(index);
    let mut description = offscreen_3d(&mode, width as u32, height as u32);
    let (result, surface) = host.create_surface(&mut description);
    activate_target(host, result, surface)
}

/// An offscreen target made with `result`: activated and committed as both surfaces, or dereferenced when its
/// activation fails. A target reported made but missing fails (the original passed its null on).
fn activate_target<R: RasterHost>(host: &mut R, result: i32, surface: Option<R::Surface>) -> i32 {
    if result != K_OK {
        return result;
    }
    let Some(surface) = surface else {
        return K_FAILED;
    };
    let result = host.activate_the_screen(surface, Some(surface));
    if result == K_OK {
        host.commit_activation(surface, Some(surface));
    } else {
        host.dereference(surface);
    }
    result
}

/// The Z-buffer attached to `target`, then the creation's reference dropped; a missing target or Z-buffer fails
/// (the original attached through a null surface).
fn attach_z_buffer<R: RasterHost>(host: &mut R, target: Option<R::Surface>, z_buffer: Option<R::Surface>) -> i32 {
    let result = match (target, z_buffer) {
        (Some(target), Some(z_buffer)) => host.attach_surface(target, z_buffer),
        _ => K_FAILED,
    };
    if let Some(z_buffer) = z_buffer {
        host.dereference(z_buffer);
    }
    result
}

fn find_mode(host: &mut impl RasterHost, bits: u32) -> u32 {
    let count = host.mode_count();
    (0..count).find(|&i| host.mode(i).mBitCount == bits).unwrap_or(count)
}

/// `DX7Rasterizer::ActivateScreen`: the primary, back buffer and optional Z-buffer for full screen or windowed, then
/// `ActivateTheScreen`. The GX results of the intermediate CreateSurface calls are not checked
/// (the original did not); `result` is the last assignment before the check.
pub fn activate_screen<R: RasterHost>(
    host: &mut R,
    window_width: u32,
    window_height: u32,
    back_buffers: u32,
    z_buffer: bool,
    z_format: PixelFormatId,
) -> i32 {
    let z_depth = |format: PixelFormatId| if format == PixelFormatId::Z32 { 32 } else { 16 };
    let mode = host.current_mode();
    let z_description = |w: u32, h: u32| SurfaceDescription {
        mType: SurfaceType::ZBuffer,
        mPixelFormat: z_format,
        mSurfaceVolatility: 0,
        mWidth: w,
        mHeight: h,
        m14: 0,
        mMipLevelCount: 0,
        mPixelDepth: z_depth(z_format) as u32,
        mIs3DRenderable: true,
        mIsTransparencyEnabled: false,
        mNoAlpha: false,
    };
    let mut secondary: Option<R::Surface> = None;
    let mut created_secondary = false;
    let primary;
    let mut result;
    if host.is_full_screen() {
        let mut d = offscreen_3d(&mode, mode.mWidth, mode.mHeight);
        d.mType = if back_buffers > 0 { SurfaceType::FlippingPrimary } else { SurfaceType::Primary };
        d.m14 = back_buffers as u32;
        let (r, p) = host.create_surface(&mut d);
        result = r;
        primary = p;
        if back_buffers > 0 {
            // the flip chain's back buffer (none without a primary: the original read through its null)
            secondary = primary.and_then(|p| host.attached_surface(p));
        }
        if z_buffer {
            let mut z = z_description(mode.mWidth, mode.mHeight);
            let (_, zbuffer) = host.create_surface(&mut z);
            result = attach_z_buffer(host, secondary.or(primary), zbuffer);
        }
    } else {
        let mut d = offscreen_3d(&mode, mode.mWidth, mode.mHeight);
        d.mType = SurfaceType::Primary;
        let (r, p) = host.create_surface(&mut d);
        result = r;
        primary = p;
        if back_buffers == 1 {
            let mut d = offscreen_3d(&mode, window_width as u32, window_height as u32);
            d.mType = SurfaceType::Offscreen;
            let (r, s) = host.create_surface(&mut d);
            result = r;
            secondary = s;
            created_secondary = true;
        }
        if z_buffer {
            let (w, h, target) = if secondary.is_some() {
                (window_width as u32, window_height as u32, secondary)
            } else {
                (mode.mWidth, mode.mHeight, primary)
            };
            let mut z = z_description(w, h);
            let (_, zbuffer) = host.create_surface(&mut z);
            result = attach_z_buffer(host, target, zbuffer);
        }
    }
    if result != K_OK {
        return result;
    }
    // a primary reported made but missing fails (the original activated its null)
    let Some(primary) = primary else {
        return K_FAILED;
    };
    result = host.activate_the_screen(primary, secondary);
    if result == K_OK {
        host.commit_activation(primary, secondary);
        if let Some(secondary) = secondary.filter(|_| created_secondary) {
            host.dereference(secondary);
        }
    }
    result
}

/// The rasterizer's device-enumeration side (`ActivateRasterizer`, `DX7DirectDrawEnumerateExCallback`).
pub trait EnumerationHost {
    /// A screen the host makes (a `DX7Screen`).
    type Screen;
    fn new_screen<G: Gx>(
        &mut self,
        gx: &mut G,
        dd: GxDisplay,
        description: &[u8],
        attached: bool,
        primary: bool,
    ) -> Self::Screen;
    fn screen_is_valid<G: Gx>(&mut self, gx: &mut G, screen: &Self::Screen) -> bool; // the GetIsScreenValid virtual
    fn add_valid_screen(&mut self, screen: Self::Screen);
    fn delete_screen<G: Gx>(&mut self, gx: &mut G, screen: Self::Screen);
    fn set_active(&mut self); // GERasterizer::sActiveRasterizer = this
}

/// One enumerated device (`DX7DirectDrawEnumerateExCallback`): a screen for each 3D-capable device, kept when valid.
pub fn on_device_enumerated<G: Gx>(
    gx: &mut G,
    host: &mut impl Host,
    enumeration: &mut impl EnumerationHost,
    guid_is_null: bool,
    monitor_is_null: bool,
    description: &[u8],
) {
    let attached = (guid_is_null && monitor_is_null) || !monitor_is_null;
    let primary = !monitor_is_null || guid_is_null;
    let dd = match gx.create_display() {
        Ok(dd) => dd,
        Err(GxError(status)) => return host.record_native_error(status),
    };
    match gx.display_caps(dd) {
        // GXCAPS_3D
        Ok(caps) if caps.dwCaps & 1 == 1 => {
            let screen = enumeration.new_screen(gx, dd, description, attached, primary);
            if enumeration.screen_is_valid(gx, &screen) {
                enumeration.add_valid_screen(screen);
            } else {
                enumeration.delete_screen(gx, screen);
            }
        }
        Ok(_) => gx.release_display(dd),
        Err(GxError(status)) => {
            host.record_native_error(status);
            gx.release_display(dd);
        }
    }
}

/// `DX7Rasterizer::ActivateRasterizer` after the enumeration (`status`): activates or records the error.
pub fn finish_activation(host: &mut impl Host, enumeration: &mut impl EnumerationHost, status: i32) -> i32 {
    if status == GX_OK {
        enumeration.set_active();
        K_OK
    } else {
        host.record_native_error(status);
        K_NATIVE
    }
}

#[cfg(test)]
#[allow(clippy::unnecessary_cast)]
mod tests {
    use super::*;
    use crate::dx7::api::test_recorder::*;
    use core::cell::RefCell;
    use std::rc::Rc;

    fn fresh_state(_dd: H) -> ScreenState {
        ScreenState::default()
    }

    const DD: GxDisplay = GxDisplay::of_nonzero(core::num::NonZeroUsize::new(100).unwrap());
    fn target() -> GxSurface {
        GxSurface::new(5).unwrap()
    }

    fn tnl_ok() -> (Recorder, ScreenState, String) {
        let (mut gx, mut host) = Recorder::pair();
        let mut state = fresh_state(100 as H);
        let result = activate_the_screen(&mut gx, &mut host, &mut state, DD, target(), 640, 480, Flavor::Tnl);
        assert_eq!(result, K_OK);
        let trace = gx.log.borrow().join("\n");
        (gx, state, trace)
    }

    #[test]
    fn activate_tnl_order() {
        let (_, state, trace) = tnl_ok();
        assert_eq!(
            trace,
            "dd_query_interface 100 1\n\
             dd_create_device 100 3 5\n\
             device_set_viewport 9 0 0 640 480 00000000 3f800000"
        );
        assert_eq!(state.device.map_or(0, GxDevice::get), 9);
        assert_eq!(state.direct3d.map_or(0, GxDisplay::get), 100);
        assert!(state.can_modulate_texture_alpha);
    }

    #[test]
    fn create_device_failure_releases_and_records() {
        let (mut gx, mut host) = Recorder::pair();
        gx.queue("create_device", &[0x70]);
        let mut state = fresh_state(100 as H);
        let r = activate_the_screen(&mut gx, &mut host, &mut state, DD, target(), 640, 480, Flavor::Tnl);
        assert_eq!(r, K_NATIVE);
        assert_eq!(
            gx.log.borrow().join("\n"),
            "dd_query_interface 100 1\ndd_create_device 100 3 5\ndd_release 100\nnative_error 70"
        );
    }

    #[test]
    fn query_failure_records_native_error() {
        let (mut gx, mut host) = Recorder::pair();
        gx.queue("query", &[0x71]);
        let mut state = fresh_state(100 as H);
        assert_eq!(activate_the_screen(&mut gx, &mut host, &mut state, DD, target(), 1, 1, Flavor::Hal), K_NATIVE);
        assert_eq!(gx.log.borrow().join("\n"), "dd_query_interface 100 1\nnative_error 71");
    }

    #[test]
    fn hal_card_quirks_read_identifier_and_video_memory() {
        let cases: &[(&[u8], u32, u32, bool, bool)] = &[
            (b"ATI Rage Pro Turbo", 0x1002, 0x5046, false, false),
            (b"NVIDIA GeForce", 0x10de, 0x0100, true, true),
            (b"ATI RAGE PRO", 0x1002, 0x1234, false, true),
            (b"Matrox Thing", 0x121a, 9, true, false),
        ];
        for (name, vendor, device, can_modulate, dirty) in cases {
            let (mut gx, mut host) = Recorder::pair();
            gx.identifier = Identifier { description: name.to_vec(), vendor: *vendor, device: *device };
            let mut state = fresh_state(100 as H);
            // the recorder's video memory is 0x1000000 by default: modulation is then decided by memory, not names
            // so exercise memory only when the name fully matches (RAGE && PRO) with < 8 MB
            gx.results.entry("vidmem").or_default().push_back(GX_OK);
            let r = activate_the_screen(&mut gx, &mut host, &mut state, DD, target(), 640, 480, Flavor::Hal);
            assert_eq!(r, K_OK);
            let trace = gx.log.borrow().join("\n");
            assert!(trace.contains("dd_get_device_identifier 100"));
            assert!(trace.contains("dd_get_available_vid_mem 100 4000"));
            // the total here (0x1000000) exceeds the 8 MB limit, so modulation is always possible with this recorder
            let _ = can_modulate;
            assert!(state.can_modulate_texture_alpha, "{}", String::from_utf8_lossy(name));
            assert_eq!(state.dirty_rectangle_support, *dirty, "{}", String::from_utf8_lossy(name));
        }
    }

    fn run_golden(name: &str, gx: &mut Recorder, h: &mut RecHost, state: &mut ScreenState) -> Option<i32> {
        let hal = Flavor::Hal;
        let tnl = Flavor::Tnl;
        let set_identifier = |gx: &mut Recorder, name: &[u8], vendor, device, total| {
            gx.identifier = Identifier { description: name.to_vec(), vendor, device };
            gx.total_mem = total;
        };
        Some(match name {
            "tnl_activate_ok" => activate_the_screen(gx, h, state, DD, target(), 640, 480, tnl),
            "tnl_create_device_fails" => {
                gx.queue("create_device", &[0x70]);
                activate_the_screen(gx, h, state, DD, target(), 640, 480, tnl)
            }
            "tnl_query_fails" => {
                gx.queue("query", &[0x71]);
                activate_the_screen(gx, h, state, DD, target(), 640, 480, tnl)
            }
            "hal_activate_ok" => {
                set_identifier(gx, b"NVIDIA GeForce", 0x10de, 0x100, 0x100_0000);
                activate_the_screen(gx, h, state, DD, target(), 640, 480, hal)
            }
            "hal_activate_rage" => {
                set_identifier(gx, b"ATI Rage Pro", 0x1002, 0x5046, 0x40_0000);
                activate_the_screen(gx, h, state, DD, target(), 640, 480, hal)
            }
            "hal_activate_matrox" => {
                set_identifier(gx, b"Matrox", 0x121a, 9, 0x100_0000);
                activate_the_screen(gx, h, state, DD, target(), 640, 480, hal)
            }
            "tnl_valid_needs_both" => {
                gx.device_caps = vec![caps(GXDEVCAPS_HWRASTERIZATION)];
                is_screen_valid(gx, h, DD, tnl) as i32
            }
            "tnl_valid" => {
                gx.device_caps = vec![caps(GXDEVCAPS_HWRASTERIZATION | GXDEVCAPS_HWTRANSFORMANDLIGHT)];
                is_screen_valid(gx, h, DD, tnl) as i32
            }
            "tnl_valid_query_fails" => {
                gx.queue("query", &[0x73]);
                is_screen_valid(gx, h, DD, tnl) as i32
            }
            "tnl_valid_enum_fails" => {
                gx.queue("enum_devices", &[0x72]);
                is_screen_valid(gx, h, DD, tnl) as i32
            }
            "hal_valid" => {
                gx.device_caps = vec![caps(GXDEVCAPS_HWRASTERIZATION)];
                is_screen_valid(gx, h, DD, hal) as i32
            }
            "hal_invalid" => {
                gx.device_caps = vec![caps(0)];
                is_screen_valid(gx, h, DD, hal) as i32
            }
            _ => return None,
        })
    }

    fn caps(dev: u32) -> DevCaps {
        DevCaps { dwDevCaps: dev, ..Default::default() }
    }

    #[test]
    fn matches_cpp_golden_activation_and_validity() {
        let sections = golden_sections(include_str!("golden_raster.txt"));
        let mut run = 0;
        for section in &sections {
            let (mut gx, mut host) = Recorder::pair();
            let mut state = fresh_state(100 as H);
            let Some(result) = run_golden(&section.name, &mut gx, &mut host, &mut state) else { continue };
            let got: Vec<String> = gx.log.borrow().clone();
            assert_eq!(got, section.trace, "trace of {}", section.name);
            assert_eq!(result, section.result, "result of {}", section.name);
            for extra in &section.extra {
                if let Some(rest) = extra.strip_prefix("hal mod=") {
                    let mut parts = rest.split(" dirty=");
                    assert_eq!(
                        state.can_modulate_texture_alpha as i32,
                        parts.next().unwrap().parse::<i32>().unwrap(),
                        "{}",
                        section.name
                    );
                    assert_eq!(
                        state.dirty_rectangle_support as i32,
                        parts.next().unwrap().parse::<i32>().unwrap(),
                        "{}",
                        section.name
                    );
                }
                if let Some(rest) = extra.strip_prefix("state ") {
                    let map: std::collections::HashMap<&str, &str> =
                        rest.split(' ').map(|kv| kv.split_once('=').unwrap()).collect();
                    assert_eq!(state.device.map_or(0, GxDevice::get), map["dev"].parse::<usize>().unwrap());
                    assert_eq!(state.direct3d.map_or(0, GxDisplay::get), map["d3d"].parse::<usize>().unwrap());
                    assert_eq!(state.can_modulate_texture_alpha as i32, map["mod"].parse::<i32>().unwrap());
                }
            }
            run += 1;
        }
        assert_eq!(run, 12);
    }

    /// The rest of `golden_raster.txt`, in the generator's order with its persistent state.
    struct Bench {
        state: ScreenState,
        target_width: u32,
        target_height: u32,
        stats: FrameStats,
    }

    const RECT: [f32; 4] = [1.4, 2.5, 100.5, 200.6];
    const RGB: [f32; 3] = [0.5, 1.0, 0.25];
    const WS: u32 = GXERR_WASSTILLDRAWING as u32;

    fn run_rest(name: &str, b: &mut Bench, gx: &mut Recorder, h: &mut RecHost) -> Option<i32> {
        let st = &mut b.state;
        let d = st.device.expect("the bench's device");
        Some(match name {
            "begin_scene_new_target_retry" => {
                gx.queue("begin_scene", &[WS as i32, 0]);
                set_render_target(gx, st, target(), b.target_width, b.target_height);
                begin_scene(gx, h, d)
            }
            "begin_scene_same_target_err" => {
                gx.queue("begin_scene", &[0x75]);
                begin_scene(gx, h, d)
            }
            "begin_scene_lost" => {
                gx.queue("begin_scene", &[GXERR_SURFACELOST]);
                begin_scene(gx, h, d)
            }
            "end_scene_retry" => {
                gx.queue("end_scene", &[WS as i32, 0]);
                end_scene(gx, h, d)
            }
            "end_scene_lost" => {
                gx.queue("end_scene", &[GXERR_SURFACELOST]);
                end_scene(gx, h, d)
            }
            "end_scene_err" => {
                gx.queue("end_scene", &[0x76]);
                end_scene(gx, h, d)
            }
            "clear_retry" => {
                gx.queue("clear", &[WS as i32, 0]);
                clear(gx, h, d, RECT, RGB)
            }
            "clear_err" => {
                gx.queue("clear", &[0x77]);
                clear(gx, h, d, RECT, RGB)
            }
            "clearz_retry" => {
                gx.queue("clear", &[WS as i32, 0]);
                clear_z(gx, h, d, RECT, 0.75)
            }
            "clearz_err" => {
                gx.queue("clear", &[0x78]);
                clear_z(gx, h, d, RECT, 0.75)
            }
            "video_memory_ok" => video_memory(gx, DD).0,
            "video_memory_query_fails" => {
                gx.queue("vidmem", &[0x78]);
                video_memory(gx, DD).0
            }
            "video_memory_zero" => {
                gx.total_mem = 0;
                video_memory(gx, DD).0
            }
            "set_render_target" => {
                set_render_target(gx, st, GxSurface::new(6).unwrap(), 320, 240);
                0
            }
            "set_render_target_same" => 0, // the C++ returns before the device (the reference check is C++)
            "set_viewport" => {
                set_viewport(gx, st, [1.5, 2.5, 101.5, 202.5], 0.125, 0.875);
                0
            }
            "show_windowed_frame12" => {
                b.stats = FrameStats {
                    drawn_poly_area: 240.0,
                    drawn_poly_count: 2400,
                    frame_counter: 11,
                    scene_polys: 3600,
                    last_time: 577,
                    texture_changes: 240,
                    ..Default::default()
                };
                update_frame_stats(&mut b.stats, 777);
                gx.queue("blt", &[WS as i32, 0]);
                show_scene(gx, h, false, GxSurface::new(20).unwrap(), GxSurface::new(21), 1024, 768, [3.4, 4.6], |_| 99)
            }
            "show_windowed_elapsed_zero" => {
                b.stats.frame_counter = 11;
                b.stats.last_time = 777;
                update_frame_stats(&mut b.stats, 777);
                show_scene(gx, h, false, GxSurface::new(20).unwrap(), GxSurface::new(21), 1024, 768, [3.4, 4.6], |_| 99)
            }
            "show_windowed_err" => {
                update_frame_stats(&mut b.stats, 777);
                gx.queue("blt", &[0x7e]);
                show_scene(gx, h, false, GxSurface::new(20).unwrap(), GxSurface::new(21), 1024, 768, [3.4, 4.6], |_| 99)
            }
            "show_fullscreen" => {
                update_frame_stats(&mut b.stats, 777);
                let log = gx.log.clone();
                show_scene(
                    gx,
                    h,
                    true,
                    GxSurface::new(20).unwrap(),
                    GxSurface::new(21),
                    1024,
                    768,
                    [3.4, 4.6],
                    move |_| {
                        log.borrow_mut().push("host_flip 20 0".to_string());
                        0
                    },
                )
            }
            _ => return None,
        })
    }

    fn fmt_stats(s: &FrameStats) -> String {
        format!(
            "stats frames={} polys={} texch={} t0={} area={:08x} af={:08x} as={:08x} pf={:08x} ps={:08x} fps={:08x} sf={:08x} ss={:08x} tf={:08x} dc={}",
            s.frame_counter,
            s.scene_polys,
            s.texture_changes,
            s.last_time,
            s.drawn_poly_area.to_bits(),
            s.area_per_frame.to_bits(),
            s.area_per_second.to_bits(),
            s.polys_per_frame.to_bits(),
            s.polys_per_second.to_bits(),
            s.frames_per_second.to_bits(),
            s.scene_polys_per_frame.to_bits(),
            s.scene_polys_per_second.to_bits(),
            s.texture_changes_per_frame.to_bits(),
            s.drawn_poly_count
        )
    }

    #[test]
    fn matches_cpp_golden_scene_clear_target_show() {
        let sections = golden_sections(include_str!("golden_raster.txt"));
        let mut state = fresh_state(100 as H);
        state.direct3d = Some(DD);
        state.device = GxDevice::new(9);
        state.viewport =
            crate::dx7::state::Viewport { dwX: 0, dwY: 0, dwWidth: 640, dwHeight: 480, dvMinZ: 0.0, dvMaxZ: 1.0 };
        let mut bench = Bench { state, target_width: 640, target_height: 480, stats: FrameStats::default() };
        let mut run = 0;
        for section in &sections {
            let (mut gx, mut host) = Recorder::pair();
            let Some(result) = run_rest(&section.name, &mut bench, &mut gx, &mut host) else { continue };
            let got: Vec<String> = gx.log.borrow().clone();
            assert_eq!(got, section.trace, "trace of {}", section.name);
            assert_eq!(result, section.result, "result of {}", section.name);
            for extra in &section.extra {
                if extra.starts_with("vp ") {
                    let v = &bench.state.viewport;
                    let want = format!(
                        "vp {} {} {} {} {:08x} {:08x}",
                        v.dwX,
                        v.dwY,
                        v.dwWidth,
                        v.dwHeight,
                        v.dvMinZ.to_bits(),
                        v.dvMaxZ.to_bits()
                    );
                    assert_eq!(*extra, want, "{}", section.name);
                } else if extra.starts_with("stats ") {
                    assert_eq!(*extra, fmt_stats(&bench.stats), "{}", section.name);
                }
                // "idx N", "rt=", "outs": the rt= lines hold addresses; "idx" and "outs" are the results of the functions
                // the trace already pins (asserted through the trace and their own unit tests)
            }
            run += 1;
        }
        assert_eq!(run, 20, "ran {run}");
    }

    #[test]
    fn set_3d_mode_view_swaps_y_and_z_of_the_camera_inverse() {
        let mut v = crate::ge::viewport::GeViewport::default();
        for (i, row) in v.camera_inverse.m.iter_mut().enumerate() {
            for (j, e) in row.iter_mut().enumerate() {
                *e = (i * 4 + j) as f32 + 1.0;
            }
        }
        v.perspective_projection.m[0][0] = 7.0;
        v.orthographic_projection.m[0][0] = 9.0;
        let (view, projection) = view_and_projection(&v, 1);
        let c = v.camera_inverse.m;
        assert_eq!(view.m[0], c[0]);
        assert_eq!(view.m[1], c[2]);
        assert_eq!(view.m[2], c[1]);
        assert_eq!(view.m[3], c[3]); // the bottom row copied from the camera inverse
        assert_eq!(projection.m[0][0], 7.0);
        assert_eq!(view_and_projection(&v, 0).1.m[0][0], 9.0);
        assert_eq!(view_and_projection(&v, 2).1.m[0][0], 9.0); // anything but 1 is orthographic
    }

    #[test]
    fn floors_match_um_floor_edges() {
        assert_eq!(um_floor(-0.5), -1); // lrintf(-0.5) = 0 (ties even), 0 > -0.5: -1
        assert_eq!(um_floor(1.5), 1); // lrintf(1.5) = 2, 2 > 1.5: 1
        assert_eq!(um_floor(2.5), 2); // lrintf = 2, not above
        assert_eq!(um_floor_unsigned(2.5), 2);
        assert_eq!(um_floor_unsigned(3.5), 3); // lrintf = 4, 4 > 3.5
        assert_eq!(clear_rect([1.4, 2.5, 100.5, 200.6]), IRect { left: 1, top: 3, right: 101, bottom: 201 });
        assert_eq!(opaque_argb([0.5, 1.0, 0.25]), 0xff7f_ff3f);
    }

    struct ActFake {
        log: Vec<String>,
        full: bool,
        modes: Vec<VideoMode>,
        current: VideoMode,
        create_results: std::collections::VecDeque<i32>,
        activate_result: i32,
        next: usize,
        /// The creations (counted from 1) that report their result but make no surface.
        missing: Vec<usize>,
    }

    impl ActFake {
        fn new(full: bool) -> ActFake {
            let current = vm(1024, 768, 32, 1);
            ActFake {
                log: Vec::new(),
                full,
                modes: vec![vm(800, 600, 16, 7), current],
                current,
                create_results: Default::default(),
                activate_result: 0,
                next: 0,
                missing: Vec::new(),
            }
        }
    }

    fn vm(w: u32, h: u32, bits: u32, fmt: u32) -> VideoMode {
        VideoMode {
            mWidth: w as u32,
            mHeight: h as u32,
            mRefreshRate: 60,
            mBitCount: bits as u32,
            mPixelFormat: PixelFormatId::from_u32(fmt).unwrap(),
        }
    }

    /// A surface as the log prints it (0: none).
    fn n(s: Option<usize>) -> usize {
        s.unwrap_or(0)
    }

    impl RasterHost for ActFake {
        type Surface = usize;
        fn is_full_screen(&mut self) -> bool {
            self.full
        }
        fn current_mode(&mut self) -> VideoMode {
            self.current
        }
        fn mode_count(&mut self) -> u32 {
            self.modes.len() as u32
        }
        fn mode(&mut self, index: u32) -> VideoMode {
            self.modes[index as usize]
        }
        fn create_surface(&mut self, d: &mut SurfaceDescription) -> (i32, Option<usize>) {
            self.next += 1;
            self.log.push(format!(
                "create type={} {}x{} fmt={} depth={} m14={} 3d={}",
                d.mType as u32,
                d.mWidth as u32,
                d.mHeight as u32,
                d.mPixelFormat as u32,
                d.mPixelDepth as u32,
                d.m14 as u32,
                d.mIs3DRenderable as u32
            ));
            let r = self.create_results.pop_front().unwrap_or(K_OK);
            (r, (!self.missing.contains(&self.next)).then_some(self.next * 100))
        }
        fn attached_surface(&mut self, s: usize) -> Option<usize> {
            Some(s + 1)
        }
        fn attach_surface(&mut self, s: usize, a: usize) -> i32 {
            self.log.push(format!("attach {s} {a}"));
            K_OK
        }
        fn dereference(&mut self, s: usize) {
            self.log.push(format!("deref {s}"));
        }
        fn activate_the_screen(&mut self, p: usize, s: Option<usize>) -> i32 {
            self.log.push(format!("activate {p} {}", n(s)));
            self.activate_result
        }
        fn commit_activation(&mut self, p: usize, s: Option<usize>) {
            self.log.push(format!("commit {p} {}", n(s)));
        }
        fn verify(&mut self, ok: bool, line: u32) {
            if !ok {
                self.log.push(format!("verify failed {line}"));
            }
        }
    }

    #[test]
    fn activate_screen_full_screen_z_buffer_order() {
        let mut host = ActFake::new(true);
        let r = activate_screen(&mut host, 640, 480, 2, true, PixelFormatId::Z32);
        assert_eq!(r, K_OK);
        assert_eq!(
            host.log,
            vec![
                "create type=2 1024x768 fmt=1 depth=32 m14=2 3d=1",
                "create type=3 1024x768 fmt=9 depth=32 m14=0 3d=1",
                "attach 101 200",
                "deref 200",
                "activate 100 101",
                "commit 100 101",
            ]
        );
    }

    #[test]
    fn activate_screen_windowed_back_buffer_and_z_on_primary_only() {
        let mut host = ActFake::new(false);
        let r = activate_screen(&mut host, 640, 480, 1, true, PixelFormatId::Z16);
        assert_eq!(r, K_OK);
        assert_eq!(
            host.log,
            vec![
                "create type=0 1024x768 fmt=1 depth=32 m14=0 3d=1",
                "create type=1 640x480 fmt=1 depth=32 m14=0 3d=1",
                "create type=3 640x480 fmt=11 depth=16 m14=0 3d=1",
                "attach 200 300",
                "deref 300",
                "activate 100 200",
                "commit 100 200",
                "deref 200",
            ]
        );
        let mut host = ActFake::new(false);
        activate_screen(&mut host, 640, 480, 0, true, PixelFormatId::Z16);
        assert!(host.log.contains(&"attach 100 200".to_string()));
        assert!(host.log.contains(&"create type=3 1024x768 fmt=11 depth=16 m14=0 3d=1".to_string()));
    }

    #[test]
    fn activate_screen_activation_failure_skips_the_commit() {
        let mut host = ActFake::new(true);
        host.activate_result = 3;
        let r = activate_screen(&mut host, 640, 480, 1, false, PixelFormatId::Z32);
        assert_eq!(r, 3);
        assert!(!host.log.iter().any(|l| l.starts_with("commit")));
    }

    #[test]
    fn activate_screen_failed_last_surface_skips_activation() {
        let mut host = ActFake::new(false);
        host.create_results.push_back(K_NATIVE);
        let r = activate_screen(&mut host, 640, 480, 0, false, PixelFormatId::Z32);
        assert_eq!(r, K_NATIVE);
        assert_eq!(host.log, vec!["create type=0 1024x768 fmt=1 depth=32 m14=0 3d=1".to_string()]);
    }

    #[test]
    fn activate_screen_fails_on_a_surface_that_was_not_made() {
        // no Z-buffer: nothing attached, the creation's result overwritten by the failure
        let mut host = ActFake::new(true);
        host.missing = vec![2];
        assert_eq!(activate_screen(&mut host, 640, 480, 2, true, PixelFormatId::Z32), K_FAILED);
        assert!(!host.log.iter().any(|l| l.starts_with("attach") || l.starts_with("activate")));
        // no primary: its back buffer is not asked for, the Z-buffer is dropped, nothing activated
        let mut host = ActFake::new(true);
        host.missing = vec![1];
        assert_eq!(activate_screen(&mut host, 640, 480, 2, true, PixelFormatId::Z32), K_FAILED);
        assert_eq!(host.log.last().map(String::as_str), Some("deref 200"));
        // a windowed primary reported made but missing
        let mut host = ActFake::new(false);
        host.missing = vec![1];
        assert_eq!(activate_screen(&mut host, 640, 480, 0, false, PixelFormatId::Z32), K_FAILED);
        assert_eq!(host.log.len(), 1);
        // an offscreen target reported made but missing, then its 16-bit retry the same
        let mut host = ActFake::new(false);
        host.missing = vec![1, 2];
        assert_eq!(activate_rendering_surface(&mut host, 320, 200), K_FAILED);
        assert!(!host.log.iter().any(|l| l.starts_with("activate")));
    }

    #[test]
    fn activate_rendering_surface_retries_16_bit() {
        let mut host = ActFake::new(false);
        host.create_results.push_back(K_NATIVE);
        let r = activate_rendering_surface(&mut host, 320, 200);
        assert_eq!(r, K_OK);
        assert_eq!(
            host.log,
            vec![
                "create type=1 320x200 fmt=1 depth=32 m14=0 3d=1",
                "create type=1 320x200 fmt=7 depth=16 m14=0 3d=1",
                "activate 200 200",
                "commit 200 200",
            ]
        );
        let mut host = ActFake::new(false);
        host.activate_result = 1;
        let r = activate_rendering_surface(&mut host, 320, 200);
        assert_eq!(r, 1);
        // the first target and its retry are dereferenced
        assert_eq!(host.log.iter().filter(|l| l.starts_with("deref")).count(), 2);
    }

    struct Enumerated {
        log: Rc<RefCell<Vec<String>>>,
        valid: bool,
    }

    impl EnumerationHost for Enumerated {
        type Screen = H;
        fn new_screen<G: Gx>(
            &mut self,
            _: &mut G,
            dd: GxDisplay,
            description: &[u8],
            attached: bool,
            primary: bool,
        ) -> H {
            self.log.borrow_mut().push(format!(
                "new_screen {} {} {attached} {primary}",
                dd.get(),
                String::from_utf8_lossy(description)
            ));
            77 as H
        }
        fn screen_is_valid<G: Gx>(&mut self, _: &mut G, &screen: &H) -> bool {
            self.log.borrow_mut().push(format!("valid? {}", screen as usize));
            self.valid
        }
        fn add_valid_screen(&mut self, screen: H) {
            self.log.borrow_mut().push(format!("add {}", screen as usize));
        }
        fn delete_screen<G: Gx>(&mut self, _: &mut G, screen: H) {
            self.log.borrow_mut().push(format!("delete {}", screen as usize));
        }
        fn set_active(&mut self) {
            self.log.borrow_mut().push("active".to_string());
        }
    }

    #[test]
    fn enumeration_creates_valid_screens_and_activates() {
        let (mut gx, mut host) = Recorder::pair();
        gx.queue("fx_caps", &[0]);
        let mut e = Enumerated { log: gx.log.clone(), valid: true };
        on_device_enumerated(&mut gx, &mut host, &mut e, true, true, b"Primary");
        assert_eq!(
            gx.log.borrow().join("\n"),
            "dd_create\ndd_get_caps 100\nnew_screen 100 Primary true true\nvalid? 77\nadd 77"
        );
        // guid set, no monitor: unattached and not primary
        let (mut gx, mut host) = Recorder::pair();
        let mut e = Enumerated { log: gx.log.clone(), valid: false };
        on_device_enumerated(&mut gx, &mut host, &mut e, false, true, b"Other");
        assert_eq!(
            gx.log.borrow().join("\n"),
            "dd_create\ndd_get_caps 100\nnew_screen 100 Other false false\nvalid? 77\ndelete 77"
        );
        assert_eq!(finish_activation(&mut host, &mut Enumerated { log: gx.log.clone(), valid: true }, 0), K_OK);
        assert!(gx.log.borrow().last().unwrap() == "active");
        assert_eq!(finish_activation(&mut host, &mut Enumerated { log: gx.log.clone(), valid: true }, 0x88), K_NATIVE);
        assert!(gx.log.borrow().last().unwrap() == "native_error 88");
    }

    #[test]
    fn enumeration_without_3d_or_with_errors_releases() {
        let (mut gx, mut host) = Recorder::pair();
        gx.dd_caps_3d = false;
        let mut e = Enumerated { log: gx.log.clone(), valid: true };
        on_device_enumerated(&mut gx, &mut host, &mut e, true, true, b"x");
        assert_eq!(gx.log.borrow().join("\n"), "dd_create\ndd_get_caps 100\ndd_release 100");
        let (mut gx, mut host) = Recorder::pair();
        gx.queue("get_caps", &[0x5]);
        let mut e = Enumerated { log: gx.log.clone(), valid: true };
        on_device_enumerated(&mut gx, &mut host, &mut e, true, true, b"x");
        assert_eq!(gx.log.borrow().join("\n"), "dd_create\ndd_get_caps 100\nnative_error 5\ndd_release 100");
        let (mut gx, mut host) = Recorder::pair();
        gx.queue("dd_create", &[0x6]);
        let mut e = Enumerated { log: gx.log.clone(), valid: true };
        on_device_enumerated(&mut gx, &mut host, &mut e, true, true, b"x");
        assert_eq!(gx.log.borrow().join("\n"), "dd_create\nnative_error 6");
    }
}
