//! The graphics thread's and the mouse's calls on the GE objects, answered in Rust (LLE/UI round 12; were
//! EEGraphics.cpp's `ee_rtsgcpp_*`, `ee_rtsmcpp_*` and `ee_rtsmpcpp_*` shims, one statement each). Every one of those
//! objects forwards to its Rust object: a `GESurface` is reached as a `cppobj::SurfaceShell` (its `EeDx7Surface` and
//! logical members), a `GERasterizer` its `EeGeRasterizer` and `EeDx7Rasterizer` (`mRust`, `mDX7`: User Interface.cpp
//! asserts them), a `GEScreen` a `cppobj::ScreenShell`; the C++ inline member each shim called is the statement here.

use core::ffi::c_void;

use ee_render::dx7::api::Gx;
use ee_render::dx7::api::SurfaceDescription;
use ee_render::dx7::gx::RawHost;
use ee_render::ge::cppobj::{HeldSurface, SurfaceShell};
use ee_render::ge::rastobj::RasterizerId;

use crate::gamecpp::records;
use ee_base::math::types::GeRectangle;

/// The surface a caller holds a counted GE reference to throughout the operation, its common header checked before
/// any surface-specific field is read.
/// `surface`, its common header checked before any surface-specific field is read.
fn checked(surface: SurfaceShell) -> SurfaceShell {
    assert_eq!(surface.shared().kind(), ee_render::ge::cppobj::CountedKind::Surface);
    assert!(surface.shared().has_object(), "uninitialized GE surface");
    surface
}

pub(crate) fn desc(surface: SurfaceShell) -> SurfaceDescription {
    checked(surface).surface().desc
}

/// The surface locked (`lock`) or unlocked through the caller's GX.
pub(crate) fn surface_lock(mut gx: &mut dyn Gx, surface: SurfaceShell, lock: bool) {
    let object = checked(surface).surface();
    if lock {
        object.lock(&mut gx, &mut RawHost);
    } else {
        object.unlock(&mut gx, &mut RawHost);
    }
}

/// Select an existing rasterizer screen without handing out a mutable reference
/// to its whole state across subsequent graphics calls.
pub(crate) fn rs(rasterizer: Option<RasterizerId>, screen: u32) -> crate::gamecpp::rast::Rast {
    crate::gamecpp::rast::rast_of(rasterizer, screen)
}

// ---- the graphics thread's (rts graphics.rs GraphicsCpp)

/// `inRasterizer->GetScreen(inScreen)` restored.
pub fn raster_restore_all(mut gx: &mut dyn Gx, rasterizer: Option<RasterizerId>, screen: u32) -> i32 {
    let dd = rs(rasterizer, screen).with_display(|display| display.display()).expect("screen initialized");
    ee_render::dx7::screen::restore_all(&mut gx, &mut RawHost, dd)
}
/// `GetSecondarySurface(inScreen)`.
pub fn raster_secondary(rasterizer: Option<RasterizerId>, screen: u32) -> Option<SurfaceShell> {
    rs(rasterizer, screen).secondary_surface()
}
/// `SetWaitForVSync(inOn, inScreen)`.
pub fn raster_vsync(rasterizer: Option<RasterizerId>, on: bool, screen: u32) {
    rs(rasterizer, screen).set_wait_for_vsync(on);
}
/// `SetDisplayOverdrawMode` and `SetDisplayNoTextureMode`: empty in the renderer.
pub fn raster_debug_mode(_rasterizer: Option<RasterizerId>, _on: bool, _screen: u32) {}
/// `Clear(black, GetViewport(inScreen).GetViewRectangle(), inScreen)`.
pub fn raster_clear_view(g: &mut ee_render::renderer::system::System, rasterizer: Option<RasterizerId>, screen: u32) {
    let r = rs(rasterizer, screen).view_rectangle();
    rs(rasterizer, screen).clear_black_on(&mut g.gx(), &r);
}
/// `Clear(black, GERectangle(0, 0, inRight, inBottom), inScreen)` (bottom, left, right, top).
pub fn raster_clear_rect(rasterizer: Option<RasterizerId>, right: f32, bottom: f32, screen: u32) {
    rs(rasterizer, screen).clear_black(&GeRectangle { bottom, left: 0.0, right, top: 0.0 });
}
/// `BeginScene(inSurface, inScreen)`: the graphics' surface is always the screen's secondary one, its target.
pub fn raster_begin(
    g: &mut ee_render::renderer::system::System,
    rasterizer: Option<RasterizerId>,
    surface: usize,
    screen: u32,
) -> i32 {
    let r = rs(rasterizer, screen);
    assert_eq!(
        surface,
        r.secondary_surface().map_or(0, SurfaceShell::handle),
        "the graphics draw on the screen's secondary surface"
    );
    r.begin_scene(&mut g.gx())
}
/// Finish the scene on the selected screen.
pub fn raster_end(g: &mut ee_render::renderer::system::System, rasterizer: Option<RasterizerId>, screen: u32) -> i32 {
    rs(rasterizer, screen).end_scene(&mut g.gx())
}
/// `ShowScene(inScreen)`.
pub fn raster_show(g: &mut ee_render::renderer::system::System, rasterizer: Option<RasterizerId>, screen: u32) -> i32 {
    rs(rasterizer, screen).show_scene_on(&mut g.gx())
}
/// The alpha reference 0 before the render objects' scenes: the 3D scene's (the rasterizer's device draws nothing).
pub fn raster_alpha_ref_zero(
    g: &mut ee_render::renderer::system::System,
    _rasterizer: Option<RasterizerId>,
    _screen: u32,
) {
    crate::gamecpp::rast::scene_in(g, |s| s.alpha_ref = 0.0);
}
/// `GetScreen(inScreen)->CreateSurface(*inDescription, outSurface)`.
/// The status and the new surface (its one reference, the caller's).
pub fn raster_create_surface(
    mut gx: &mut dyn Gx,
    rasterizer: Option<RasterizerId>,
    screen: u32,
    description: &mut SurfaceDescription,
) -> (i32, Option<HeldSurface>) {
    let mut surface = None;
    let result = crate::gamecpp::rast::rast_of(rasterizer, screen)
        .with_display(|display| display.create_surface(&mut gx, &mut RawHost, description, &mut surface))
        .expect("screen initialized");
    (result, surface.map(HeldSurface::adopt))
}
/// The text lock of the graphics' surface released: the screen's secondary surface, which the graphics draw on.
pub fn raster_text_unlock(rasterizer: Option<RasterizerId>, screen: u32) {
    let surface = rs(rasterizer, screen).secondary_surface().expect("the screen's secondary surface");
    checked(surface).surface().text_unlock();
}
/// `GetWidth()` (logical).
pub fn surf_width(surface: SurfaceShell) -> u32 {
    checked(surface).logical_size(false)
}
/// `GetHeight()` (logical).
pub fn surf_height(surface: SurfaceShell) -> u32 {
    checked(surface).logical_size(true)
}
/// `GetWidth()` and `GetHeight()` (logical).
pub(crate) fn surface_size(surface: SurfaceShell) -> [u32; 2] {
    let surface = checked(surface);
    [surface.logical_size(false), surface.logical_size(true)]
}
pub(crate) fn surf_pixels(surface: SurfaceShell) -> Option<Vec<u32>> {
    crate::graphics_owner::with_gx(|gx| checked(surface).surface().locked_pixels32(gx))
}
/// Copy the requested logical region between two live GE surfaces, through the caller's GX.
pub fn surf_copy(
    gx: &mut dyn Gx,
    from: SurfaceShell,
    to: SurfaceShell,
    source: GeRectangle,
    destination: GeRectangle,
) -> i32 {
    checked(from).copy_to(gx, checked(to), source, destination)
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
fn input_lock() -> &'static ee_base::ts::ReentrantMutex {
    &live_mouse_owner().expect("a live mouse").input
}
/// `gMouse->mInputLock->Enter()`.
pub fn mouse_input_enter() {
    input_lock().enter();
}
/// `gMouse->mInputLock->Leave()`.
pub fn mouse_input_leave() {
    input_lock().leave();
}

// ---- texture files (the texture manager's search path; FSFileSpec's members: its record, ee_base fs cppfile.rs)

/// A file found on a texture path, released through the file system when dropped (disk files and archive
/// members alike, including after a failed decode).
pub struct TextureFile {
    file: ee_base::fs::FileHandle,
}

impl TextureFile {
    fn with_file<R>(&self, read: impl FnOnce(&mut ee_base::fs::GameFile) -> R) -> R {
        self.file.with(read)
    }
}

impl Drop for TextureFile {
    fn drop(&mut self) {
        self.file.free();
    }
}

/// `inManager->FindFile(name)`: the file, or the lookup's error (3, not found, for a missing spec).
pub fn find_in_manager(
    manager: Option<ee_render::ge::cppobj::ManagerShell>,
    name: &core::ffi::CStr,
) -> Result<TextureFile, i32> {
    let (status, spec) = crate::gamecpp::texture_manager::find_file(manager, name);
    let file = TextureFile { file: spec };
    match status {
        0 if spec.is_null() => Err(3),
        0 => Ok(file),
        error => Err(error),
    }
}

/// `inSurface->Load(*inFile, kImageFilePNG)`, locking through the caller's GX.
pub fn surf_load_png(mut gx: &mut dyn Gx, surface: Option<SurfaceShell>, file: &TextureFile) -> i32 {
    let Some(surface) = surface else { return 9 };
    file.with_file(|f| {
        ee_render::openformats::surface_file::load_surface_png(&mut gx, checked(surface).surface(), f)
            .err()
            .unwrap_or(0)
    })
}

/// The capture retains its surface until completion. Failed render requests
/// still complete, but there is no surface to write.
pub(crate) fn save_capture(
    mut gx: &mut dyn Gx,
    capture: &mut crate::gamecpp::render_to::ScreenCapture,
    file: &mut ee_base::fs::GameFile,
    jpeg: bool,
) {
    if let Some(surface) = capture.surface() {
        use ee_render::openformats::surface_file::{save_screenshot, ScreenshotFormat};
        let format = if jpeg { ScreenshotFormat::Jpeg } else { ScreenshotFormat::Bmp };
        // a screenshot that cannot be written is skipped, as the original's
        let _ = save_screenshot(&mut gx, checked(surface).surface(), file, format);
    }
}

fn global_ustring_ref(raw: *const c_void) -> &'static ee_base::ustring::UString {
    crate::gamecpp::records::at_head_mut(raw as usize, 0)
}
/// `gGraphicsThreadName` as a UTF-8 string slice.
pub(crate) fn graphics_thread_name_str() -> &'static str {
    let bytes =
        global_ustring_ref(core::ptr::addr_of!(crate::gamecpp::global_objects::gGraphicsThreadName).cast()).bytes();
    core::str::from_utf8(bytes).unwrap_or("")
}
/// `SIM_MODE != 0`.
pub fn sim_mode() -> bool {
    ee_base::plat_core::sim::SIM_MODE.get() != 0
}

// ---- the input system, the display and the window (their Rust objects)

/// `gISMouse->RefreshXY()`.
pub fn mouse_refresh_xy() {
    if let Some(m) = ee_base::input::system::mouse() {
        m.refresh_xy();
    }
}
// ---- the game's mouse, Rust-made (EEMouse is its record alone; was its C++ constructor and destructor)

/// The mouse's record and its input lock, in one allocation that lives from `mouse_new` to `mouse_delete`.
struct MouseOwner {
    fields: super::mouse::EeRtsMouseFields,
    input: ee_base::ts::ReentrantMutex,
}

pub(crate) fn mouse_new() {
    use ee_base::ts::ReentrantMutex;
    let desktop = ee_base::plat_winit::primary_display_size().unwrap_or_default();
    let owner = Box::new(MouseOwner { fields: super::mouse::initial_fields(desktop), input: ReentrantMutex::new() });
    let address = Box::into_raw(owner);
    crate::gamecpp::globals::set!(gMouse, address.cast());
}

pub(crate) fn mouse_delete() {
    let address = crate::gamecpp::globals::swap!(gMouse, core::ptr::null_mut()).cast::<MouseOwner>();
    if address.is_null() {
        return;
    }
    // SAFETY: mouse_new installed this unique allocation and all registered
    // field accesses have completed before we reclaim it and destroy the locks.
    drop(unsafe { Box::from_raw(address) });
}
