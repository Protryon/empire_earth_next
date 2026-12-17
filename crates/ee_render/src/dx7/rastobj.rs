//! `DX7Rasterizer` (`Common/DX7Rasterizer*.cpp`; `DX7TnLRasterizer` is its T&L flavour): the per-screen DX7 records
//! and what the game still asks of the class (the screens' activation and deactivation, the scene's begin and end,
//! the clears, the render target and viewport, the presentation, the video memory and the card's quirks), over the
//! GERasterizer base's Rust object (`ge::rastobj`: its screen records and statics are read and written here
//! directly). The screens, surfaces and windows it holds are handles to their Rust objects (`ge::cppobj`), called
//! through the typed functions of [`objects`].
//!
//! No reference to the object lives across a call on another object: each method works on the raw pointer and
//! re-reads what a call may have changed.
#![allow(clippy::missing_safety_doc, clippy::unnecessary_cast)]

use core::ffi::{c_char, c_void};
use std::ffi::CString;

use crate::ge::cppobj::{ScreenShell, SurfaceShell};
use crate::ge::rastobj::{set_active, EeGeRastScreen, EeGeRasterizer};
use crate::ge::viewport::GeViewport;

use crate::dx7::api::*;
use crate::dx7::gx::{direct_draw_enumerate, RawGx, RawHost};
use crate::dx7::raster::{self, EnumerationHost, Flavor, FrameStats, RasterHost};
use crate::dx7::screen::VideoMode;
use crate::dx7::state::ScreenState;

/// The rasterizer.
pub struct EeDx7Rasterizer {
    /// The C++ rasterizer (`this`): the active rasterizer once activated.
    owner: usize,
    /// The `GERasterizer` base's object.
    base: *mut EeGeRasterizer,
    flavor: Flavor,
    /// `mDX7ScreenStates`.
    screens: Vec<ScreenState>,
    /// The activation in progress (`ActivateScreen`/`ActivateRenderingSurface`): screen, manager, window.
    activation: (u32, usize, usize),
}

/// The rasterizer's calls on the screens, surfaces and windows it holds: each handle is its Rust object's
/// (`ge::cppobj`: a `GEScreen` a [`ScreenShell`](crate::ge::cppobj::ScreenShell), a `GESurface` a
/// [`SurfaceShell`](crate::ge::cppobj::SurfaceShell) over its [`EeDx7Surface`](crate::dx7::surfobj::EeDx7Surface),
/// a `GEWindow` an `EeGeWin`).
mod objects {
    use core::ffi::CStr;

    use super::H;
    use crate::dx7::api::{GxDisplay, GxSurface, SurfaceDescription};
    use crate::dx7::gx::{RawGx, RawHost};
    use crate::dx7::screen::VideoMode;
    use crate::dx7::scrobj::EeDx7Screen;
    use crate::ge::cppobj::{self, ScreenShell, SurfaceShell};

    fn display<'a>(screen: ScreenShell) -> &'a mut EeDx7Screen {
        screen.get().dx7.as_deref_mut().expect("screen initialized")
    }

    /// The surface shell of a surface handle the activation passes (null: none).
    ///
    /// # Safety
    /// `s` is null or a live `GESurface`, live while the value is used.
    pub(super) unsafe fn shell(s: H) -> Option<SurfaceShell> {
        SurfaceShell::from_handle(s.expose_provenance())
    }

    /// `new DX7Screen(NULL, dd, name, attached, shares_primary)`, as its `GEScreen`.
    pub(super) fn screen_new(dd: GxDisplay, name: &CStr, attached: bool, shares_primary: bool) -> ScreenShell {
        cppobj::made::screen_make(dd, &name.to_string_lossy(), attached, shares_primary)
    }

    /// `delete (DX7Screen*)screen`.
    ///
    /// # Safety
    /// `screen` is from [`screen_new`], not used again.
    pub(super) unsafe fn screen_delete(screen: ScreenShell) {
        cppobj::made::screen_free(screen);
    }

    /// `((DX7Screen*)screen)->mDirectDraw`.
    pub(super) fn screen_display(screen: ScreenShell) -> GxDisplay {
        display(screen).display()
    }

    /// `screen->GetIsFullScreen()`.
    pub(super) fn screen_is_full_screen(screen: ScreenShell) -> bool {
        display(screen).full_screen
    }

    /// `screen->GetCurrentMode()`.
    pub(super) fn screen_current_mode(screen: ScreenShell) -> VideoMode {
        display(screen).current_video_mode()
    }

    /// `screen->GetModeCount()`.
    pub(super) fn screen_mode_count(screen: ScreenShell) -> u32 {
        display(screen).mode_count()
    }

    /// `screen->GetMode(index)`.
    pub(super) fn screen_mode(screen: ScreenShell, index: u32) -> VideoMode {
        display(screen).video_mode(index)
    }

    /// `screen->CreateSurface(description, &surface)`: the result and the surface.
    pub(super) fn screen_create_surface(screen: ScreenShell, description: &mut SurfaceDescription) -> (i32, H) {
        let mut surface = core::ptr::null_mut();
        let result = display(screen).create_surface(&mut RawGx, &mut RawHost, description, &mut surface);
        (result as i32, surface)
    }

    /// `screen->SetTextureManager(manager)`, then `manager->SetScreen(screen)`.
    ///
    /// # Safety
    /// `manager` is a live texture manager.
    pub(super) unsafe fn join_texture_manager(screen: ScreenShell, manager: H) {
        screen.get().texture_manager = manager;
        let manager = cppobj::ManagerShell::from_handle(manager.expose_provenance()).and_then(cppobj::Slot::get);
        manager.expect("a texture manager").set_screen(screen.handle());
    }

    /// `surface->GetAttachedSurface(0)`.
    pub(super) fn surface_attached(s: SurfaceShell) -> H {
        s.surface().first_attached()
    }

    /// `surface->AttachSurface(attached)`.
    pub(super) fn surface_attach(s: SurfaceShell, attached: SurfaceShell) -> i32 {
        let other = attached.surface();
        s.surface().attach_surface(&mut RawGx, &mut RawHost, other) as i32
    }

    /// `(GXSurface*)*(DX7Surface*)surface`.
    pub(super) fn surface_gx(s: SurfaceShell) -> GxSurface {
        s.surface().surface()
    }

    /// `surface->GetWidth()`, `GetHeight()`.
    pub(super) fn surface_size(s: SurfaceShell) -> (u32, u32) {
        (s.logical_size(false), s.logical_size(true))
    }

    /// `surface->Flip(wait)`.
    pub(super) fn surface_flip(s: SurfaceShell, wait: bool) -> i32 {
        s.surface().flip(&mut RawGx, &mut RawHost, wait) as i32
    }

    /// `window->GetClientOrigin()`.
    ///
    /// # Safety
    /// `window` is a live `GEWindow`.
    pub(super) unsafe fn window_origin(window: H) -> [f32; 2] {
        let window = cppobj::WindowShell::from_handle(window.expose_provenance()).and_then(cppobj::Slot::get);
        let origin = *window.expect("a window").origin();
        [origin.x, origin.y]
    }
}

impl EeDx7Rasterizer {
    /// `DX7Rasterizer(inName)` (after the base's constructor); `tnl` makes it the `DX7TnLRasterizer`.
    pub fn create(owner: usize, base: *mut EeGeRasterizer, tnl: bool) -> *mut Self {
        Box::into_raw(Box::new(EeDx7Rasterizer {
            owner,
            base,
            flavor: if tnl { Flavor::Tnl } else { Flavor::Hal },
            screens: Vec::new(),
            activation: (0, 0, 0),
        }))
    }

    /// `~DX7Rasterizer()`.
    ///
    /// # Safety
    /// `p` came from [`EeDx7Rasterizer::create`] and is not used after.
    pub unsafe fn destroy(p: *mut Self) {
        drop(Box::from_raw(p));
    }

    /// The base's record of screen `screen`, borrowed with the rasterizer.
    fn ge(&mut self, screen: u32) -> &mut EeGeRastScreen {
        // SAFETY: `self.base` is the live base object this rasterizer was made with; `screen` is one of its screens
        unsafe { (*self.base).screen_mut(screen) }
    }

    fn device_of(&self, screen: u32) -> GxDevice {
        self.screens[screen as usize].device.expect("an activated screen's device")
    }

    // ---- activation -------------------------------------------------------------------------------------------------

    /// `ActivateRasterizer`: the DirectDraw devices enumerated into screens, then the active rasterizer: the status
    /// and the screens found valid (the base adds them).
    ///
    /// # Safety
    /// `p` is live and not borrowed elsewhere during the enumeration (it is the enumeration callback's context).
    pub unsafe fn activate_rasterizer(p: *mut Self) -> (isize, Vec<ScreenShell>) {
        let before = (*p).screens.len();
        let status = direct_draw_enumerate(device_enumerated, p.cast());
        let this = &mut *p;
        let status = raster::finish_activation(&mut RawHost, &mut Enumeration(this), status);
        (status as isize, this.screens[before..].iter().filter_map(|s| s.screen).collect())
    }

    /// `AddValidScreen`: a fresh DX7 record (the base adds its own when the activation returns).
    fn add_valid_screen(&mut self, screen: ScreenShell) {
        self.screens.push(ScreenState { screen: Some(screen), ..Default::default() });
    }

    /// `ActivateScreen(screen, manager, window, ...)`: `width`, `height` are the window's.
    #[allow(clippy::too_many_arguments)]
    pub fn activate_screen(
        &mut self,
        screen: u32,
        manager: H,
        window: H,
        width: u32,
        height: u32,
        back_buffers: u32,
        z_buffer: bool,
        z_format: u32,
    ) -> i32 {
        self.activation = (screen, manager as usize, window as usize);
        raster::activate_screen(&mut Activation(self), width, height, back_buffers, z_buffer, z_format)
    }

    /// `ActivateTheScreen`: the device on the secondary surface (a `DX7Surface`).
    fn activate_the_screen(&mut self, screen: u32, secondary: SurfaceShell) -> i32 {
        let flavor = self.flavor;
        let state = &mut self.screens[screen as usize];
        let dd = objects::screen_display(state.screen.expect("a valid screen"));
        let (target, (width, height)) = (objects::surface_gx(secondary), objects::surface_size(secondary));
        raster::activate_the_screen(&mut RawGx, &mut RawHost, state, dd, target, width, height, flavor)
    }

    /// The activation's commit: the texture manager and the screen joined, the base record's surfaces and window, the
    /// render target (referenced).
    fn commit_activation(&mut self, primary: SurfaceShell, secondary: SurfaceShell) {
        let (screen, manager, window) = self.activation;
        let gscreen = self.ge(screen).screen;
        // SAFETY: the activation's texture manager is live
        unsafe { objects::join_texture_manager(gscreen, manager as H) };
        let g = self.ge(screen);
        g.primary_surface = Some(primary);
        g.texture = NULL;
        g.render_target = None;
        g.secondary_surface = Some(secondary);
        g.window = window as H;
        g.is_screen_activated = true;
        secondary.shared().reference(); // the record's
        self.target_secondary(screen);
    }

    /// `Deactivate`: each screen's lights, device and Direct3D released and its screen deleted, then the base's.
    pub fn deactivate(&mut self) {
        for state in &mut self.screens {
            if let Some(device) = state.device.take() {
                // the device's lights (`RemoveAllLights`): the renderer's scene lights
                crate::gx::ffi::with_renderer(|r| r.scene_lights_mut().clear());
                RawGx.release_device(device);
            }
            if let Some(direct3d) = state.direct3d.take() {
                RawGx.release_display(direct3d);
            }
            if let Some(screen) = state.screen.take() {
                // SAFETY: the screen this rasterizer made (`screen_new`), deleted once
                unsafe { objects::screen_delete(screen) };
            }
        }
        self.screens.clear();
        // SAFETY: `self.base` is live
        unsafe { (*self.base).deactivate() };
    }

    // ---- scene, clears, memory ---------------------------------------------------------------------------------------

    /// `BeginScene(secondary)`: the screen's secondary surface (the game's only render target) the target, then the
    /// scene (9 when the surface is lost).
    pub fn begin_scene(&mut self, screen: u32) -> i32 {
        self.target_secondary(screen);
        raster::begin_scene(&mut RawGx, &mut RawHost, self.device_of(screen))
    }

    /// Finish the active scene on this screen's device.
    pub fn end_scene(&self, screen: u32) -> i32 {
        raster::end_scene(&mut RawGx, &mut RawHost, self.device_of(screen))
    }

    /// `Clear`.
    pub fn clear(&self, rect: [f32; 4], rgb: [f32; 3], screen: u32) -> i32 {
        raster::clear(&mut RawGx, &mut RawHost, self.device_of(screen), rect, rgb)
    }

    /// `ClearZBuffer`.
    pub fn clear_z(&self, rect: [f32; 4], z: f32, screen: u32) -> i32 {
        raster::clear_z(&mut RawGx, &mut RawHost, self.device_of(screen), rect, z)
    }

    /// `GetTotalVideoMemory`: the bytes, or the error when the card's memory cannot be read.
    pub fn total_video_memory(&self, screen: u32) -> Result<u32, i32> {
        let dd = objects::screen_display(self.screens[screen as usize].screen.expect("a valid screen"));
        match raster::video_memory(&mut RawGx, dd) {
            (K_OK, total, _) => Ok(total),
            (error, _, _) => Err(error),
        }
    }

    /// `GetCanModulateTextureAlpha`.
    pub fn can_modulate_texture_alpha(&self, screen: u32) -> bool {
        self.screens[screen as usize].can_modulate_texture_alpha
    }

    // ---- target, viewport ------------------------------------------------------------------------------------------

    /// `SetRenderTarget(secondary)`: the screen's secondary surface the device's target, referenced while it is.
    fn target_secondary(&mut self, screen: u32) {
        let (current, target) = (self.ge(screen).render_target, self.ge(screen).secondary_surface);
        if target == current {
            return;
        }
        let target = target.expect("an activated screen's secondary surface");
        // the record's surfaces are referenced: the current target since it was set, the secondary since the
        // activation
        if let Some(current) = current {
            current.shared().release();
        }
        target.shared().reference();
        let (gx_target, (width, height)) = (objects::surface_gx(target), objects::surface_size(target));
        self.ge(screen).render_target = Some(target);
        raster::set_render_target(&mut RawGx, &mut self.screens[screen as usize], gx_target, width, height);
    }

    /// `SetViewport`: the base's, then the device viewport and depth range.
    pub fn set_viewport(&mut self, viewport: &GeViewport, screen: u32) {
        self.ge(screen).viewport = *viewport;
        let r = viewport.view_rectangle;
        raster::set_viewport(
            &mut RawGx,
            &mut self.screens[screen as usize],
            [r.left, r.top, r.right, r.bottom],
            viewport.near_depth,
            viewport.far_depth,
        );
    }

    // ---- presentation ---------------------------------------------------------------------------------------------------

    /// `ShowScene`: the frame statistics (the clock read every 12 frames), then the flip (full screen) or the blit to
    /// the window's client area.
    pub fn show_scene(&mut self, screen: u32) -> i32 {
        let g = self.ge(screen);
        let mut stats = FrameStats {
            frame_counter: g.counters[0] as u32,
            scene_polys: g.counters[1] as u32,
            last_time: g.counters[2] as u32,
            texture_changes: g.counters[3] as u32,
            drawn_poly_count: g.drawn_poly_count as u32,
            drawn_poly_area: g.drawn_poly_area,
            area_per_frame: g.drawn_poly_area_per_frame,
            area_per_second: g.drawn_poly_area_per_second,
            polys_per_frame: g.drawn_polys_per_frame,
            polys_per_second: g.drawn_polys_per_second,
            frames_per_second: g.frames_per_second,
            scene_polys_per_frame: g.scene_polys_per_frame,
            scene_polys_per_second: g.scene_polys_per_second,
            texture_changes_per_frame: g.total_texture_changes_per_frame,
        };
        let time = if stats.frame_counter.wrapping_add(1) == 12 { ee_base::time::current_time() } else { 0 };
        raster::update_frame_stats(&mut stats, time);
        g.counters = [
            stats.frame_counter as u32,
            stats.scene_polys as u32,
            stats.last_time as u32,
            stats.texture_changes as u32,
        ];
        g.drawn_poly_count = stats.drawn_poly_count as u32;
        g.drawn_poly_area = stats.drawn_poly_area;
        g.drawn_poly_area_per_frame = stats.area_per_frame;
        g.drawn_poly_area_per_second = stats.area_per_second;
        g.drawn_polys_per_frame = stats.polys_per_frame;
        g.drawn_polys_per_second = stats.polys_per_second;
        g.frames_per_second = stats.frames_per_second;
        g.scene_polys_per_frame = stats.scene_polys_per_frame;
        g.scene_polys_per_second = stats.scene_polys_per_second;
        g.total_texture_changes_per_frame = stats.texture_changes_per_frame;

        let (primary_surface, gscreen, secondary_surface, window, wait) =
            (g.primary_surface, g.screen, g.secondary_surface, g.window, g.wait_for_vsync);
        let primary_surface = primary_surface.expect("an activated screen's primary surface");
        let primary = objects::surface_gx(primary_surface);
        let full_screen = objects::screen_is_full_screen(gscreen);
        let (mut secondary, mut width, mut height, mut origin) = (None, 0, 0, [0.0f32; 2]);
        if !full_screen {
            let secondary_surface = secondary_surface.expect("an activated screen's secondary surface");
            secondary = Some(objects::surface_gx(secondary_surface));
            (width, height) = objects::surface_size(secondary_surface);
            // SAFETY: the activated screen's live window
            origin = unsafe { objects::window_origin(window) };
        }
        raster::show_scene(&mut RawGx, &mut RawHost, full_screen, primary, secondary, width, height, origin, || {
            objects::surface_flip(primary_surface, wait)
        })
    }
}

/// `ActivateScreen`'s host: the rasterizer in its activation.
struct Activation<'a>(&'a mut EeDx7Rasterizer);

impl Activation<'_> {
    fn screen(&mut self) -> ScreenShell {
        let screen = self.0.activation.0;
        self.0.ge(screen).screen
    }
}

/// The shell of a surface the activation made (its handles are the screen's `CreateSurface`'s and
/// `GetAttachedSurface`'s, live through the activation).
fn made(surface: H) -> SurfaceShell {
    // SAFETY: as above: the raster algorithm passes back only the surfaces this activation's calls returned
    unsafe { objects::shell(surface) }.expect("a surface the activation made")
}

impl RasterHost for Activation<'_> {
    fn is_full_screen(&mut self) -> bool {
        objects::screen_is_full_screen(self.screen())
    }
    fn current_mode(&mut self) -> VideoMode {
        objects::screen_current_mode(self.screen())
    }
    fn mode_count(&mut self) -> u32 {
        objects::screen_mode_count(self.screen())
    }
    fn mode(&mut self, index: u32) -> VideoMode {
        objects::screen_mode(self.screen(), index)
    }
    fn create_surface(&mut self, description: &mut SurfaceDescription) -> (i32, H) {
        objects::screen_create_surface(self.screen(), description)
    }
    fn attached_surface(&mut self, surface: H) -> H {
        objects::surface_attached(made(surface))
    }
    fn attach_surface(&mut self, surface: H, attached: H) -> i32 {
        objects::surface_attach(made(surface), made(attached))
    }
    fn dereference(&mut self, surface: H) {
        made(surface).shared().release();
    }
    fn activate_the_screen(&mut self, _primary: H, secondary: H) -> i32 {
        let screen = self.0.activation.0;
        self.0.activate_the_screen(screen, made(secondary))
    }
    fn commit_activation(&mut self, primary: H, secondary: H) {
        self.0.commit_activation(made(primary), made(secondary));
    }
    fn verify(&mut self, ok: bool, line: u32) {
        if !ok {
            ee_base::error::verify("DX7Rasterizer", line, "a != 0");
        }
    }
}

/// `ActivateRasterizer`'s enumeration host.
struct Enumeration<'a>(&'a mut EeDx7Rasterizer);

impl EnumerationHost for Enumeration<'_> {
    type Screen = ScreenShell;
    fn new_screen(&mut self, dd: GxDisplay, description: &[u8], attached: bool, primary: bool) -> ScreenShell {
        let name = CString::new(description).unwrap_or_default();
        objects::screen_new(dd, &name, attached, primary)
    }
    fn screen_is_valid(&mut self, screen: ScreenShell) -> bool {
        let dd = objects::screen_display(screen);
        raster::is_screen_valid(&mut RawGx, &mut RawHost, dd, self.0.flavor)
    }
    fn add_valid_screen(&mut self, screen: ScreenShell) {
        self.0.add_valid_screen(screen);
    }
    fn delete_screen(&mut self, screen: ScreenShell) {
        // SAFETY: the screen `new_screen` made, not kept
        unsafe { objects::screen_delete(screen) };
    }
    fn set_active(&mut self) {
        set_active(self.0.owner as *mut c_void)
    }
}

/// `DX7DirectDrawEnumerateExCallback`: `context` is the rasterizer [`EeDx7Rasterizer::activate_rasterizer`] enumerates for.
unsafe extern "C" fn device_enumerated(
    guid: *mut c_void,
    description: *mut c_char,
    _name: *mut c_char,
    context: *mut c_void,
    monitor: *mut c_void,
) -> i32 {
    let bytes = core::ffi::CStr::from_ptr(description).to_bytes().to_vec();
    raster::on_device_enumerated(
        &mut RawGx,
        &mut RawHost,
        &mut Enumeration(&mut *context.cast::<EeDx7Rasterizer>()),
        guid.is_null(),
        monitor.is_null(),
        &bytes,
    );
    1 // TRUE: keep enumerating
}
