//! The graphics thread's and the mouse's calls on the GE objects, answered in Rust (LLE/UI round 12; were
//! EEGraphics.cpp's `ee_rtsgcpp_*`, `ee_rtsmcpp_*` and `ee_rtsmpcpp_*` shims, one statement each). Every one of those
//! objects forwards to its Rust object: a `GESurface` is `cppobj::CppSurface` (its `EeDx7Surface` and logical
//! members), a `GERasterizer` its `EeGeRasterizer` and `EeDx7Rasterizer` (`mRust`, `mDX7`: User Interface.cpp
//! asserts them), a `GEScreen` `cppobj::CppScreen`; the C++ inline member each shim called is the statement here.

use core::ffi::{c_char, c_void};

use ee_render::dx7::api::SurfaceDescription;
use ee_render::dx7::gx::{RawGx, RawHost};
use ee_render::dx7::surfobj::EeDx7Surface;
use ee_render::ge::cppobj::{CppScreen, CppSurface};

use crate::gamecpp::rast::screen_clear_rect;
use crate::gamecpp::records;
use ee_base::math::types::GeRectangle;

/// The caller holds the counted GE reference throughout this operation.
/// Check its common header before interpreting any surface-specific fields.
fn check_surface(surface: usize) {
    assert_ne!(surface, 0, "missing GE surface");
    let header = records::ref_of(surface as *const ee_render::ge::cppobj::CppCounted);
    assert_eq!(header.kind, ee_base::util::refcount::EeRefKind::GeSurfaceRust as usize);
    assert!(!header.rust.is_null(), "uninitialized GE surface");
}

/// Shared reads never borrow a surface mutably or export its borrow to the caller.
fn read_surface<R>(surface: usize, read: impl FnOnce(&CppSurface, &EeDx7Surface) -> R) -> R {
    check_surface(surface);
    let owner = records::ref_of(surface as *const CppSurface);
    read(owner, records::ref_of(owner.counted.rust.cast()))
}

fn update_surface<R>(surface: usize, update: impl FnOnce(&mut EeDx7Surface) -> R) -> R {
    check_surface(surface);
    let object = records::ref_of(surface as *const CppSurface).counted.rust;
    update(records::ref_mut(object.cast()))
}

pub(crate) fn desc(surface: usize) -> SurfaceDescription {
    read_surface(surface, |_, object| object.desc)
}

pub(crate) fn surface_lock(surface: usize, lock: bool) {
    update_surface(surface, |object| {
        if lock {
            object.lock(&mut RawGx, &mut RawHost);
        } else {
            object.unlock(&mut RawGx, &mut RawHost);
        }
    });
}

/// Select an existing rasterizer screen without handing out a mutable reference
/// to its whole state across subsequent graphics calls.
pub(crate) fn rs(rasterizer: usize, screen: u32) -> crate::gamecpp::rast::Rast {
    crate::gamecpp::rast::rast_of(rasterizer as *mut c_void, screen)
}

const BLACK_RGB: [f32; 3] = [0.0, 0.0, 0.0];

// ---- the graphics thread's (rts graphics.rs GraphicsCpp)

/// `inRasterizer->GetScreen(inScreen)` restored.
pub fn raster_restore_all(rasterizer: usize, screen: u32) -> i32 {
    let dd = rs(rasterizer, screen).with_display(|display| display.dd).expect("screen initialized");
    ee_render::dx7::screen::restore_all(&mut RawGx, &mut RawHost, dd)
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
    rs(rasterizer, screen).clear_black(&r);
}
/// `Clear(black, GERectangle(0, 0, inRight, inBottom), inScreen)` (bottom, left, right, top).
pub fn raster_clear_rect(rasterizer: usize, right: f32, bottom: f32, screen: u32) {
    rs(rasterizer, screen).dx7().clear(screen_clear_rect(right, bottom), BLACK_RGB, screen);
}
/// `ee_render::dx7::rastobj::EeDx7Rasterizer::begin_scene(mDX7, inSurface, inScreen)`.
pub fn raster_begin(rasterizer: usize, surface: usize, screen: u32) -> i32 {
    // SAFETY: the live DX7 rasterizer and target
    unsafe {
        ee_render::dx7::rastobj::EeDx7Rasterizer::begin_scene(
            crate::gamecpp::rast::objects_of(rasterizer as *mut c_void).1,
            surface as *mut c_void,
            screen,
        ) as i32
    }
}
/// Finish the scene on the selected screen.
pub fn raster_end(rasterizer: usize, screen: u32) -> i32 {
    rs(rasterizer, screen).dx7().end_scene(screen)
}
/// `ShowScene(inScreen)`.
pub fn raster_show(rasterizer: usize, screen: u32) -> i32 {
    rs(rasterizer, screen).show_scene()
}
/// The alpha reference 0 (`ee_dx7r_set_float(mDX7, false, 0, inScreen)`) before the render objects' scenes: the
/// rasterizer's and the 3D scene's.
pub fn raster_alpha_ref_zero(rasterizer: usize, screen: u32) {
    rs(rasterizer, screen).set_alpha_ref(0.0);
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
/// Release the text lock.
pub fn surf_text_unlock(surface: usize) {
    update_surface(surface, EeDx7Surface::text_unlock);
}
/// `GetWidth()` (logical).
pub fn surf_width(surface: usize) -> u32 {
    read_surface(surface, |owner, object| object.logical_size(owner.logical_width, owner.logical_shift, false))
}
/// `GetHeight()` (logical).
pub fn surf_height(surface: usize) -> u32 {
    read_surface(surface, |owner, object| object.logical_size(owner.logical_height, owner.logical_shift, true))
}
pub(crate) fn surf_pixels(surface: usize) -> Option<Vec<u32>> {
    read_surface(surface, |_, object| object.locked_pixels32())
}
/// Copy the requested logical region between two live GE surfaces.
pub fn surf_copy(from: usize, to: usize, source: GeRectangle, destination: GeRectangle) -> i32 {
    check_surface(from);
    check_surface(to);
    let source_object = records::ref_of(from as *const CppSurface).counted.rust.cast();
    // SAFETY: both surfaces remain live until the synchronous blit completes.
    unsafe {
        EeDx7Surface::copy_to(source_object, &mut RawGx, &mut RawHost, to as *mut c_void, source, destination, false)
    }
}

/// `inScreen->CreateSurface(*inDescription, ioSurface)`.
pub fn screen_create_surface(screen: usize, description: &mut SurfaceDescription, slot: &mut *mut c_void) -> i32 {
    *slot = core::ptr::null_mut();
    let owner = crate::gamecpp::records::ref_of(screen as *const CppScreen);
    owner.dx7.as_deref().expect("screen initialized").create_surface(&mut RawGx, &mut RawHost, description, slot)
}

// ---- the mouse (`gMouse`: its record and input lock, made and deleted here)

/// The live mouse, or `None` before it is made and after it is deleted.
fn live_mouse_owner() -> Option<&'static MouseOwner> {
    let address = crate::gamecpp::globals::get!(gMouse).cast::<MouseOwner>();
    // SAFETY: `mouse_new` published a boxed owner that lives until `mouse_delete`, which runs after every thread
    // that reads the mouse has stopped; the owner is only read through shared references.
    (!address.is_null()).then(|| records::ref_of(address))
}

/// The live mouse's record (its desktop size and the shared cursor state).
pub(crate) fn live_mouse() -> Option<&'static super::mouse::EeRtsMouseFields> {
    live_mouse_owner().map(|owner| &owner.fields)
}

/// `gMouse->Update()`.
pub fn mouse_update() {
    if let Some(mouse) = live_mouse() {
        super::mouse::update_live(mouse);
    }
}
fn input_lock() -> &'static ee_base::ts::EeTsSection {
    &live_mouse_owner().expect("a live mouse").input
}
/// `gMouse->mInputLock->Enter()`.
pub fn mouse_input_enter() {
    input_lock().enter(&ee_base::ts::PlatHost);
}
/// `gMouse->mInputLock->Leave()`.
pub fn mouse_input_leave() {
    input_lock().leave(&ee_base::ts::PlatHost);
}

// ---- texture files (the texture manager's search path; FSFileSpec's members: its record, ee_base fs cppfile.rs)

/// A file found on a texture path, released through the file system when dropped (disk files and archive
/// members alike, including after a failed decode).
pub struct TextureFile {
    owner: crate::gamecpp::OwnedPtr,
}

impl TextureFile {
    fn with_file<R>(&self, read: impl FnOnce(&mut ee_base::fs::CppFile) -> R) -> R {
        read(&mut ee_base::fs::CppFile(self.owner.0 as *mut _))
    }
}

/// `inManager->FindFile(name)`: the file, or the lookup's error (3, not found, for a missing spec).
pub fn find_in_manager(manager: usize, name: &core::ffi::CStr) -> Result<TextureFile, i32> {
    let (status, spec) = crate::gamecpp::texture_manager::find_file(manager, name);
    let owner = crate::gamecpp::OwnedPtr::new(spec as usize, crate::gamecpp::file_spec_delete);
    match status {
        0 if owner.0 == 0 => Err(3),
        0 => Ok(TextureFile { owner }),
        error => Err(error),
    }
}

/// `inSurface->Load(*inFile, kImageFilePNG)`.
pub fn surf_load_png(surface: usize, file: &TextureFile) -> i32 {
    if surface == 0 {
        return 9;
    }
    file.with_file(|f| {
        update_surface(surface, |object| ee_render::openformats::surface_file::load_surface_png(object, f))
            .err()
            .unwrap_or(0)
    })
}

/// The capture retains its surface until completion. Failed render requests
/// still complete, but there is no surface to write.
pub(crate) fn save_capture(
    capture: &mut crate::gamecpp::render_to::ScreenCapture,
    file: &mut ee_base::fs::CppFile,
    jpeg: bool,
) {
    if capture.surface() != 0 {
        use ee_render::openformats::surface_file::{save_screenshot, ScreenshotFormat};
        let format = if jpeg { ScreenshotFormat::Jpeg } else { ScreenshotFormat::Bmp };
        // a screenshot that cannot be written is skipped, as the original's
        let _ = update_surface(capture.surface(), |object| save_screenshot(object, file, format));
    }
}

fn global_ustring_ref(raw: *const c_void) -> &'static ee_base::ustring::EeUStringObj {
    crate::gamecpp::records::at_head_mut(raw as usize, 0)
}
/// `gGraphicsThreadName`.
pub fn graphics_thread_name() -> *const c_char {
    global_ustring_ref(core::ptr::addr_of!(crate::gamecpp::global_objects::gGraphicsThreadName).cast()).string()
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
// ---- the game's mouse, Rust-made (EEMouse is its record alone; was its C++ constructor and destructor)

/// The mouse's record and its input lock, in one allocation that lives from `mouse_new` to `mouse_delete`.
struct MouseOwner {
    fields: super::mouse::EeRtsMouseFields,
    input: ee_base::ts::EeTsSection,
}

pub(crate) fn mouse_new() {
    use ee_base::plat_winit::exports::PlatWindowGetDisplaySize;
    use ee_base::ts::{EeTsSection, PlatHost};
    let desktop = PlatWindowGetDisplaySize(core::ptr::null_mut()).unwrap_or_default();
    let owner =
        Box::new(MouseOwner { fields: super::mouse::initial_fields(desktop), input: EeTsSection::new(&PlatHost) });
    ee_render::gfx::input_views::register_mouse(owner.fields.signals.clone());
    let address = Box::into_raw(owner);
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
}
