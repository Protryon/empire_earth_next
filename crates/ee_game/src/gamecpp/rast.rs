//! The rasterizer's render states set by Rust directly (game core lane, round 13): the Graphics Thread's host
//! cases that only called a `GERasterizer` member forwarding to the rasterizer's Rust objects (lle/GERasterizer.h:
//! `SetFog`, `SetLighting`, `SetZBuffer`, ..., `ClearZBuffer`, `Clear`, `GetFog`) are calls of those objects'
//! functions here. [`rast`] asks the host once for the current rasterizer's two objects and the screen
//! (`gRasterizer`, `gScreenIndex`); each method is the member's one statement. Only a game with a window draws (the
//! tour). The textures' stage setters and `Reference` likewise (`tex_*`), and the
//! terrain render state's reads.

use ee_base::math::types::GeRectangle;
use ee_render::dx7::gx::SystemGx;
use ee_render::dx7::rastobj::EeDx7Rasterizer;
use ee_render::ge::cppobj;
use ee_render::ge::rastobj::{EeGeRastScreen, EeGeRastState, EeGeRasterizer, RasterizerId};
pub(crate) use ee_render::ge::texobj_tex::StageSetting;
use ee_render::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};
use ee_render::geval::viewport::GeViewport;
use ee_render::renderer::scene_state::SceneState;
use ee_render::renderer::terrain_state::TerrainRender;
use ee_render::renderer::Renderer;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `kZBufferDisabled`.
#[cfg(test)]
pub(crate) const Z_BUFFER_DISABLED: u32 = ZBufferMode::Disabled as u32;
/// `kZBufferTestOnly`.
pub(crate) const Z_BUFFER_TEST_ONLY: u32 = ZBufferMode::TestOnly as u32;
/// `kCompareLess`.
#[cfg_attr(test, allow(dead_code))] // (the command units' arrow, screens cu_direct.rs, not built for the tests)
pub(crate) const COMPARE_LESS: u32 = CompareFunction::Less as u32;
/// `kCompareLessEqual`.
pub(crate) const COMPARE_LESS_EQUAL: u32 = CompareFunction::LessEqual as u32;
/// `kCullNone`.
pub(crate) const CULL_NONE: u32 = CullMode::None as u32;
/// `kBlendSrcAlpha`.
pub(crate) const BLEND_SRC_ALPHA: u32 = BlendFactor::SrcAlpha as u32;
/// `kBlendInvSrcAlpha`.
pub(crate) const BLEND_INV_SRC_ALPHA: u32 = BlendFactor::InvSrcAlpha as u32;

/// The current rasterizer's Rust objects (`mDX7`, `mRust`) and the current screen.
#[derive(Clone, Copy)]
pub(crate) struct Rast {
    dx7: *mut EeDx7Rasterizer,
    ge: *mut EeGeRasterizer,
    screen: u32,
}

/// `gRasterizer`: the rasterizer the start-up or the settings selected (its record's address; 0 for none).
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// `gRasterizer` (None before the start-up selects one).
pub(crate) fn current() -> Option<RasterizerId> {
    RasterizerId::from_address(CURRENT.load(Ordering::Relaxed))
}

/// `gRasterizer = rasterizer`.
pub(crate) fn select(rasterizer: Option<RasterizerId>) {
    CURRENT.store(rasterizer.map_or(0, RasterizerId::address), Ordering::Relaxed);
}

/// `gRasterizer`'s two Rust objects (its GE and DX7 rasterizers); null before the start-up selects one.
pub(crate) fn rasterizer_objects() -> (*mut EeGeRasterizer, *mut EeDx7Rasterizer) {
    objects_of(current())
}

/// A rasterizer's two Rust objects (null for none). It must be one the start-up made.
fn objects_of(rasterizer: Option<RasterizerId>) -> (*mut EeGeRasterizer, *mut EeDx7Rasterizer) {
    let Some(rasterizer) = rasterizer else {
        return (std::ptr::null_mut(), std::ptr::null_mut());
    };
    let game = rasterizer.record().expect("a rasterizer of the start-up's");
    (game.rust(), game.dx7())
}

/// `gScreenIndex` (a reference to the preferences' `mScreenID`: global_objects.rs).
pub(crate) fn screen_index() -> u32 {
    super::records::with_settings(|s| s.mScreenID) as u32
}

/// `gRasterizer` on `gScreenIndex`.
pub(crate) fn rast() -> Rast {
    rast_on(screen_index())
}

/// A rasterizer (one of `GERasterizer::GetRasterizer`'s) on a screen.
pub(crate) fn rast_of(rasterizer: Option<RasterizerId>, screen: u32) -> Rast {
    let (ge, dx7) = objects_of(rasterizer);
    Rast { dx7, ge, screen }
}

/// `gRasterizer` on a screen.
pub(crate) fn rast_on(screen: u32) -> Rast {
    let (ge, dx7) = rasterizer_objects();
    Rast { dx7, ge, screen }
}

/// One of `gRasterizer`'s two objects, borrowed for one call.
fn borrow_for_call<T, R>(object: *mut T, f: impl FnOnce(&mut T) -> R) -> R {
    assert!(!object.is_null(), "rasterizer not initialized");
    // SAFETY: `gRasterizer`'s objects live from the start-up to the shutdown, used by one thread at a time; the
    // borrow ends with the call
    f(unsafe { &mut *object })
}

impl Rast {
    /// The DX7 rasterizer, borrowed for one call, with the GX it calls (each GX call locks the graphics system until
    /// the frame driver hands it down: design note "the graphics system without a global", step (c)).
    fn with_dx7<R>(self, f: impl FnOnce(&mut EeDx7Rasterizer, &mut SystemGx<'_>) -> R) -> R {
        crate::graphics_owner::with_gx(|gx| borrow_for_call(self.dx7, |d| f(d, gx)))
    }

    /// The DX7 rasterizer and its GE base (two objects), borrowed for one call, with the GX it calls.
    fn with_dx7_base<R>(self, f: impl FnOnce(&mut EeDx7Rasterizer, &mut EeGeRasterizer, &mut SystemGx<'_>) -> R) -> R {
        crate::graphics_owner::with_gx(|gx| {
            borrow_for_call(self.dx7, |d| borrow_for_call(self.ge, |base| f(d, base, gx)))
        })
    }

    /// The GE rasterizer, borrowed for one call (a screen record borrowed from it cannot outlive the call nor be
    /// kept across a deactivation).
    fn with_base<R>(self, f: impl FnOnce(&mut EeGeRasterizer) -> R) -> R {
        borrow_for_call(self.ge, f)
    }

    /// Copy just the requested field of the screen's record.
    fn read_screen<T: Copy>(self, field: fn(&EeGeRastScreen) -> T) -> T {
        self.with_base(|base| field(base.screen(self.screen)))
    }
    fn set_screen_state(self, state: EeGeRastState, value: isize) {
        self.with_base(|base| base.screen_mut(self.screen).set_state(state, value));
    }
    #[cfg(not(test))]
    pub(crate) fn frames_per_second(self) -> f32 {
        self.read_screen(|state| state.frames_per_second)
    }
    pub(crate) fn window_handle(self) -> usize {
        self.read_screen(|state| state.window.map_or(0, cppobj::WindowShell::handle))
    }
    /// `GetPrimarySurface(screen)`: the screen's primary surface (none before its activation).
    pub(crate) fn primary_surface(self) -> Option<cppobj::SurfaceShell> {
        self.read_screen(|state| state.primary_surface)
    }
    /// `GetSecondarySurface(screen)`: the screen's secondary surface (none before its activation).
    #[cfg_attr(test, allow(dead_code))] // (won_glue.rs's game host, not built for the tests)
    pub(crate) fn secondary_surface(self) -> Option<cppobj::SurfaceShell> {
        self.read_screen(|state| state.secondary_surface)
    }
    /// `SetFogType` (only recorded in the screen's state).
    pub(crate) fn set_fog_type(self, kind: u32) {
        self.set_screen_state(EeGeRastState::FogType, kind as isize)
    }
    /// `SetProjectionMode` (only recorded in the screen's state).
    pub(crate) fn set_projection_mode(self, mode: u32) {
        self.set_screen_state(EeGeRastState::ProjectionMode, mode as isize)
    }
    /// `SetWaitForVSync` (only recorded in the screen's state).
    pub(crate) fn set_wait_for_vsync(self, state: bool) {
        self.set_screen_state(EeGeRastState::WaitForVSync, state as isize)
    }
    /// `ShowScene`.
    pub(crate) fn show_scene(self) -> i32 {
        self.with_dx7_base(|d, base, gx| d.show_scene(gx, base, self.screen))
    }
    /// `ShowScene` on the GX of a caller that holds the graphics system.
    #[cfg(not(test))]
    pub(crate) fn show_scene_on(self, gx: &mut impl ee_render::dx7::api::Gx) -> i32 {
        borrow_for_call(self.dx7, |d| borrow_for_call(self.ge, |base| d.show_scene(gx, base, self.screen)))
    }
    /// `BeginScene(secondary)`: the scene on the screen's secondary surface.
    #[cfg(not(test))]
    pub(crate) fn begin_scene(self, gx: &mut impl ee_render::dx7::api::Gx) -> i32 {
        borrow_for_call(self.dx7, |d| borrow_for_call(self.ge, |base| d.begin_scene(gx, base, self.screen)))
    }
    /// `Activate`.
    pub(crate) fn activate(self, gx: &mut dyn ee_render::dx7::api::Gx) -> i64 {
        self.with_base(|base| base.activate(gx)) as i64
    }
    /// `EndScene`.
    #[cfg(not(test))]
    pub(crate) fn end_scene(self, gx: &mut impl ee_render::dx7::api::Gx) -> i32 {
        borrow_for_call(self.dx7, |d| d.end_scene(gx, self.screen))
    }
    /// `Deactivate`.
    pub(crate) fn deactivate(self, mut gx: &mut dyn ee_render::dx7::api::Gx) {
        borrow_for_call(self.dx7, |d| borrow_for_call(self.ge, |base| d.deactivate(&mut gx, base)));
    }
    /// `GetIsActivated`.
    pub(crate) fn is_activated(self) -> bool {
        self.with_base(|base| base.is_activated())
    }
    /// `GetScreenCount`.
    pub(crate) fn screen_count(self) -> u32 {
        self.with_base(|base| base.screen_count() as u32)
    }
    /// `GetName()`: the rasterizer's name (its bytes).
    pub(crate) fn name(self) -> Vec<u8> {
        self.with_name(|name| name.bytes().to_vec())
    }
    /// `GetName()`, lent to `f`.
    pub(crate) fn with_name<R>(self, f: impl FnOnce(&ee_base::ustring::UString) -> R) -> R {
        self.with_base(|base| f(base.name()))
    }
    /// `GetScreen(screen)`: the screen.
    #[cfg(not(test))]
    fn screen_shell(self) -> cppobj::ScreenShell {
        self.read_screen(|state| state.screen)
    }
    /// Borrow only the display owned by this rasterizer slot. Never retain it
    /// after returning or across reconfiguration of the rasterizer.
    #[cfg(not(test))]
    pub(crate) fn with_display<R>(
        self,
        visit: impl FnOnce(&mut ee_render::dx7::scrobj::EeDx7Screen) -> R,
    ) -> Option<R> {
        self.screen_shell().get().dx7.as_deref_mut().map(visit)
    }
    /// `GetRenderTarget(screen)`: the screen's render target (none before its activation).
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn render_target(self) -> Option<cppobj::SurfaceShell> {
        self.read_screen(|state| state.render_target)
    }
    /// `GetTotalVideoMemory(screen)`: the bytes, None when the card's memory cannot be read.
    pub(crate) fn total_video_memory(self) -> Option<u32> {
        self.with_dx7(|d, gx| d.total_video_memory(gx, self.screen).ok())
    }
    /// `SetScreenID`.
    pub(crate) fn set_screen_id(self, id: u32) {
        self.with_base(|base| base.set_screen_id(id));
    }
    /// `ClearZBuffer(z, rectangle)`.
    /// `ClearZBuffer(z, rectangle)` on the GX of a caller that holds the graphics system.
    pub(crate) fn clear_z_on(self, gx: &mut impl ee_render::dx7::api::Gx, z: f32, rectangle: &GeRectangle) {
        borrow_for_call(self.dx7, |d| d.clear_z(gx, clear_rect(rectangle), z, self.screen));
    }
    /// `Clear(GEColor(0, 0, 0), rectangle)`.
    pub(crate) fn clear_black(self, rectangle: &GeRectangle) {
        self.with_dx7(|d, gx| d.clear(gx, clear_rect(rectangle), [0.0, 0.0, 0.0], self.screen));
    }
    /// `Clear(GEColor(0, 0, 0), rectangle)` on the GX of a caller that holds the graphics system.
    pub(crate) fn clear_black_on(self, gx: &mut impl ee_render::dx7::api::Gx, rectangle: &GeRectangle) {
        borrow_for_call(self.dx7, |d| d.clear(gx, clear_rect(rectangle), [0.0, 0.0, 0.0], self.screen));
    }
    /// `GetCanModulateTextureAlpha` (the card flags' first).
    pub(crate) fn can_modulate_alpha(self) -> bool {
        borrow_for_call(self.dx7, |d| d.can_modulate_texture_alpha(self.screen))
    }
    /// `SetViewport(viewport)` in the graphics system the caller holds (the raster table's replay).
    pub(crate) fn set_viewport_in(self, g: &mut ee_render::renderer::system::System, viewport: &GeViewport) {
        borrow_for_call(self.dx7, |d| {
            borrow_for_call(self.ge, |base| d.set_viewport(&mut g.gx(), base, viewport, self.screen))
        });
    }
    /// Copy the active screen bounds for pointer hit testing.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn view_rectangle(self) -> GeRectangle {
        self.read_screen(|state| state.viewport.view_rectangle)
    }
}

// ---- the 3D scene's draw state (the renderer's: R4 step 5 part 2)

/// The 3D scene's draw state, to read or set: the render states, ambient, fog, viewport and water clock the 3D draws
/// set (the lighting set-ups, the render objects' scenes, the command units' arrow) and the renderer's recorders read.
/// The `Rast` setters above write GE's screen records and DX7's device: the old UI's 2D draws' state.
pub(crate) fn scene<R>(f: impl FnOnce(&mut SceneState) -> R) -> R {
    ee_render::renderer::system::with_system(|g| scene_in(g, f))
}

/// [`scene`] for a caller that holds the graphics system.
pub(crate) fn scene_in<R>(g: &mut ee_render::renderer::system::System, f: impl FnOnce(&mut SceneState) -> R) -> R {
    f(g.renderer().scene_state_mut())
}

/// A viewport set for the 3D scene (its view rectangle and depth range), as `SetViewport` sets it on the rasterizer.
pub(crate) fn scene_viewport(r: &mut Renderer, viewport: &GeViewport) {
    r.scene_state_mut().set_viewport(viewport.view_rectangle, viewport.near_depth, viewport.far_depth);
}

/// `Light(mesh)`: the lights the visible terrain's `visible_rows` tile rows are lit with (None with none).
pub(crate) fn light_terrain(
    r: &mut Renderer,
    visible_rows: usize,
) -> Option<ee_render::renderer::terrain::TerrainLights> {
    r.gather_terrain_lights(visible_rows)
}

/// `TransformToCamera(mesh, viewport, scale, water_only, orthographic)`: the water's ripple and its clock.
pub(crate) fn transform_to_camera(
    g: &mut ee_render::renderer::system::System,
    render: &TerrainRender,
    scale: f32,
    water_only: bool,
) -> (ee_render::renderer::terrain::Ripple, f32) {
    let (rows, water) = (render.visible_rows().len(), render.visible_water_percentage());
    scene_in(g, |s| s.transform_to_camera(rows, water, scale, water_only))
}

// ---- the viewports (GEViewport's inline members over its Rust record)

/// The game's viewport (`gViewport`): the main view's camera, clipping, projections and rectangles.
static GAME_VIEWPORT: std::sync::LazyLock<parking_lot::RwLock<GeViewport>> =
    std::sync::LazyLock::new(|| parking_lot::RwLock::new(GeViewport::default()));

/// A copy of the game's viewport.
pub(crate) fn game_viewport() -> GeViewport {
    *GAME_VIEWPORT.read()
}

/// The game's viewport changed by `change` (which must not read it again: the viewport is locked for the call).
pub(crate) fn update_game_viewport<R>(change: impl FnOnce(&mut GeViewport) -> R) -> R {
    change(&mut GAME_VIEWPORT.write())
}

/// Copy the frame's settings without holding its lock across draw calls.
pub(crate) fn frame_viewport() -> GeViewport {
    crate::sim_world::shared().camera.frame.snapshot()
}

/// A `GERectangle` (bottom, left, right, top) as the rasterizer's clears take it: left, top, right, bottom.
pub(crate) fn clear_rect(r: &GeRectangle) -> [f32; 4] {
    [r.left, r.top, r.right, r.bottom]
}

/// Publish the game viewport immediately after each change. The frame
/// viewport is separate and can have a different projection while drawing.
pub(crate) fn publish_projection(camera: &ee_sim::world::camera_targets::CameraTargets, viewport: &GeViewport) {
    camera.set_projection(*viewport, super::orthographic());
}

// ---- a texture's stage (GETexture's inline setters over its Rust object; the stage argument is unused)

/// `texture->SetStage...(value, -1)` for each setting, in order.
pub(crate) fn set_texture_stages(texture: cppobj::TextureShell, settings: &[StageSetting]) {
    let texture = texture.get();
    for &setting in settings {
        texture.set_stage(setting);
    }
}

/// The active and staged maps can coexist. Their drawing resources belong
/// to the game session, keyed by the map's stable handle until map deletion.
#[derive(Default)]
pub(crate) struct TerrainViews(parking_lot::RwLock<std::collections::BTreeMap<usize, TerrainRender>>);

impl TerrainViews {
    pub(crate) fn attach(&self, map: usize, render: TerrainRender) {
        use std::collections::btree_map::Entry;
        match self.0.write().entry(map) {
            Entry::Vacant(entry) => {
                entry.insert(render);
            }
            Entry::Occupied(_) => panic!("map already has terrain resources"),
        }
    }

    /// Detach before releasing textures. Media callbacks may use other maps.
    pub(crate) fn take(&self, map: usize) -> TerrainRender {
        self.0.write().remove(&map).expect("map terrain resources")
    }

    pub(crate) fn read(&self, map: usize) -> parking_lot::MappedRwLockReadGuard<'_, TerrainRender> {
        parking_lot::RwLockReadGuard::map(self.0.read_recursive(), |views| &views[&map])
    }

    pub(crate) fn write(&self, map: usize) -> parking_lot::MappedRwLockWriteGuard<'_, TerrainRender> {
        parking_lot::RwLockWriteGuard::map(self.0.write(), |views| views.get_mut(&map).expect("map terrain resources"))
    }

    #[cfg(test)]
    pub(crate) fn contains(&self, map: usize) -> bool {
        self.0.read().contains_key(&map)
    }
}

pub(crate) fn world_render_terrain(
    owner: &crate::sim_world::WorldCell,
) -> parking_lot::MappedRwLockReadGuard<'_, TerrainRender> {
    owner.terrain_views.read(super::map::world_map())
}

pub(crate) fn world_render_terrain_mut(
    owner: &crate::sim_world::WorldCell,
) -> parking_lot::MappedRwLockWriteGuard<'_, TerrainRender> {
    owner.terrain_views.write(super::map::world_map())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_are_the_headers() {
        // include/rust/render/gestate.h
        assert_eq!((Z_BUFFER_DISABLED, Z_BUFFER_TEST_ONLY), (0, 2));
        assert_eq!(COMPARE_LESS_EQUAL, 2);
        assert_eq!(CULL_NONE, 0);
        assert_eq!((BLEND_SRC_ALPHA, BLEND_INV_SRC_ALPHA), (4, 5));
    }

    #[test]
    fn a_clear_takes_the_rectangle_as_left_top_right_bottom() {
        // the rasterizer's Clear and ClearZBuffer (ee_render dx7 raster.rs) take [left, top, right, bottom]; a
        // GERectangle's members are bottom, left, right, top (the editor's view was never cleared in the order of
        // the members)
        let r = GeRectangle { bottom: 600.0, left: 10.0, right: 1024.0, top: 20.0 };
        assert_eq!(clear_rect(&r), [10.0, 20.0, 1024.0, 600.0]);
    }

    #[test]
    fn the_screen_clear_is_the_whole_screen() {
        // rts::ge_direct raster_clear_rect (the boxed WON lobby's letterbox): GERectangle(0, 0, inRight, inBottom),
        // not the zero-height [bottom, 0, right, 0] that the direct call took after ee_dx7r_clear's reorder went
        let screen = GeRectangle { bottom: 480.0, left: 0.0, right: 640.0, top: 0.0 };
        assert_eq!(clear_rect(&screen), [0.0, 0.0, 640.0, 480.0]);
    }
}
