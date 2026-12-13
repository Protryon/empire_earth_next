//! The graphics thread's and the mouse's calls on the GE objects, answered in Rust (LLE/UI round 12; were
//! EEGraphics.cpp's `ee_rtsgcpp_*`, `ee_rtsmcpp_*` and `ee_rtsmpcpp_*` shims, one statement each). Every one of those
//! objects forwards to its Rust object: a `GESurface` is `cppobj::CppSurface` (its `EeDx7Surface` and logical
//! members), a `GERasterizer` its `EeGeRasterizer` and `EeDx7Rasterizer` (`mRust`, `mDX7`: User Interface.cpp
//! asserts them), a `GEScreen` `cppobj::CppScreen`; the C++ inline member each shim called is the statement here.

use core::ffi::{c_char, c_void};

use ee_render::dx7::api::SurfaceDescription;
use ee_render::dx7::gx::{RawGx, RawHost};
use ee_render::dx7::rastobj::EeDx7Rasterizer;
use ee_render::dx7::scrobj::EeDx7Screen;
use ee_render::dx7::surfobj::{ee_dx7sf_copy_to, EeDx7Surface};
use ee_render::ge::cppobj::{CppScreen, CppSurface};

use crate::gamecpp::rast::{clear_rect, screen_clear_rect};
use ee_base::math::types::{Ge2DPoint, GeRectangle};
use ee_render::gfx::mouse_frame::EeGfxMouseSurfaces;

use super::mouse::{EeRtsVideoMode, TextureFile, TextureLookup};

/// A `GESurface*`'s object.
fn cs<'a>(surface: usize) -> &'a mut CppSurface {
    crate::gamecpp::records::at_head_mut(surface, 0)
}

/// A `GESurface*`'s Rust surface (`mDX7`).
pub(crate) fn sf(surface: usize) -> *mut EeDx7Surface {
    cs(surface).counted.rust.cast()
}

/// A `GESurface*`'s Rust surface reference.
fn sf_ref<'a>(surface: usize) -> &'a mut EeDx7Surface {
    crate::gamecpp::records::at_head_mut(sf(surface) as usize, 0)
}

/// A surface's description (`GetSurfaceDescription()`).
pub(crate) fn desc<'a>(surface: usize) -> &'a SurfaceDescription {
    &sf_ref(surface).desc
}

/// A `GEScreen*`'s object.
fn cpp_screen<'a>(screen: usize) -> &'a CppScreen {
    crate::gamecpp::records::at_head_mut(screen, 0)
}

/// A `GEScreen*`'s Rust screen (`mDX7`).
pub(crate) fn screen_dx7(screen: usize) -> *mut EeDx7Screen {
    cpp_screen(screen).dx7.cast()
}

/// A `GEScreen*`'s Rust screen reference.
fn screen_dx7_ref<'a>(screen: usize) -> &'a EeDx7Screen {
    crate::gamecpp::records::at_head_mut(screen_dx7(screen) as usize, 0)
}

/// A `GERasterizer*`'s DX7 rasterizer (`mDX7`, after `mRust`).
pub(crate) fn dx7r(rasterizer: usize) -> *mut EeDx7Rasterizer {
    *crate::gamecpp::records::at_head_mut(rasterizer, core::mem::size_of::<usize>())
}

/// A `GERasterizer*`'s DX7 rasterizer reference.
fn dx7r_ref<'a>(rasterizer: usize) -> &'a EeDx7Rasterizer {
    crate::gamecpp::records::at_head_mut(dx7r(rasterizer) as usize, 0)
}

/// Select an existing rasterizer screen without handing out a mutable reference
/// to its whole state across subsequent graphics calls.
pub(crate) fn rs(rasterizer: usize, screen: u32) -> crate::gamecpp::rast::Rast {
    crate::gamecpp::rast::rast_of(rasterizer as *mut c_void, screen)
}

const BLACK_RGB: [f32; 3] = [0.0, 0.0, 0.0];

// ---- the graphics thread's (rts graphics.rs GraphicsCpp)

/// `inRasterizer->GetScreen(inScreen)` restored (`ee_dx7sc_restore_all`).
pub fn raster_restore_all(rasterizer: usize, screen: u32) -> i32 {
    let screen = screen_dx7_ref(rs(rasterizer, screen).screen_object() as usize);
    if screen.store {
        return 0;
    }
    ee_render::dx7::screen::restore_all(&mut RawGx, &mut RawHost, screen.dd)
}
/// `GetSecondarySurface(inScreen)`.
pub fn raster_secondary(rasterizer: usize, screen: u32) -> usize {
    rs(rasterizer, screen).secondary_surface() as usize
}
/// `SetWaitForVSync(inOn, inScreen)`.
pub fn raster_vsync(rasterizer: usize, on: bool, screen: u32) {
    rs(rasterizer, screen).set_wait_for_vsync(on);
}
/// `SetDisplayOverdrawMode` and `SetDisplayNoTextureMode`: empty in the renderer.
pub fn raster_debug_mode(_rasterizer: usize, _on: bool, _screen: u32) {}
/// `Clear(black, GetViewport(inScreen).GetViewRectangle(), inScreen)`.
pub fn raster_clear_view(rasterizer: usize, screen: u32) {
    let r = rs(rasterizer, screen).view_rectangle();
    dx7r_ref(rasterizer).clear(clear_rect(&r), BLACK_RGB, screen);
}
/// `Clear(black, GERectangle(0, 0, inRight, inBottom), inScreen)` (bottom, left, right, top).
pub fn raster_clear_rect(rasterizer: usize, right: f32, bottom: f32, screen: u32) {
    dx7r_ref(rasterizer).clear(screen_clear_rect(right, bottom), BLACK_RGB, screen);
}
/// `ee_render::dx7::rastobj::EeDx7Rasterizer::begin_scene(mDX7, inSurface, inScreen)`.
pub fn raster_begin(rasterizer: usize, surface: usize, screen: u32) -> i32 {
    // SAFETY: the live DX7 rasterizer and target
    unsafe {
        ee_render::dx7::rastobj::EeDx7Rasterizer::begin_scene(dx7r(rasterizer), surface as *mut c_void, screen) as i32
    }
}
/// Finish the scene on the selected screen.
pub fn raster_end(rasterizer: usize, screen: u32) -> i32 {
    dx7r_ref(rasterizer).end_scene(screen)
}
/// `ShowScene(inScreen)`.
pub fn raster_show(rasterizer: usize, screen: u32) -> i32 {
    rs(rasterizer, screen).show_scene()
}
/// The alpha reference 0 (`ee_dx7r_set_float(mDX7, false, 0, inScreen)`) before the render objects' scenes: the
/// rasterizer's and the 3D scene's.
pub fn raster_alpha_ref_zero(rasterizer: usize, screen: u32) {
    dx7r_ref(rasterizer).set_alpha_testing_ref_value(0.0, screen);
    crate::gamecpp::rast::scene(|s| s.alpha_ref = 0.0);
}
/// `GetScreen(inScreen)->CreateSurface(*inDescription, outSurface)`.
pub fn raster_create_surface(
    rasterizer: usize,
    screen: u32,
    description: &mut SurfaceDescription,
    slot: &mut *mut c_void,
) -> i32 {
    screen_create_surface(rs(rasterizer, screen).screen_object() as usize, description, slot)
}
/// The text lock released (`ee_dx7sf_text_lock(mDX7, false)`).
pub fn surf_text_unlock(surface: usize) {
    sf_ref(surface).text_unlock();
}
/// `GetWidth()` (logical).
pub fn surf_width(surface: usize) -> u32 {
    let (width, shift) = {
        let c = cs(surface);
        (c.logical_width, c.logical_shift)
    };
    sf_ref(surface).logical_size(width, shift, false)
}
/// `GetHeight()` (logical).
pub fn surf_height(surface: usize) -> u32 {
    let (height, shift) = {
        let c = cs(surface);
        (c.logical_height, c.logical_shift)
    };
    sf_ref(surface).logical_size(height, shift, true)
}
/// `GetPixelWidth()`.
pub fn surf_pixel_width(surface: usize) -> u32 {
    desc(surface).mWidth
}
/// `GetPixelHeight()`.
pub fn surf_pixel_height(surface: usize) -> u32 {
    desc(surface).mHeight
}
/// `GetMemoryAddress()`.
pub fn surf_memory(surface: usize) -> *mut u8 {
    sf_ref(surface).memory.cast()
}
/// `GetBytesPerRow()`.
pub fn surf_bytes_per_row(surface: usize) -> u32 {
    sf_ref(surface).bytes_per_row
}
/// `ee_dx7sf_copy_to(inFrom->mDX7, inTo, source, destination, false)` (two GERectangles).
pub fn surf_copy(from: usize, to: usize, source: GeRectangle, destination: GeRectangle) -> i32 {
    let source = [source.bottom, source.left, source.right, source.top];
    let destination = [destination.bottom, destination.left, destination.right, destination.top];
    // SAFETY: live surfaces, each rectangle has four readable coordinates for the duration of the copy.
    unsafe { ee_dx7sf_copy_to(sf(from), to as *mut c_void, source.as_ptr(), destination.as_ptr(), false) }
}

// ---- the mouse's (rts mouse.rs MouseCpp, mouse_pointer.rs PointerCpp)

/// `inScreen->GetCurrentMode()`.
pub fn screen_mode(screen: usize) -> EeRtsVideoMode {
    let sc = screen_dx7_ref(screen);
    if sc.store {
        EeRtsVideoMode::default()
    } else {
        sc.modes.get(sc.current_mode as usize).map_or_else(EeRtsVideoMode::default, |m| EeRtsVideoMode {
            width: m.mWidth,
            height: m.mHeight,
            refresh_rate: m.mRefreshRate,
            bit_count: m.mBitCount,
            pixel_format: m.mPixelFormat,
        })
    }
}
/// `inScreen->CreateSurface(*inDescription, ioSurface)`.
pub fn screen_create_surface(screen: usize, description: &mut SurfaceDescription, slot: &mut *mut c_void) -> i32 {
    *slot = core::ptr::null_mut();
    // SAFETY: the screen remains live during creation. Both outputs are exclusively borrowed.
    unsafe { EeDx7Screen::create_surface(screen_dx7(screen), &mut RawGx, &mut RawHost, description, slot) }
}

/// Mouse surfaces are always offscreen, with no display preference rewrites.
pub fn mouse_surface(screen: usize, request: super::mouse::MouseSurface) -> super::mouse::CreatedSurface {
    let mut desc = request.0;
    let mut surface = core::ptr::null_mut();
    let status = screen_create_surface(screen, &mut desc, &mut surface);
    super::mouse::CreatedSurface::new(status, surface)
}
/// `GetLogicalShift()`.
pub fn surf_logical_shift(surface: usize) -> u32 {
    cs(surface).logical_shift
}
/// `SetLogicalShift(inShift)`.
pub fn surf_set_logical_shift(surface: usize, shift: u32) {
    cs(surface).logical_shift = shift;
}
/// The pointer textures' transparent colour, blue (0x5297a8).
const TRANSPARENCY: [f32; 3] = [0.0, 0.0, 1.0];
/// `ee_dx7sf_set_transparency_color(mDX7, blue)`.
pub fn surf_set_transparency(surface: usize) {
    sf_ref(surface).set_transparency_color(&mut RawGx, TRANSPARENCY);
}
/// The parent screen of `inSurface` is full screen (`ee_dx7sc_flag(..., 1)`).
pub fn full_screen(surface: usize) -> bool {
    screen_dx7_ref(sf_ref(surface).parent as usize).full_screen
}

// ---- the mouse (were EEMouse::SaveUnder, Draw and RestoreUnder and the shims over them; EEMouse is its record,
// EeRtsMouseFields, alone: EEGraphics.cpp asserts it)

/// `static_cast<EeRtsMouseFields*>(mouse)`.
pub fn mouse_fields(mouse: usize) -> *mut super::mouse::EeRtsMouseFields {
    mouse as *mut super::mouse::EeRtsMouseFields
}

fn mouse<'a>(m: usize) -> &'a mut super::mouse::EeRtsMouseFields {
    crate::gamecpp::records::at_head_mut(m, 0)
}

/// `gMouse`.
fn g_mouse() -> usize {
    crate::gamecpp::globals::get!(gMouse) as usize
}

/// The frame's one surface call: a surface's `Dereference()` (UReferenceCounter's).
fn surface_release(surface: *mut c_void) {
    // SAFETY: a counted surface the frame held a reference to
    crate::gamecpp::release_counted(surface as usize)
}
pub(super) static MOUSE_SURFACES: EeGfxMouseSurfaces = EeGfxMouseSurfaces { dereference: surface_release };

/// The pointer thread holds the render lock across all three operations.
pub fn redraw_pointer(m: usize, surface: usize, origin: Ge2DPoint) {
    let frame = &mut mouse(m).mFrame;
    let mut surfaces = &MOUSE_SURFACES;
    let target = core::ptr::with_exposed_provenance_mut(surface);
    frame.restore_under(&mut surfaces, target, origin, false);
    frame.save_under(&mut surfaces, target, origin);
    frame.draw(&mut surfaces, target, origin);
}

pub(crate) fn release_pointer_surfaces(m: usize) {
    let frame = &mut mouse(m).mFrame;
    let mut surfaces = &MOUSE_SURFACES;
    frame.release_extra(&mut surfaces);
    frame.release(&mut surfaces);
}

/// `*outPosition = inMouse->mPosition`.
pub fn mouse_position(m: usize, out: &mut Ge2DPoint) {
    *out = mouse(m).mPosition;
}
/// `ee_rts_mouse_begin_frame(inMouse)`.
pub fn mouse_begin_frame(m: usize) {
    super::mouse::begin_frame_direct(m)
}
/// `ee_rts_mouse_end_frame(inMouse)`.
pub fn mouse_end_frame(m: usize) {
    super::mouse::end_frame_direct(m)
}
/// `gMouse->Update()`.
pub fn mouse_update() {
    super::mouse::update_direct(g_mouse())
}
fn input_lock<'a>() -> &'a ee_base::ts::EeTsSection {
    crate::gamecpp::records::at_head_mut(mouse(g_mouse()).mInputLock as usize, 0)
}
/// `gMouse->mInputLock->Enter()`.
pub fn mouse_input_enter() {
    input_lock().enter(&ee_base::ts::PlatHost);
}
/// `gMouse->mInputLock->Leave()`.
pub fn mouse_input_leave() {
    input_lock().leave(&ee_base::ts::PlatHost);
}

// ---- the mouse's pointer files (FSFileSpec's members: its record, ee_base fs cppfile.rs)

/// `inFile->Open(kFileAccessRead)`.
pub fn file_open_read(file: &TextureFile) -> i32 {
    file.with_file(|f| f.open(1))
}
/// `inFile->SetPosition(0, kFileOriginBegin, true)`.
pub fn file_rewind(file: &TextureFile) -> i32 {
    file.with_file(|f| f.set_position(0, 0, true))
}
/// `inFile->Close()`.
pub fn file_close(file: &TextureFile) -> i32 {
    file.with_file(ee_base::fs::CppFile::close)
}

/// `inScreen->GetTextureManager()`.
fn screen_manager(screen: usize) -> usize {
    cpp_screen(screen).texture_manager as usize
}
/// A successful lookup transfers the new spec to exactly one owner.
pub fn find_in_manager(manager: usize, name: &core::ffi::CStr) -> TextureLookup {
    let mut spec = core::ptr::null_mut();
    // SAFETY: the screen retains its texture manager and search path during lookup.
    let status = unsafe {
        let manager = *(manager as *const *mut ee_render::ge::texobj::EeGeTextureManager);
        ee_base::fs::path_obj::path_find_file_status((*manager).texture_path(), name.as_ptr(), &mut spec)
    };
    TextureLookup::from_spec(status, crate::gamecpp::OwnedPtr::new(spec as usize, crate::gamecpp::file_spec_delete))
}
/// `ESDebugOut(inFormat, inValue)` (the format's one `%ld`).
pub fn debug_out_long(format: *const c_char, value: i32) {
    // SAFETY: a NUL-terminated format
    let text = String::from_utf8_lossy(crate::gamecpp::cstr_bytes(format)).replace("%ld", &value.to_string());
    ee_base::error::debug_out_str(&text);
}
/// Search the screen's texture path.
pub fn find_file(screen: usize, name: &core::ffi::CStr) -> TextureLookup {
    find_in_manager(screen_manager(screen), name)
}
/// Read both dimensions of the opened cursor image.
pub fn file_png_dimensions(file: &TextureFile) -> super::mouse::PointerDimensions {
    super::mouse::PointerDimensions(file.with_file(ee_render::openformats::surface_file::png_dimensions))
}
/// `inSurface->Load(*inFile, kImageFilePNG)`.
pub fn surf_load_png(surface: usize, file: &TextureFile) -> i32 {
    if surface == 0 {
        return 9;
    }
    file.with_file(|f| ee_render::openformats::surface_file::load_surface_png(sf_ref(surface), f))
}

/// The capture retains its surface until completion. Failed render requests
/// still complete, but there is no surface to write.
pub(crate) fn save_capture(
    capture: &mut crate::gamecpp::render_to::ScreenCapture,
    file: &mut ee_base::fs::CppFile,
    jpeg: bool,
) {
    if capture.surface != 0 {
        ee_render::openformats::surface_file::save_screenshot(sf_ref(capture.surface), file, jpeg);
    }
}

pub(crate) fn clear_black(surface: usize) {
    sf_ref(surface).clear_full(&mut RawGx, &mut RawHost, BLACK_RGB, 1.0);
}

fn global_ustring_ref(raw: *const c_void) -> &'static ee_base::ustring::EeUStringObj {
    crate::gamecpp::records::at_head_mut(raw as usize, 0)
}
/// `gGraphicsThreadName`.
pub fn graphics_thread_name() -> *const c_char {
    global_ustring_ref(core::ptr::addr_of!(crate::gamecpp::global_objects::gGraphicsThreadName).cast()).string()
}
/// `gMousePointerThreadName` as a UTF-8 string slice.
pub(crate) fn pointer_thread_name_str() -> &'static str {
    let bytes =
        global_ustring_ref(core::ptr::addr_of!(crate::gamecpp::global_objects::gMousePointerThreadName).cast()).bytes();
    core::str::from_utf8(bytes).unwrap_or("")
}
/// `gGraphicsThreadName` as a UTF-8 string slice.
pub(crate) fn graphics_thread_name_str() -> &'static str {
    let bytes =
        global_ustring_ref(core::ptr::addr_of!(crate::gamecpp::global_objects::gGraphicsThreadName).cast()).bytes();
    core::str::from_utf8(bytes).unwrap_or("")
}
/// `gPlatSimMode != 0`.
pub fn sim_mode() -> bool {
    ee_base::plat_core::sim::gPlatSimMode.get() != 0
}

// ---- the input system, the display and the window (their Rust objects)

/// `gISMouse->RefreshXY()`.
pub fn mouse_refresh_xy() {
    ee_base::input::ffi::ee_input_mouse_refresh_xy(ee_base::input::system::system_mouse());
}
/// The pointer thread draws in logical coordinates relative to winit's
/// current client area. It does not need to update a shared GE window cache.
pub fn client_origin() -> Ge2DPoint {
    let (x, y) = ee_base::plat_winit::exports::PlatWindowGetPosition(core::ptr::null_mut());
    Ge2DPoint { x: x as f32, y: y as f32 }
}

// ---- the game's mouse, Rust-made (EEMouse is its record alone; was its C++ constructor and destructor)

/// The public record stays at offset zero. Both critical sections share
/// its allocation, so their addresses stay stable until the view is unregistered.
#[repr(C)]
struct MouseOwner {
    fields: super::mouse::EeRtsMouseFields,
    render: ee_base::ts::EeTsSection,
    input: ee_base::ts::EeTsSection,
}

pub(crate) fn mouse_new() {
    use ee_base::plat_winit::exports::PlatWindowGetDisplaySize;
    use ee_base::ts::{EeTsSection, PlatHost};
    use ee_render::gfx::input_views::{register_mouse, EeGfxMouseView};
    let desktop = PlatWindowGetDisplaySize(core::ptr::null_mut()).unwrap_or_default();
    let owner = Box::leak(Box::new(MouseOwner {
        fields: super::mouse::initial_fields(desktop),
        render: EeTsSection::new(&PlatHost),
        input: EeTsSection::new(&PlatHost),
    }));
    let address = core::ptr::from_mut(owner);
    let fields = &mut owner.fields;
    fields.mRenderLock = core::ptr::from_mut(&mut owner.render).cast();
    fields.mInputLock = core::ptr::from_mut(&mut owner.input).cast();
    let view = EeGfxMouseView {
        position: &raw mut fields.mPosition,
        bounds: &raw mut fields.mBounds,
        wheel: &raw mut fields.mWheel,
        pointer: &raw mut fields.mPointer,
        overlay: &raw mut fields.mOverlay,
        frozen: &raw mut fields.mIsFrozen,
        sensitivity: &raw mut fields.mSensitivity,
    };
    // SAFETY: the registered fields remain live until mouse_delete.
    unsafe { register_mouse(view) };
    crate::gamecpp::globals::set!(gMouse, address.cast());
}

pub(crate) fn mouse_delete() {
    let address = crate::gamecpp::globals::swap!(gMouse, core::ptr::null_mut()).cast::<MouseOwner>();
    if address.is_null() {
        return;
    }
    ee_render::gfx::input_views::unregister_mouse();
    // SAFETY: mouse_new installed this unique allocation and all registered
    // field accesses have completed before we reclaim it and destroy the locks.
    let owner = unsafe { Box::from_raw(address) };
    owner.input.destroy(&ee_base::ts::PlatHost);
    owner.render.destroy(&ee_base::ts::PlatHost);
}
