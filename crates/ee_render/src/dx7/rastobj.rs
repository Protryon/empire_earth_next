//! `DX7Rasterizer` (`Common/DX7Rasterizer*.cpp`; `DX7TnLRasterizer` is its T&L flavour): the per-screen DX7 records
//! and what the game still asks of the class (the screens' activation and deactivation, the scene's begin and end,
//! the clears, the render target and viewport, the presentation, the video memory and the card's quirks), over the
//! GERasterizer base's Rust object (`ge::rastobj`: its screen records and statics are read and written here
//! directly). The screens, surfaces and windows it holds are handles to their Rust objects (`ge::cppobj`), called
//! through the typed functions of [`objects`].
//!
//! Every method that reaches GX takes the caller's `gx` (design note "the graphics system without a global", step
//! (b)): nothing here locks the graphics system itself.
#![allow(clippy::missing_safety_doc, clippy::unnecessary_cast)]

use std::ffi::CString;

use crate::ge::cppobj::made::OwnedScreen;
use crate::ge::cppobj::{ManagerShell, ScreenShell, SurfaceShell, WindowShell};
use crate::ge::rastobj::{set_active, EeGeRastScreen, EeGeRasterizer, RasterizerId};
use crate::ge::viewport::GeViewport;

use crate::dx7::api::*;
use crate::dx7::gx::{direct_draw_enumerate, RawHost};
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
}

/// The rasterizer's calls on the screens, surfaces and windows it holds: each handle is its Rust object's
/// (`ge::cppobj`: a `GEScreen` a [`ScreenShell`](crate::ge::cppobj::ScreenShell), a `GESurface` a
/// [`SurfaceShell`](crate::ge::cppobj::SurfaceShell) over its [`EeDx7Surface`](crate::dx7::surfobj::EeDx7Surface),
/// a `GEWindow` an `EeGeWin`).
mod objects {
    use core::ffi::CStr;

    use super::OwnedScreen;
    use crate::dx7::api::{Gx, GxDisplay, GxSurface, SurfaceDescription};
    use crate::dx7::gx::RawHost;
    use crate::dx7::screen::VideoMode;
    use crate::dx7::scrobj::EeDx7Screen;
    use crate::ge::cppobj::{self, ManagerShell, ScreenShell, SurfaceShell, WindowShell};

    fn display<'a>(screen: ScreenShell) -> &'a mut EeDx7Screen {
        screen.get().dx7.as_deref_mut().expect("screen initialized")
    }

    /// `new DX7Screen(NULL, dd, name, attached, shares_primary)`, as its `GEScreen`.
    pub(super) fn screen_new<G: Gx>(
        gx: &mut G,
        dd: GxDisplay,
        name: &CStr,
        attached: bool,
        shares_primary: bool,
    ) -> OwnedScreen {
        cppobj::made::screen_make(gx, dd, &name.to_string_lossy(), attached, shares_primary)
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
    pub(super) fn screen_create_surface<G: Gx>(
        gx: &mut G,
        screen: ScreenShell,
        description: &mut SurfaceDescription,
    ) -> (i32, Option<SurfaceShell>) {
        let mut surface = None;
        let result = display(screen).create_surface(gx, &mut RawHost, description, &mut surface);
        (result as i32, surface)
    }

    /// `screen->SetTextureManager(manager)`, then `manager->SetScreen(screen)`.
    pub(super) fn join_texture_manager(screen: ScreenShell, manager: ManagerShell) {
        screen.get().texture_manager = core::ptr::with_exposed_provenance_mut(manager.handle());
        manager.get().expect("a texture manager").set_screen(screen.handle());
    }

    /// `surface->GetAttachedSurface(0)`.
    pub(super) fn surface_attached(s: SurfaceShell) -> Option<SurfaceShell> {
        s.surface().first_attached()
    }

    /// `surface->AttachSurface(attached)`.
    pub(super) fn surface_attach<G: Gx>(gx: &mut G, s: SurfaceShell, attached: SurfaceShell) -> i32 {
        let other = attached.surface();
        s.surface().attach_surface(gx, &mut RawHost, other) as i32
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
    pub(super) fn surface_flip<G: Gx>(gx: &mut G, s: SurfaceShell, wait: bool) -> i32 {
        s.surface().flip(gx, &mut RawHost, wait) as i32
    }

    /// `window->GetClientOrigin()`.
    pub(super) fn window_origin(window: WindowShell) -> [f32; 2] {
        let origin = *window.get().origin();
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
        }))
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
    pub fn activate_rasterizer<G: Gx>(&mut self, gx: &mut G) -> (isize, Vec<ScreenShell>) {
        let before = self.screens.len();
        // `DX7DirectDrawEnumerateExCallback` for each display
        let status = direct_draw_enumerate(|guid_is_null, description, monitor_is_null| {
            let enumeration = &mut Enumeration(self);
            raster::on_device_enumerated(gx, &mut RawHost, enumeration, guid_is_null, monitor_is_null, description);
        });
        let status = raster::finish_activation(&mut RawHost, &mut Enumeration(self), status);
        (status as isize, self.screens[before..].iter().map(ScreenState::shell).collect())
    }

    /// `AddValidScreen`: a fresh DX7 record (the base adds its own when the activation returns).
    fn add_valid_screen(&mut self, screen: OwnedScreen) {
        self.screens.push(ScreenState { screen: Some(screen), ..Default::default() });
    }

    /// `ActivateScreen(screen, manager, window, ...)`: `width`, `height` are the window's.
    #[allow(clippy::too_many_arguments)]
    pub fn activate_screen<G: Gx>(
        &mut self,
        gx: &mut G,
        screen: u32,
        manager: ManagerShell,
        window: WindowShell,
        width: u32,
        height: u32,
        back_buffers: u32,
        z_buffer: bool,
        z_format: crate::gestate::PixelFormatId,
    ) -> i32 {
        let mut activation = Activation { rasterizer: self, gx, screen, manager, window };
        raster::activate_screen(&mut activation, width, height, back_buffers, z_buffer, z_format)
    }

    /// `ActivateTheScreen`: the device on the secondary surface (a `DX7Surface`).
    fn activate_the_screen<G: Gx>(&mut self, gx: &mut G, screen: u32, secondary: SurfaceShell) -> i32 {
        let flavor = self.flavor;
        let state = &mut self.screens[screen as usize];
        let dd = objects::screen_display(state.shell());
        let (target, (width, height)) = (objects::surface_gx(secondary), objects::surface_size(secondary));
        raster::activate_the_screen(gx, &mut RawHost, state, dd, target, width, height, flavor)
    }

    /// The activation's commit: the texture manager and the screen joined, the base record's surfaces and window, the
    /// render target (referenced).
    fn commit_activation<G: Gx>(
        &mut self,
        gx: &mut G,
        activation: (u32, ManagerShell, WindowShell),
        surfaces: [SurfaceShell; 2],
    ) {
        let ((screen, manager, window), [primary, secondary]) = (activation, surfaces);
        let gscreen = self.ge(screen).screen;
        objects::join_texture_manager(gscreen, manager);
        let g = self.ge(screen);
        g.primary_surface = Some(primary);
        g.texture = NULL;
        g.render_target = None;
        g.secondary_surface = Some(secondary);
        g.window = Some(window);
        g.is_screen_activated = true;
        secondary.shared().reference(); // the record's
        self.target_secondary(gx, screen);
    }

    /// `Deactivate`: each screen's lights, device and Direct3D released and its screen deleted, then the base's.
    pub fn deactivate<G: Gx>(&mut self, gx: &mut G) {
        for state in &mut self.screens {
            if let Some(device) = state.device.take() {
                gx.remove_all_lights(device);
                gx.release_device(device);
            }
            if let Some(direct3d) = state.direct3d.take() {
                gx.release_display(direct3d);
            }
            if let Some(screen) = state.screen.take() {
                screen.destroy(gx); // the screen this rasterizer made
            }
        }
        self.screens.clear();
        // SAFETY: `self.base` is live
        unsafe { (*self.base).deactivate(gx) };
    }

    // ---- scene, clears, memory ---------------------------------------------------------------------------------------

    /// `BeginScene(secondary)`: the screen's secondary surface (the game's only render target) the target, then the
    /// scene (9 when the surface is lost).
    pub fn begin_scene<G: Gx>(&mut self, gx: &mut G, screen: u32) -> i32 {
        self.target_secondary(gx, screen);
        raster::begin_scene(gx, &mut RawHost, self.device_of(screen))
    }

    /// Finish the active scene on this screen's device.
    pub fn end_scene<G: Gx>(&self, gx: &mut G, screen: u32) -> i32 {
        raster::end_scene(gx, &mut RawHost, self.device_of(screen))
    }

    /// `Clear`.
    pub fn clear<G: Gx>(&self, gx: &mut G, rect: [f32; 4], rgb: [f32; 3], screen: u32) -> i32 {
        raster::clear(gx, &mut RawHost, self.device_of(screen), rect, rgb)
    }

    /// `ClearZBuffer`.
    pub fn clear_z<G: Gx>(&self, gx: &mut G, rect: [f32; 4], z: f32, screen: u32) -> i32 {
        raster::clear_z(gx, &mut RawHost, self.device_of(screen), rect, z)
    }

    /// `GetTotalVideoMemory`: the bytes, or the error when the card's memory cannot be read.
    pub fn total_video_memory<G: Gx>(&self, gx: &mut G, screen: u32) -> Result<u32, i32> {
        let dd = objects::screen_display(self.screens[screen as usize].shell());
        match raster::video_memory(gx, dd) {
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
    fn target_secondary<G: Gx>(&mut self, gx: &mut G, screen: u32) {
        let (current, target) = (self.ge(screen).render_target, self.ge(screen).secondary_surface);
        if target == current {
            return;
        }
        let target = target.expect("an activated screen's secondary surface");
        // the record's surfaces are referenced: the current target since it was set, the secondary since the
        // activation
        if let Some(current) = current {
            current.shared().release(gx);
        }
        target.shared().reference();
        let (gx_target, (width, height)) = (objects::surface_gx(target), objects::surface_size(target));
        self.ge(screen).render_target = Some(target);
        raster::set_render_target(gx, &mut self.screens[screen as usize], gx_target, width, height);
    }

    /// `SetViewport`: the base's, then the device viewport and depth range.
    pub fn set_viewport<G: Gx>(&mut self, gx: &mut G, viewport: &GeViewport, screen: u32) {
        self.ge(screen).viewport = *viewport;
        let r = viewport.view_rectangle;
        raster::set_viewport(
            gx,
            &mut self.screens[screen as usize],
            [r.left, r.top, r.right, r.bottom],
            viewport.near_depth,
            viewport.far_depth,
        );
    }

    // ---- presentation ---------------------------------------------------------------------------------------------------

    /// `ShowScene`: the frame statistics (the clock read every 12 frames), then the flip (full screen) or the blit to
    /// the window's client area.
    pub fn show_scene<G: Gx>(&mut self, gx: &mut G, screen: u32) -> i32 {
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
            origin = objects::window_origin(window.expect("an activated screen's window"));
        }
        let flip = |gx: &mut G| objects::surface_flip(gx, primary_surface, wait);
        raster::show_scene(gx, &mut RawHost, full_screen, primary, secondary, width, height, origin, flip)
    }
}

/// `ActivateScreen`'s host: the rasterizer in its activation (`ActivateScreen`'s screen, texture manager and window).
struct Activation<'a, G: Gx> {
    rasterizer: &'a mut EeDx7Rasterizer,
    gx: &'a mut G,
    screen: u32,
    manager: ManagerShell,
    window: WindowShell,
}

impl<G: Gx> Activation<'_, G> {
    fn screen(&mut self) -> ScreenShell {
        self.rasterizer.ge(self.screen).screen
    }
}

impl<G: Gx> RasterHost for Activation<'_, G> {
    type Surface = SurfaceShell;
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
    fn create_surface(&mut self, description: &mut SurfaceDescription) -> (i32, Option<SurfaceShell>) {
        let screen = self.screen();
        objects::screen_create_surface(self.gx, screen, description)
    }
    fn attached_surface(&mut self, surface: SurfaceShell) -> Option<SurfaceShell> {
        objects::surface_attached(surface)
    }
    fn attach_surface(&mut self, surface: SurfaceShell, attached: SurfaceShell) -> i32 {
        objects::surface_attach(self.gx, surface, attached)
    }
    fn dereference(&mut self, surface: SurfaceShell) {
        surface.shared().release(self.gx);
    }
    fn activate_the_screen(&mut self, _primary: SurfaceShell, secondary: Option<SurfaceShell>) -> i32 {
        // the game always activates with a back buffer or an offscreen target
        self.rasterizer.activate_the_screen(self.gx, self.screen, secondary.expect("a secondary surface"))
    }
    fn commit_activation(&mut self, primary: SurfaceShell, secondary: Option<SurfaceShell>) {
        let activation = (self.screen, self.manager, self.window);
        self.rasterizer.commit_activation(self.gx, activation, [primary, secondary.expect("a secondary surface")]);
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
    type Screen = OwnedScreen;
    fn new_screen<G: Gx>(
        &mut self,
        gx: &mut G,
        dd: GxDisplay,
        description: &[u8],
        attached: bool,
        primary: bool,
    ) -> OwnedScreen {
        let name = CString::new(description).unwrap_or_default();
        objects::screen_new(gx, dd, &name, attached, primary)
    }
    fn screen_is_valid<G: Gx>(&mut self, gx: &mut G, screen: &OwnedScreen) -> bool {
        let dd = objects::screen_display(screen.shell());
        raster::is_screen_valid(gx, &mut RawHost, dd, self.0.flavor)
    }
    fn add_valid_screen(&mut self, screen: OwnedScreen) {
        self.0.add_valid_screen(screen);
    }
    fn delete_screen<G: Gx>(&mut self, gx: &mut G, screen: OwnedScreen) {
        screen.destroy(gx); // not kept
    }
    fn set_active(&mut self) {
        set_active(RasterizerId::from_address(self.0.owner))
    }
}
