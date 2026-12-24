//! The render objects' per-frame bodies (was EERenderObject.cpp; game core lane round 9): the frame's render lists
//! (FillRenderLists: the visible tiles' units, map objects and remembered ones, the ghost units, the music and the
//! ambient sounds), the scene's clocks, fade, letterbox, camera and time-of-day lights (Fn10C036), the terrain pass's
//! set-up (Fn10E8D1), the effects' rows, the lighting set-ups' rasterizer calls, the scene's start and release, the
//! render objects' posts, and the fill host's answers that were more than one C++ statement.
//! Each C++ call or member is a case of EERenderObject.cpp's `EECore9OpA`; the C++ functions
//! forward here. The arithmetic is ee_gfx's (scene.rs, capture.rs, fill.rs, lighting.rs), called as the C++ called it.
//!
//! Only a game with a window runs these (the tour, gates.sh): EE-SIM draws nothing.

use ee_sim::unit_ids::Domains;
use std::collections::BTreeSet;
use std::ffi::CStr;
use std::sync::atomic::Ordering;

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeRectangle, GeTransformation, GeVector};
use ee_base::math::um;
use ee_render::frame::capture;
use ee_render::frame::fill::{fill_object_fields, fill_unit_fields, EeGfxFillFrame, FillHost};
use ee_render::frame::game_scene::{GameScene, SceneEnvironment};
use ee_render::frame::render_lists::{FrameLists, Layer, ListLine, RenderGhost, RenderObject, RenderUnit, UnitSlot};
use ee_render::frame::scene::{self, EeGfxSceneClocks};
use ee_render::frame::walk::DrawnHost;
use ee_render::frame::walk::{MAX_OBJECTS, MAX_UNITS};
use ee_render::gfx::effect_reads::Gobj;
use ee_render::gfx::effects::EeGfxColor;
use ee_render::gfx::raster::EeGfxTextureLoad;
use ee_render::renderer::models::AddressMode;
use ee_render::renderer::texture_files::TextureRequest;
use ee_render::renderer::textures::AnimatedTextureId;
use ee_render::renderer::textures::TextureStage;

use super::map::terrain_in;
use super::records::{dop, read_unit_in, UnitKey};
use super::{set_position, P};
use crate::mods::presentation;
use crate::mods::textures::{ModTextures, UnitTextures};
use crate::ui_runtime::ui_objects::UiSignal;
use ee_data::mod_events::ViewEvent;
use ee_sim::ids::{PlayerHandle, PlayerId, UnitClassHandle, UnitHandle, UnitId};
use ee_sim::tech_consts::EEAreaEffectKind;

/// `gMouse->mPosition`.
#[cfg(not(test))]
fn pointer_position() -> Ge2DPoint {
    crate::rts::mouse::position()
}

#[cfg(test)]
fn pointer_position() -> Ge2DPoint {
    unreachable!("no mouse in the tests")
}

/// A player's colour (`color`).
fn player_color(player: P, sim_world: &ee_sim::World) -> [f32; 3] {
    super::pcolor(player, sim_world)
}

/// The number of the player with this handle. The mods' textures go by it; a handle also counts the players that were
/// made before.
fn seat_of(player: impl ee_sim::ids::PlayerKey, sim_world: &ee_sim::World) -> Option<PlayerId> {
    sim_world.player_id_of_addr(player)
}

/// The class's scaffolding as a player has it (its upgrade of the scaffolding class), none for a class without one.
fn scaffolding_graphic(
    class: UnitClassHandle,
    player: Option<PlayerHandle>,
    sim_world: &ee_sim::World,
) -> Option<Gobj> {
    let scaffolding = sim_world.unit_classes().by_handle(class)?.links.scaffolding_class?;
    let upgrade = ee_sim::units::player_upgrades::at(sim_world, player, usize::from(scaffolding.raw()));
    Gobj::of(sim_world.graphics(), sim_world.upgrade(upgrade)?.links.model)
}

/// `gMusicFollowsBattle` (a reference into the preferences).
fn music_follows_battle() -> bool {
    super::global_objects::with_settings(|p| p.music_enabled)
}

/// `kUnitTypeRoboticFarm`, `kUnitTypeSpaceTurret`, `kUnitTypeOrbitalSpaceStation` (static_asserted by the C++).
const RO_TYPE_ROBOTIC_FARM: u32 = ee_data::known::unit::B_ROBOTIC_FARM as u32;
const RO_TYPE_SPACE_TURRET: i64 = ee_data::known::unit::B_SPACE_TURRET as i64;
const RO_TYPE_ORBITAL_STATION: i64 = ee_data::known::unit::W_ORBITAL_SPACE_STATION as i64;
/// How far above the ground space turrets and orbital stations are drawn.
const SPACE_TURRET_HEIGHT: f32 = 0.7;
const SPACE_STATION_HEIGHT: f32 = 1.5;
/// The area effects that raise morale.
#[cfg_attr(test, allow(dead_code))]
const RO_AE_MORALE: [EEAreaEffectKind; 3] = [
    EEAreaEffectKind::kAreaEffectMorale,
    EEAreaEffectKind::kAreaEffectMoraleFromBuildings,
    EEAreaEffectKind::kAreaEffectMoraleFromMilitaryHeroes,
];
/// FillRenderLists' yaw offset (pi / 4) and the music check's period (ms).
const RO_YAW_OFFSET: f32 = 0.78539819;
const RO_MUSIC_PERIOD: u32 = 0xfa;

/// the space-cliff and cliff-edge textures (`sCliffTextures`, 0x4be37c)
const RO_CLIFF_TEXTURES: [&CStr; 13] = [
    c"textures\\spacecliff_1",
    c"textures\\spacecliff_2",
    c"textures\\spacecliff_3",
    c"textures\\spacecliff_4",
    c"textures\\spacecliff_5",
    c"textures\\spacecliff_6",
    c"textures\\spacecliff_7",
    c"textures\\spacecliff_8",
    c"textures\\cliffedge_1",
    c"textures\\cliffedge_2",
    c"textures\\cliffedge_3",
    c"textures\\cliffedge_4",
    c"textures\\cliffedge_5",
];

/// What the graphics thread keeps for the filling of the render lists from frame to frame.
pub(crate) struct FillState {
    pub(crate) ambient: super::ambient_io::AmbientSounds,
    pub(crate) textures: ModTextures,
    pub(crate) lists: FrameLists,
}

impl FillState {
    /// With the ambient sounds of the database's `records`.
    pub(crate) fn new(records: &[Option<crate::app::ambient::EeAppAmbientRecord>]) -> Self {
        let ambient = super::ambient_io::AmbientSounds::new(records);
        Self { ambient, textures: ModTextures::default(), lists: FrameLists::default() }
    }
}

/// What one filling of the render lists knows of its frame (`EERenderFrameInfo`).
struct FrameInfo<'a> {
    picked_unit: Option<UnitHandle>,
    yaw: f32,
    fighting: f32,
    /// What the ambient sounds hear of the frame; `None` when no update of them is due.
    ambient: Option<crate::app::ambient::EeAppAmbientCounts>,
    /// What the mods have units drawn with.
    unit_textures: UnitTextures<'a>,
    scene: FillScene,
}

/// What a filling reads of the renderer's scene, copied once the frame's clocks and camera are set.
#[derive(Clone, Copy, Default)]
struct FillScene {
    show_hidden: i32,
    camera_yaw: f32,
    sea_level: f32,
    sway: u32,
    grid_phase: f32,
    /// the area effects' ring, which the ground circles use too
    area_effect: ee_render::gfx::raster::EeGfxTexture,
}

impl FillScene {
    fn of(scene: &GameScene) -> FillScene {
        let env = &scene.environment.env;
        FillScene {
            show_hidden: env.show_hidden_units,
            camera_yaw: env.camera_yaw,
            sea_level: env.sea_level,
            sway: scene.clocks.sway.clock,
            grid_phase: scene.clocks.grid_phase,
            area_effect: scene.area_effect_texture(),
        }
    }
}

fn now() -> u32 {
    ee_base::time::current_time() as u32
}

fn color(c: [f32; 3]) -> EeGfxColor {
    EeGfxColor { red: c[0], green: c[1], blue: c[2] }
}

fn rgb(c: EeGfxColor) -> [f32; 3] {
    [c.red, c.green, c.blue]
}

/// `GETransformation::SetElement(3, 0..3, 0 0 0 1)`.
fn set_bottom_row(t: &mut GeTransformation) {
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
}

/// A transformation facing the yaw at a point (the map objects' and IsUnitDrawn's model placement).
fn placed(yaw: f32, x: f32, y: f32, z: f32) -> GeTransformation {
    let mut t = GeTransformation::default();
    t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
    set_position(&mut t, x, y, z);
    set_bottom_row(&mut t);
    t
}

/// The camera's yaw: the world's forward (0, 1, 0) through the camera transformation.
fn camera_direction(sim_world: &ee_sim::World) -> GeVector {
    let t = sim_world.rts_record.transformation;
    t.apply_vector(GeVector::new(0.0, 1.0, 0.0))
}

/// `GEPhysicalModel::Intersects(gViewport, gOrthographicView)` (false without a model).
fn placed_visible(owner: &crate::sim_world::WorldCell, placed: &ee_render::model_cache::PlacedModel) -> bool {
    let (viewport, orthographic) = owner.camera.projection();
    placed.visible(owner.shared().graphics.active().models(), &viewport, orthographic).unwrap_or(false)
}

/// `GEPhysicalModel(model, location, scale).Intersects(gViewport, gOrthographicView)`.
fn model_in_view(
    owner: &crate::sim_world::WorldCell,
    model: Option<ee_sim::geom::catalog::ModelId>,
    t: &GeTransformation,
    scale: f32,
) -> bool {
    placed_visible(owner, &ee_render::model_cache::PlacedModel { location: *t, model, scale, frame: 0 })
}

// ---------------------------------------------------------------------------------------------- the scene

/// EEInitialiseScene: the light and the time-of-day colour, the fade and letterbox, the scene's flags and the effect
/// queues, once per scene.
pub fn initialise_scene(owner: &crate::sim_world::WorldCell, camera: &ee_render::camera::GameCamera) {
    if scene_initialised(owner) {
        return;
    }
    {
        use crate::rts::graphics::{post, Request};
        post(Request::Scene(ee_render::frame::game_scene::SceneChange::Reset));
    }
    owner.graphics().media().effects.reset_queues();
    camera.set_scene_current(false);
    camera.set_following(false);
    camera.set_lists_current(false);
    owner.graphics().media().scene_started.store(true, Ordering::Relaxed);
}

pub(super) fn scene_initialised(owner: &crate::sim_world::WorldCell) -> bool {
    owner.graphics().media().scene_started.load(Ordering::Relaxed)
}

/// EEReleaseScene: the effect queues' references dropped and the unit picker reset (only after EEInitialiseScene). The
/// next frame empties its lists itself.
pub fn release_scene(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    if !scene_initialised(owner) {
        return;
    }
    super::world_read_lock(true);
    owner.graphics().media().effects.clear_queues(None, sim_world);
    super::world_read_lock(false);
    super::picker::reset(owner);
    owner.graphics().media().scene_started.store(false, Ordering::Relaxed);
}

/// TEST ONLY (the renderer's reference scenes, fixture/scene.rs): the frame clocks restarted at time `now` (the
/// graphics thread's frozen clock): the grid, water, ripple, cloud and sway clocks at 0 and the last frame times at `now`,
/// so the frames show the same phases whatever the run's history.
pub fn restart_frame_clocks(system: &mut ee_render::renderer::system::System, now: u32) {
    let scene = system.renderer().game_scene_mut();
    scene.environment.env.water_phase = 0.0;
    scene.environment.env.cloud_offset = 0.0;
    scene.clocks.scene_last = Some(now);
    scene.clocks.terrain_last = Some(now);
    scene.clocks.grid_phase = 0.0;
    // the trees' sway: its clock at 0, its last step now (it steps every period of the frozen clock: never)
    scene.clocks.sway = capture::SwayClock { clock: 0, last: now };
    let view = system.renderer().scene_view_mut();
    view.restart_terrain_water();
    view.restart_water_time();
}

/// EERenderObject::Fn10C036: the grid, water and cloud clocks, the light fade, the letterbox and the view zoom (the
/// bars cleared, the view band set, the UI's backgrounds shown or hidden), the camera and viewport, and the light
/// colours on a time-of-day change; once per frame.
pub fn frame_clocks_and_camera(
    g: &mut ee_render::renderer::system::System,
    owner: &crate::sim_world::WorldCell,
    camera: &ee_render::camera::GameCamera,
    sim_world: &mut ee_sim::World,
) {
    let time_of_day = sim_world.world_record.time_of_day;
    let last = *g.renderer().game_scene_mut().clocks.scene_last.get_or_insert_with(now);
    if camera.scene_current() {
        return;
    }
    let now = now();
    let elapsed = now.wrapping_sub(last) as f32;
    presentation::frame(sim_world, elapsed);
    // the clocks, the fade and the letterbox: ee_gfx scene.rs
    let weather = sim_world.world_record.environment_manager.and_then(|manager| sim_world.environments.get(manager));
    let wind = weather.expect("live weather").wind;
    let step = {
        let GameScene { environment: SceneEnvironment { env, fade, .. }, clocks: frame, .. } =
            g.renderer().game_scene_mut();
        frame.scene_last = Some(now);
        env.wind_speed = wind;
        let mut clocks = EeGfxSceneClocks {
            grid_phase: frame.grid_phase,
            water_phase: env.water_phase,
            cloud_offset: env.cloud_offset,
        };
        scene::step_clocks(&mut clocks, elapsed, env.wind_speed);
        env.water_phase = clocks.water_phase;
        env.cloud_offset = clocks.cloud_offset;
        frame.grid_phase = clocks.grid_phase;
        scene::step(fade, elapsed, frame.letterbox_zoom)
    };
    let height = (super::records::with_settings(|s| s.game_window_height) as i64) as i32 as f32;
    let width = (super::records::with_settings(|s| s.game_window_width) as i64) as i32 as f32;
    let bars = scene::letterbox(step.zoom, height);
    let mut clear = |top: f32, bottom: f32| {
        let r = GeRectangle { bottom, left: 0.0, right: width, top };
        g.clear_color(&r, [0.0; 3]);
    };
    if step.clear_bars {
        clear(0.0, bars.top_bar_end);
        clear(bars.bottom_bar_start, height);
    }
    // the zoom changed: the view band, the bars cleared (one row more at the top), the UI's backgrounds at full view
    if step.set_view {
        let view = GeRectangle { bottom: bars.bottom, left: bars.left, right: bars.right, top: bars.top };
        super::startup::set_game_view(camera, view);
        clear(0.0, bars.top_bar_end + 1.0);
        clear(bars.bottom_bar_start, height);
        if step.show_backgrounds {
            UiSignal::HudBackgrounds(true).post();
        }
        if step.hide_backgrounds {
            UiSignal::HudBackgrounds(false).post();
        }
    }
    g.renderer().game_scene_mut().clocks.letterbox_zoom = step.zoom;
    let transformation = sim_world.rts_record.transformation;
    let game = camera.edit_viewport(|game| game.set_camera(&transformation));
    g.set_scene_viewport(&game);
    camera.frame.publish(game);
    let direction = camera_direction(sim_world);
    let wind = sim_world.world_record.wind_direction;
    let wind_direction = [wind.x, wind.y, wind.z];
    let environment = &mut g.renderer().game_scene_mut().environment;
    environment.env.camera_yaw = um::um_arctan2(-direction.x, direction.y);
    environment.env.direction = wind_direction;
    environment.env.sea_level = 0.0;
    environment.env.b8c = false;
    let changed = environment.env.time_of_day != time_of_day;
    environment.env.time_of_day_changed = changed;
    if changed {
        let ambient = environment.ambient;
        // the blend of the 17 key frames, the lit direction and the prelit colour: ee_gfx scene.rs
        let mut tables = scene::initial_tables();
        tables.ambient_color = color(ambient);
        tables.sun = sim_world.world_record.sun_direction;
        tables.moon = sim_world.world_record.moon_direction;
        let light = scene::daylight(&tables, time_of_day);
        environment.sun = light.direction;
        let (blend, prelit) = (rgb(light.light), rgb(light.prelit));
        let env = &mut environment.env;
        env.time_of_day = time_of_day;
        env.terrain_light_color = blend;
        env.unit_light_color = blend;
        env.terrain_ambient_color = ambient;
        env.unit_ambient_color = ambient;
        env.terrain_light_intensity = light.light_intensity;
        env.unit_light_intensity = light.light_intensity;
        env.terrain_ambient_intensity = light.ambient_intensity;
        env.unit_ambient_intensity = light.unit_ambient_intensity;
        env.prelit_color = prelit;
        env.dim_prelit_color = rgb(light.dim_prelit);
        env.color54 = prelit;
    }
    if (changed || step.fade_changed) && camera.following() {
        let rows = owner.terrain_views.read(super::map::map_in(sim_world)).visible_rows().len();
        let lights = g.renderer().gather_terrain_lights(rows);
        super::ro_views::te_terrain_lights(g, lights);
    }
    let hidden = super::global_objects::with_settings(|p| p.l5bc);
    g.renderer().game_scene_mut().environment.env.show_hidden_units = hidden;
    camera.set_scene_current(true);
}

/// EERenderObject::Fn10E8D1: the terrain pass's set-up: the frame's scene state, the space-cliff textures, the
/// visible terrain and its lighting, then the camera transform (at most every 100 ms while the camera follows).
pub fn terrain_setup(
    g: &mut ee_render::renderer::system::System,
    owner: &crate::sim_world::WorldCell,
    camera: &ee_render::camera::GameCamera,
    sim_world: &mut ee_sim::World,
) {
    let last = *g.renderer().game_scene_mut().clocks.terrain_last.get_or_insert_with(now);
    let (viewport, orthographic) = camera.projection();
    let now = now();
    let elapsed = now.wrapping_sub(last);
    if !camera.following() {
        frame_clocks_and_camera(g, owner, camera, sim_world);
        let need_cliffs = super::map::terrain_in(sim_world).is_space_map()
            && owner.terrain_views.read(super::map::map_in(sim_world)).space_cliff_texture_count() < 1;
        let cliffs = need_cliffs.then(|| {
            let library = g.renderer().media().textures.clone();
            g.renderer().game_scene_mut().cliff_textures(|| load_cliff_textures(&library))
        });
        let mut render = owner.terrain_views.write(super::map::map_in(sim_world));
        if let Some(cliffs) = cliffs {
            render.set_space_cliff_textures(cliffs);
        }
        render.update_visible_terrain(terrain_in(sim_world), &viewport, orthographic);
        drop(render);
        let rows = owner.terrain_views.read(super::map::map_in(sim_world)).visible_rows().len();
        let lights = g.renderer().gather_terrain_lights(rows);
        super::ro_views::te_terrain_lights(g, lights);
    }
    if !camera.following() || elapsed >= 100 {
        let following = camera.following();
        let ripple = super::rast::transform_to_camera(
            g,
            &owner.terrain_views.read(super::map::map_in(sim_world)),
            elapsed as f32 / 1000.0,
            following,
        );
        super::ro_views::te_terrain_ripple(g, ripple);
        g.renderer().game_scene_mut().clocks.terrain_last = Some(now);
    }
    camera.set_following(true);
}

/// LoadCliffTextures: the space-cliff and cliff-edge textures loaded (16 bits with alpha and MIP
/// levels, modulated; the renderer's: R4.5b step 5 part 2).
fn load_cliff_textures(library: &ee_render::renderer::textures::TextureLibrary) -> Vec<Option<AnimatedTextureId>> {
    let load = EeGfxTextureLoad {
        request: TextureRequest {
            pixel_depth: 16,
            has_alpha: true,
            mip_maps: true,
            drop_levels: 0,
            frame_format: 0,
            use_pack: true,
        },
        stage: TextureStage { address_mode: AddressMode::Clamp, ..TextureStage::default() },
    };
    RO_CLIFF_TEXTURES.map(|name| library.load(&name.to_string_lossy(), &load)).into()
}

/// EERenderObject::QueueEffects: the effect render queues rebuilt over the visible tile rows (ee_gfx effect_obj.rs),
/// in the graphics system the caller holds (`g`).
pub fn queue_effects(
    g: &mut ee_render::renderer::system::System,
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    // Release the mesh before replacing the queues, which can reenter rendering.
    let rows = owner.terrain_views.read(super::map::map_in(sim_world)).visible_rows().to_vec();
    let resources = session.effect_resources();
    let graphics = owner.graphics();
    crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
        let token =
            ee_render::gfx::effect_reads::EffectScope { graphics: &graphics, world: scope.token(), session: resources };
        ee_render::gfx::effect_obj::queues_fill(g, token, &rows, sim_world)
    });
}

// ---------------------------------------------------------------------------------------------- the lighting

/// The sky's lights for the wgpu sky pass: the light fade and the clouds' colour.
#[cfg(not(test))]
pub(crate) fn sky_lights(scene: &GameScene) -> (f32, EeGfxColor) {
    (scene.environment.fade.light_fade, color(scene.environment.env.color54))
}

/// EEPostGraphicsAll (`all`) / EEResetGraphicsValues: the game's render objects posted to the graphics thread, the
/// user interface's last (left out of the reset).
pub fn post_render_objects(all: bool) {
    crate::rts::render_objects::post_clear();
    let objects = crate::rts::render_objects::RenderObject::ALL;
    for kind in if all { &objects[..] } else { &objects[..5] } {
        crate::rts::render_objects::post_push(*kind);
    }
}

// ---------------------------------------------------------------------------------------------- the render lists

/// The fill's host (ee_gfx fill.rs FillHost): reads directly from the held `&ee_sim::World` so no callback
/// re-enters `with_world`.
struct GameFill<'a> {
    world: &'a ee_sim::World,
    /// What the fill asks of the frame's lists. The fill has one of their render units, so the caller files these after it.
    selected: bool,
    pointed_at: bool,
    label: Option<Vec<u8>>,
}

impl<'a> GameFill<'a> {
    fn new(world: &'a ee_sim::World) -> Self {
        Self { world, selected: false, pointed_at: false, label: None }
    }
    /// Files the filled render unit in the selections and as the unit under the mouse.
    fn file(self, lists: &mut FrameLists, slot: UnitSlot) {
        if self.selected {
            lists.select_unit(slot);
        }
        if self.pointed_at {
            lists.point_at(slot);
        }
        if let Some(name) = self.label {
            lists.set_label(slot, name);
        }
    }
    fn unit_rec(&self, unit: UnitId) -> &'a ee_sim::world::unit::Unit {
        self.world.units().get(unit).expect("live unit")
    }
    fn complex_rec(&self, unit: UnitId) -> &'a ee_sim::world::unit::Unit {
        let u = self.unit_rec(unit);
        u.unit.complex_unit.and_then(|id| self.world.units().get(id)).unwrap_or(u)
    }
    /// The complex unit's handle, as the selected groups hold it.
    fn complex_handle(&self, unit: UnitId) -> UnitHandle {
        let units = self.world.units();
        let complex = self.unit_rec(unit).unit.complex_unit.and_then(|id| units.key_of(id));
        complex.or_else(|| units.key_of(unit)).expect("live unit")
    }
    fn player_rec(&self, player: PlayerHandle) -> Option<&'a ee_sim::world::player::Player> {
        self.world.player_by_handle(player)
    }
}

impl FillHost for GameFill<'_> {
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        terrain_in(self.world).mesh_z(x, y)
    }
    fn model_frames(&mut self, object: &Gobj, index: usize) -> u32 {
        super::gfxops_direct::gobj_frame_count(&self.world.shared, Some(object.handle()), index)
    }
    fn water_tile(&mut self, x: i32, y: i32) -> bool {
        terrain_in(self.world).is_water_tile(x as u32, y as u32)
    }
    fn valid_tile(&mut self, x: i32, y: i32) -> bool {
        terrain_in(self.world).is_valid_tile(x as u32, y as u32)
    }
    fn ground_z(&mut self, point: [f32; 3]) -> f32 {
        ground_z(self.world, point)
    }
    fn physical_scale(&mut self, unit: UnitId) -> f32 {
        self.complex_rec(unit).physical_model.scale
    }
    fn physical_frame(&mut self, unit: UnitId) -> u32 {
        self.complex_rec(unit).physical_model.frame as u32
    }
    fn tint(&mut self, unit: UnitId) -> EeGfxColor {
        let mc = self.complex_rec(unit).complex.color;
        color([mc.red, mc.green, mc.blue])
    }
    fn side_part(&mut self, unit: UnitId) -> bool {
        let g = self.complex_rec(unit);
        let (next, previous) = (g.complex.next_part, g.complex.previous_part);
        previous.is_some()
            && match next {
                None => true,
                Some(nid) => self.world.units().get(nid).expect("live gate next").complex.next_part.is_none(),
            }
    }
    fn land_building(&mut self, class: UnitClassHandle) -> bool {
        ee_sim::world::ClassView::from_world_handle(self.world, class).is_some_and(|c| c.land_building())
    }
    fn ground_location(&mut self, class: UnitClassHandle, mut point: [f32; 3]) -> [f32; 3] {
        if let Some(cls) = self.world.unit_classes().by_handle(class) {
            let f = &cls.fields;
            ee_sim::units::uck_dispatch::project_ground(
                f.category,
                f.unit_type,
                f.cruise_altitude,
                &mut point,
                |x, y| self.mesh_z(x, y),
            );
        }
        point
    }
    fn group_contains(&mut self, player: PlayerHandle, unit: UnitId) -> bool {
        let complex = self.complex_handle(unit);
        let Some(p) = self.player_rec(player) else { return false };
        let g = p.objects.selected_group;
        self.world.groups().get(g).is_some_and(|gr| gr.units.contains(&complex))
    }
    fn parts(&mut self, ru: &mut RenderUnit, unit: UnitId) {
        let cx = &self.complex_rec(unit).complex;
        let Some(object) = ru.graphic.clone() else { return };
        // the unit's parts are the simulation's: the drawn part is the one at the same place in the graphic
        let models = object.row().models();
        object.with_parts(|parts| {
            let orbital = |id| {
                let index = models?.orbitals.iter().position(|part| part.model == id)?;
                parts.orbitals.get(index).copied()
            };
            let wheel = |id| {
                let index = models?.wheels.iter().position(|part| part.model == id)?;
                parts.wheels.get(index).copied()
            };
            ru.orbital_angles = cx.orbitals.iter().map(|o| o.angle).collect();
            ru.orbital_models = cx.orbitals.iter().map(|o| orbital(o.model)).collect();
            ru.wheel_angles = cx.wheels.iter().map(|w| w.angle).collect();
            ru.wheel_models = cx.wheels.iter().map(|w| wheel(w.model)).collect();
            ru.turret_angles.resize(parts.turrets.len(), 0.0);
            ru.turret_models.resize(parts.turrets.len(), None);
            for (i, part) in parts.turrets.iter().enumerate() {
                ru.turret_angles[i] = cx.turret_angles[i];
                ru.turret_models[i] = part.model;
            }
        });
    }
    fn stats_name(&mut self, unit: UnitId) -> Vec<u8> {
        let stats = self.unit_rec(unit).unit.stats;
        // the held World's upgrade (no second World access from inside the fill)
        self.world.upgrade(stats).map_or_else(Vec::new, |u| u.name().bytes().to_vec())
    }
    fn select(&mut self) {
        self.selected = true;
    }
    fn point_at(&mut self) {
        self.pointed_at = true;
    }
    fn label(&mut self, player: PlayerHandle) {
        let Some(p) = self.player_rec(player) else { return };
        let bytes = if !p.is_human() && !p.civilization.unchanged {
            p.civilization.name.bytes_vec()
        } else {
            p.names.name.bytes_vec()
        };
        self.label = Some(bytes);
    }
    fn morale(&mut self, unit: UnitId) -> Option<u32> {
        let list = &self.complex_rec(unit).complex.affecting_area_effects;
        let records = &self.world.area_effects;
        list.items().iter().find_map(|&effect| {
            let snapshot = records.snapshot(effect);
            snapshot
                .template
                .kind
                .is_some_and(|kind| RO_AE_MORALE.contains(&kind))
                .then(|| snapshot.strength_in(self.world))
        })
    }
    fn scaffolding(&mut self, player: i32, class: UnitClassHandle) -> Option<Gobj> {
        let player = self.world.player(ee_sim::ids::PlayerId::from_index(player as usize)?)?;
        scaffolding_graphic(class, Some(player.handle()), self.world)
    }
    fn unit(&mut self, world: &ee_sim::World, id: i32) -> Option<UnitId> {
        world.units().id_by_saved(ee_sim::ids::SavedUnitId::new(u32::try_from(id).ok()?))
    }
    fn waypoint(&mut self, world: &ee_sim::World, carrier: UnitId, x: i32, y: i32) -> Option<[f32; 3]> {
        ee_sim::units::waypoints::waypoint_at_tile_in(world, carrier, x, y).map(|waypoint| waypoint.location)
    }
}

/// `theMap->GetGroundPoint(point)`'s z.
fn ground_z(sim_world: &ee_sim::World, point: [f32; 3]) -> f32 {
    let p = Ge3DPoint::new(point[0], point[1], point[2]);
    super::map::ground_point(super::map::map_in(sim_world), &p, sim_world).z
}

/// The fill's frame (EEFillFrame): the frame state and the render globals.
fn fill_frame(
    lists: &FrameLists,
    sim_world: &ee_sim::World,
    camera: &ee_render::camera::GameCamera,
    info: &FrameInfo<'_>,
) -> EeGfxFillFrame {
    EeGfxFillFrame {
        yaw: info.yaw,
        free_camera: camera.free(),
        sway_clock: info.scene.sway,
        player: crate::gamecpp::map::local(sim_world),
        picked: lists.picked.clone(),
        world_player: crate::gamecpp::records::player_in(sim_world, 0),
        pointed: info.picked_unit,
        music_follows_battle: music_follows_battle(),
        // the original's debug display of every unit's collision sphere: nothing ever turns it on
        collision_spheres: false,
        sea_level: info.scene.sea_level,
        space_turret_height: SPACE_TURRET_HEIGHT,
        space_station_height: SPACE_STATION_HEIGHT,
    }
}

/// A unit's opacity this frame and whether it is drawn translucent (EERenderObject::GetUnitOpacity, the C++'s).
fn unit_opacity(
    owner: &crate::sim_world::WorldCell,
    camera: &ee_render::camera::GameCamera,
    candidate: &DrawnUnit,
    show_hidden: i32,
    sim_world: &ee_sim::World,
) -> ee_render::frame::fill::UnitOpacity {
    let mut seen = super::ro_units::unit_opacity(owner, camera, candidate.id, candidate.scale, show_hidden, sim_world);
    if presentation::hears(ViewEvent::UnitOpacity) {
        let unit = sim_world.script_unit(candidate.unit);
        let opacity = presentation::ask_number(sim_world, ViewEvent::UnitOpacity, &[unit], seen.opacity);
        // (one that the game itself draws at less than 1 is not always translucent: a rotting one)
        seen.translucent |= opacity != seen.opacity && opacity < 1.0;
        seen.opacity = opacity;
    }
    seen
}

/// Fill one live entry. Ambient counting and the primary model load precede
/// the world read for both pools. Each pool has its own drawing and picker order.
fn fill_live(
    lists: &mut FrameLists,
    owner: &crate::sim_world::WorldCell,
    camera: &ee_render::camera::GameCamera,
    candidate: &DrawnUnit,
    info: &mut FrameInfo<'_>,
    sim_world: &ee_sim::World,
) {
    enum Filled {
        Tree { object: RenderObject, selected: bool, transformation: GeTransformation },
        Unit { slot: UnitSlot, fighting: f32, circle_draw: Option<(GeTransformation, P)>, is_foundation: bool },
    }
    let unit = candidate.unit;
    let complex = candidate.complex;
    let seen = unit_opacity(owner, camera, candidate, info.scene.show_hidden, sim_world);
    let layer = Layer::drawn(seen.translucent);
    if let Some(counts) = &mut info.ambient {
        if candidate.tree || complex.is_none() {
            super::ambient_io::count_tree(counts, unit, sim_world);
        } else {
            super::ambient_io::count_unit(counts, complex, sim_world);
        }
    }
    let source = ee_sim::units::uu_body::unit_graphic(sim_world, Some(unit));
    let Some(graphic) = Gobj::of(owner.shared().graphics.active(), source) else { return };
    // It appears in the first frame after its load.
    if !graphic.is_loaded() {
        return;
    }
    let frame = fill_frame(lists, sim_world, camera, info);
    let filled = read_unit_in(
        UnitKey::Id(candidate.id),
        |sim_world, record| {
            let view = ee_sim::world::UnitView::from_world_id(sim_world, candidate.id)?;
            if candidate.tree {
                let mut transformation = GeTransformation::default();
                let mut object =
                    RenderObject { graphic: Some(graphic.clone()), opacity: seen.opacity, ..Default::default() };
                let selected = fill_object_fields(
                    sim_world,
                    view,
                    &mut object,
                    &frame,
                    &mut transformation,
                    &mut GameFill::new(sim_world),
                );
                return Some(Filled::Tree { object, selected, transformation });
            }
            let cls = view.class_in(sim_world).expect("a unit's class");
            let mut host = GameFill::new(sim_world);
            let mut list_u = RenderUnit {
                graphic: Some(graphic.clone()),
                opacity: seen.opacity,
                inner_collision_sphere: cls.inner_collision_sphere(),
                class_scale: cls.unit_class().fields.scale,
                air: cls.domains().has(Domains::AIR),
                ..Default::default()
            };
            let r = fill_unit_fields(sim_world, view, &mut list_u, &frame, &mut host);
            // (its class and its hit points are the unit's own: what the original looked up again after the fill)
            list_u.second_full_opacity = list_u.unit_class_index == RO_TYPE_ROBOTIC_FARM && record.unit.hit_points == 1;
            let slot = lists.add_unit(list_u);
            host.file(lists, slot);
            // A normal complex unit is its own physical model. Keep the
            // original draw target for circles even if a callback changed links.
            let circle_draw = r.circle.then(|| {
                let owner = if complex == Some(unit) {
                    record
                } else {
                    sim_world.units().get_by_handle(complex).expect("complex unit")
                };
                (owner.physical_model.location, ee_sim::ids::StatsHandle::opt_raw(record.unit.stats))
            });
            let is_foundation = complex.is_some()
                && record.unit.complex_unit.is_some_and(|id| {
                    if id == candidate.id {
                        record.complex.is_foundation
                    } else {
                        sim_world.units().get(id).is_some_and(|u| u.complex.is_foundation)
                    }
                });

            Some(Filled::Unit { slot, fighting: r.fighting, circle_draw, is_foundation })
        },
        sim_world,
    )
    .expect("a live render candidate");
    match filled {
        Filled::Tree { object, selected, transformation } => {
            let (index, opacity) = (object.model_index, object.opacity);
            let slot = lists.add_object(object);
            if selected {
                lists.select_object(slot);
            }
            lists.insert_object(layer, graphic.texture(index as usize), slot);
            super::picker::add_unit(owner, unit, &transformation, opacity, sim_world);
            lists.insert_object(Layer::Shadow, graphic.shadow_texture(), slot);
        }
        Filled::Unit { slot, fighting, circle_draw, is_foundation } => {
            info.fighting += fighting;
            if let Some((location, stats)) = circle_draw {
                draw_ground_circle(
                    lists,
                    &info.scene,
                    sim_world,
                    &location,
                    sim_world.upgrade(stats as u64).expect("unit stats").fields.range,
                );
            }
            let filled = lists.unit(slot);
            let own = graphic.texture(filled.animation as usize);
            let player = usize::try_from(filled.player_id).ok().and_then(PlayerId::from_index);
            let class = filled.unit_class_index as i32;
            let drawn = info.unit_textures.drawn(sim_world, player, class, &graphic, own);
            let (opacity, transformation) = (filled.opacity, filled.transformation);
            super::picker::add_unit(owner, unit, &transformation, opacity, sim_world);
            lists.insert_unit_model(layer, own, drawn, slot);
            if complex.is_some() && !is_foundation {
                lists.insert_unit(Layer::Shadow, graphic.shadow_texture(), slot);
            }
        }
    }
}

/// GetTileHasTree: whether any unit on a tile is a map object (its class has is_tree).
fn tile_has_tree(tile: Option<ee_sim::ids::TileHandle>, sim_world: &ee_sim::World) -> bool {
    super::map::tile_units(tile, sim_world)
        .any(|unit| super::records::try_with_unit_class_in(unit, |c| c.fields.is_tree, sim_world).unwrap_or(false))
}

/// EERenderObject::FillDoppelgangerObject: a render object for a remembered map object on a tile the current player
/// cannot see, when the pool has room and the model is in the view.
fn fill_doppelganger_object(
    lists: &mut FrameLists,
    owner: &crate::sim_world::WorldCell,
    image: &dop::Image,
    x: i32,
    y: i32,
    info: &mut FrameInfo<'_>,
    sim_world: &ee_sim::World,
) {
    let unit = image.object.base.unit.live();
    let class = image.class.expect("live image class");
    let scale = class.scale;
    let id = super::unit_id(unit, sim_world) as i32;
    let size = class.tile_size;
    let place = capture::object_place(id, size, x as i32, y as i32);
    let z = terrain_in(sim_world).mesh_z(place.0, place.1);
    let t = placed(info.yaw, place.0, place.1, z);
    let Some(graphic) = Gobj::of(owner.shared().graphics.active(), image.model) else { return };
    if !graphic.is_loaded() {
        return;
    }
    let model = owner.shared().graphics.active().model(image.model, image.animation() as usize);
    if lists.counts().1 >= MAX_OBJECTS || !model_in_view(owner, model, &t, scale) {
        return;
    }
    let maximum = image.maximum.expect("live image upgrade");
    let hit_points = image.object.hit_points();
    let shadowed = !tile_has_tree(
        crate::gamecpp::map::map_tile(crate::gamecpp::map::map_in(sim_world), x as i64 - 1, y as i64 - 1, sim_world),
        sim_world,
    ) || !tile_has_tree(
        crate::gamecpp::map::map_tile(crate::gamecpp::map::map_in(sim_world), x as i64 + 1, y as i64 + 1, sim_world),
        sim_world,
    );
    let index = image.animation() as u32;
    let frame = image.frame();
    let frames = super::gfxops_direct::gobj_frame_count(&owner.shared(), image.model, index as usize);
    let sways = frame.wrapping_add(1) < frames;
    let object = RenderObject {
        location: [place.0, place.1, z],
        graphic: Some(graphic.clone()),
        model_scale: capture::object_scale(id) * scale,
        shadow_scale: if shadowed { class.shadow } else { 0.0 },
        health: hit_points as f32 / maximum as f32,
        opacity: 1.0,
        fraction: if sways { capture::sway_fraction(info.scene.sway, id) } else { 0.0 },
        model_index: index,
        current_frame: if sways { frame.wrapping_add(1) } else { frame },
        next_frame: frame,
        is_fogged: true,
        ..Default::default()
    };
    if let Some(counts) = &mut info.ambient {
        super::ambient_io::count_tree(counts, unit, sim_world);
    }
    let slot = lists.add_object(object);
    lists.insert_object(Layer::Solid, graphic.texture(0), slot);
    super::picker::add_unit(owner, unit, &t, 1.0, sim_world);
    lists.insert_object(Layer::Shadow, graphic.shadow_texture(), slot);
}

/// EERenderObject::FillDoppelgangerUnit: a render unit for a remembered unit on a tile the current player cannot
/// see, when the pool has room and the model is in the view: the remembered location (or the tile's centre on the
/// ground), the class's orientation flag and the model; the render unit's fields, the ground height (0 over water) and
/// the build progress scale.
#[allow(clippy::too_many_arguments)]
fn fill_doppelganger_unit(
    lists: &mut FrameLists,
    owner: &crate::sim_world::WorldCell,
    image: &dop::Image,
    layer: Layer,
    x: i32,
    y: i32,
    info: &FrameInfo<'_>,
    sim_world: &ee_sim::World,
) {
    let unit = image.object.base.unit.live();
    let class = image.class.expect("live image class");
    let scale = image.object.complex_fields().map_or(class.scale, |c| c.scale);
    let mut t;
    if let Some(c) = image.object.complex_fields() {
        t = c.transformation;
    } else {
        t = GeTransformation::IDENTITY;
        let size = class.tile_size as f32;
        let px = size * 0.5 + x as f32;
        let py = size * 0.5 + y as f32;
        let pz = terrain_in(sim_world).mesh_z(px, py);
        set_position(&mut t, px, py, pz);
    }
    if class.faces_camera {
        t.set_orientation(RotationOrder::Ypr, info.yaw, 0.0, 0.0);
    }
    let Some(graphic) = Gobj::of(owner.shared().graphics.active(), image.model) else { return };
    if !graphic.is_loaded() {
        return;
    }
    let model = owner.shared().graphics.active().model(image.model, image.animation() as usize);
    if lists.counts().0 >= MAX_UNITS || !model_in_view(owner, model, &t, scale) {
        return;
    }
    let water = terrain_in(sim_world).is_water_tile(um::floor(t.x()) as u32, um::floor(t.y()) as u32);
    let ground = if water && t.z() >= 0.0 { 0.0 } else { ground_z(sim_world, [t.x(), t.y(), t.z()]) };
    let mut entry = remembered_unit(image, &class, &graphic, t, scale, ground, sim_world);
    if let Some(remembered) = image.object.complex_fields() {
        let angles = &remembered.parts;
        graphic.with_parts(|parts| {
            entry.orbital_angles.clone_from(&angles.orbitals);
            entry.orbital_models = parts.orbitals.iter().copied().map(Some).collect();
            entry.wheel_angles.clone_from(&angles.wheels);
            entry.wheel_models = parts.wheels.iter().copied().map(Some).collect();
            entry.turret_angles.clone_from(&angles.turrets);
            entry.turret_models = parts.turrets.iter().map(|part| part.model).collect();
        });
    }
    let transformation = entry.transformation;
    super::picker::add_unit(owner, unit, &transformation, 1.0, sim_world);
    let own = graphic.texture(image.animation() as usize);
    let drawn = info.unit_textures.drawn(sim_world, seat_of(image.owner, sim_world), class.kind as i32, &graphic, own);
    let slot = lists.add_unit(entry);
    lists.insert_unit_model(layer, graphic.texture(0), drawn, slot);
    lists.insert_unit(Layer::Shadow, graphic.shadow_texture(), slot);
}

/// The render unit of a remembered unit that stands at `t` in `scale` over the ground at `ground_z`: one that is still
/// built is as high as it was, in its owner's scaffolding.
fn remembered_unit(
    image: &dop::Image,
    class: &dop::ImageClass,
    graphic: &Gobj,
    mut t: GeTransformation,
    scale: f32,
    ground_z: f32,
    sim_world: &ee_sim::World,
) -> RenderUnit {
    let object = &image.object;
    let (hit_points, frame) = (object.hit_points(), image.frame());
    if !object.is_built() && hit_points != 1 {
        let maximum = image.maximum.expect("live image upgrade");
        t.scale(1.0, 1.0, hit_points as f32 / maximum as f32);
    }
    let foundation = object.complex_fields().is_some_and(|c| c.is_foundation);
    let scaffolded = !object.is_built() && hit_points > 1;
    RenderUnit {
        transformation: t,
        player_color: player_color(image.owner, sim_world),
        graphic: Some(graphic.clone()),
        scaffolding: scaffolded
            .then(|| scaffolding_graphic(class.handle, PlayerHandle::from_raw(image.owner), sim_world))
            .flatten(),
        scale,
        shadow_scale: if foundation { 0.0 } else { class.shadow },
        ground_z,
        opacity: 1.0,
        category: class.category,
        unit_class_index: class.kind,
        animation: image.animation(),
        grid_size: class.tile_size,
        current_frame: frame,
        next_frame: frame,
        player_id: seat_of(image.owner, sim_world).map_or(-1, |seat| seat.index() as i32),
        is_fogged: true,
        second_full_opacity: class.kind == RO_TYPE_ROBOTIC_FARM && hit_points == 1,
        inner_collision_sphere: class.collision,
        class_scale: class.scale,
        air: class.air,
        ..Default::default()
    }
}

/// EERenderObject::FillGhostRecords: a render record for every ghost unit, when the ghost units changed.
fn fill_ghost_records(
    lists: &mut FrameLists,
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    textures: &UnitTextures<'_>,
    sim_world: &ee_sim::World,
) {
    let mut cursor = None;
    while let Some(obj) = {
        let world = sim_world;
        cursor.get_or_insert_with(|| session.ghost_units.draw_cursor(world)).next_in(world)
    } {
        let g = &obj.fields;
        let class = obj.class.handle;
        let stats = sim_world.upgrade(obj.upgrade).expect("ghost stats");
        let graphic = Gobj::of(owner.shared().graphics.active(), stats.links.model);
        let uc = &sim_world.unit_classes().by_handle(class).expect("ghost class").fields;
        let mut t = obj.transformation;
        t.m[2][3] += 0.001;
        if i64::from(uc.unit_type) == RO_TYPE_SPACE_TURRET {
            t.m[2][3] += SPACE_TURRET_HEIGHT;
        } else if i64::from(uc.unit_type) == RO_TYPE_ORBITAL_STATION {
            t.m[2][3] += SPACE_STATION_HEIGHT;
        }
        let player = PlayerHandle::opt_raw(g.player);
        let texture = graphic.as_ref().and_then(|graphic| {
            let own = graphic.texture(g.animation as usize);
            textures.drawn(sim_world, seat_of(g.player, sim_world), uc.unit_type as i32, graphic, own)
        });
        let unit = RenderUnit {
            transformation: t,
            player_color: player_color(player, sim_world),
            graphic,
            texture,
            scale: stats.fields.scale,
            opacity: 1.0,
            inner_collision_sphere: uc.inner_collision_sphere,
            class_scale: uc.scale,
            air: uc.domains.has(Domains::AIR),
            category: uc.category,
            animation: g.animation as i32,
            grid_size: uc.tile_size,
            current_frame: g.frame as u32,
            next_frame: g.frame as u32,
            can_place: g.can_place,
            ..Default::default()
        };
        lists.ghosts.push(RenderGhost {
            unit,
            heights: std::array::from_fn(|x| std::array::from_fn(|y| g.heights[x * 12 + y])),
            cells: g.footprint.map(|row| row.map(u8::from)),
            tile_x: g.tile_x,
            tile_y: g.tile_y,
            land_building: uc.is_land_building_class,
        });
    }
}

/// A candidate owns the small model snapshot needed by the viewport. Neither
/// the renderer nor the picker's callbacks need a borrowed simulation unit.
struct DrawnAsk<'a> {
    owner: &'a crate::sim_world::WorldCell,
    unit: UnitHandle,
    scale: f32,
    camera_yaw: f32,
    drawn: &'a mut BTreeSet<UnitHandle>,
    physical: Option<(ee_render::model_cache::PlacedModel, Option<ee_sim::world::unit::ModelVolumes>)>,
}

impl DrawnHost for DrawnAsk<'_> {
    fn first_drawn(&mut self) -> bool {
        self.drawn.insert(self.unit)
    }

    fn complex_in_view(&mut self) -> bool {
        let (placed, volumes) = self.physical.as_ref().expect("complex unit");
        match volumes {
            Some(volumes) => {
                let (viewport, orthographic) = self.owner.camera.projection();
                ee_sim::geom::visibility::volumes_visible(
                    &placed.location,
                    placed.scale,
                    volumes,
                    &viewport,
                    orthographic,
                )
            }
            None => placed_visible(self.owner, placed),
        }
    }

    fn model_in_view(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
        let z = terrain_in(sim_world).mesh_z(x, y);
        let t = placed(self.camera_yaw, x, y, z);
        let graphic = ee_sim::units::uu_body::unit_graphic(sim_world, Some(self.unit));
        let model = self.owner.shared().graphics.active().model(graphic, 0);
        model_in_view(self.owner, model, &t, self.scale)
    }
}

/// Follow each link only after the previous part's visibility and fill calls.
#[derive(Clone, Copy)]
enum Part {
    Outer(UnitHandle),
    After(UnitId),
}

impl Part {
    fn anchor(self) -> UnitKey {
        match self {
            Self::Outer(unit) => UnitKey::of(unit),
            Self::After(id) => UnitKey::Id(id),
        }
    }

    fn resolve<'a>(
        self,
        world: &'a ee_sim::World,
        anchor: &ee_sim::world::unit::Unit,
    ) -> Option<ee_sim::world::UnitView<'a>> {
        let units = world.units();
        let cx = anchor.unit.complex_unit;
        let id = match self {
            Self::Outer(_) => match cx {
                Some(complex) => super::records::outer_carrier(units, complex),
                None => units.id_of_handle(anchor.key())?,
            },
            Self::After(_) => units.get(cx?)?.complex.next_part?,
        };
        ee_sim::world::UnitView::from_world_id(world, id)
    }
}

struct DrawnUnit {
    id: UnitId,
    unit: UnitHandle,
    scale: f32,
    tree: bool,
    complex: Option<UnitHandle>,
    visible: bool,
}

/// Resolve the next part, its draw facts and its physical model together.
/// A unit whose footprint spans several tiles counts once (`drawn`).
fn drawn_unit(
    lists: &FrameLists,
    owner: &crate::sim_world::WorldCell,
    part: Part,
    tile: Option<ee_sim::ids::TileHandle>,
    drawn: &mut BTreeSet<UnitHandle>,
    player: P,
    camera_yaw: f32,
    sim_world: &ee_sim::World,
) -> Option<DrawnUnit> {
    let (units, objects) = lists.counts();
    let free_camera = owner.camera.free();
    let (id, unit, facts, complex, physical) = read_unit_in(
        part.anchor(),
        |w, anchor| {
            let u = part.resolve(w, anchor)?;
            let t = ee_sim::world::TileView::from_world_handle(w, tile).expect("a tile");
            let p = ee_sim::world::PlayerView::from_world_handle(w, player as u64).expect("a player");
            let facts = ee_render::frame::fill::unit_drawn_facts(w, u, t, p, free_camera, units, objects);
            let complex = u.complex_key_in(w);
            let physical = u.unit_fields().complex_unit.and_then(|id| w.units().get(id)).map(|c| {
                let pm = &c.physical_model;
                let placed = ee_render::model_cache::PlacedModel {
                    location: pm.location,
                    model: pm.model,
                    scale: pm.scale,
                    frame: pm.frame,
                };
                (placed, pm.built_volumes())
            });
            Some((u.unit_id()?, u.key(), facts, complex, physical))
        },
        sim_world,
    )?;
    let mut ask = DrawnAsk { owner, unit, drawn, scale: facts.scale, camera_yaw, physical };
    let visible = ee_render::frame::walk::unit_drawn(&facts, &mut ask, sim_world)
        && !super::picker::contains(owner, facts.id as u32);
    Some(DrawnUnit { id, unit, scale: facts.scale, tree: facts.is_tree, complex, visible })
}

/// EERenderObject::FillRenderLists: the frame's render lists: emptied, the units picked, the visible tiles
/// walked (units, map objects, remembered ones), the ghost units, then the music intensity and the ambient sounds.
pub(crate) fn fill_render_lists(
    g: &mut ee_render::renderer::system::System,
    own: &mut FillState,
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let mut drawn: BTreeSet<UnitHandle> = BTreeSet::new();
    let mut doppelgangers: BTreeSet<ee_sim::ids::DoppelgangerId> = BTreeSet::new();
    let player = PlayerHandle::opt_raw(crate::gamecpp::map::local(sim_world));
    let mut count = 0.0f32;
    let time = now();
    if session.camera.lists_current() {
        return;
    }
    g.renderer().game_scene_mut().clocks.sway.tick(time);
    let camera = &owner.camera;
    terrain_setup(g, owner, camera, sim_world);
    let mut info = FrameInfo {
        picked_unit: None,
        yaw: 0.0,
        fighting: 0.0,
        ambient: None,
        unit_textures: UnitTextures::of_frame(&mut own.textures, g.renderer().texture_library(), sim_world),
        scene: FillScene::of(g.renderer().game_scene()),
    };
    let lists = &mut own.lists;
    lists.clear();
    let free_camera = camera.free();
    // the units in a drawn selection box (the main game's, else the editor's or its trigger tab's)
    let (rectangle, scope) = if !free_camera {
        let scope = PlayerHandle::from_raw(player)
            .map_or(super::picker::PickScope::Pickable, |player| super::picker::PickScope::Owned(Some(player)));
        (crate::iced_ui::hud_model::world_selection().outline(), scope)
    } else {
        #[cfg(not(test))]
        let editor = crate::iced_ui::editor_view().and_then(|view| view.outline);
        #[cfg(test)]
        let editor = None::<ee_base::math::types::GeRectangle>;
        (editor, super::picker::PickScope::Pickable)
    };
    lists.picked = rectangle.map_or_else(Vec::new, |r| super::picker::pick_ids(owner, &r, scope, None, sim_world));
    info.fighting = 0.0;
    if !free_camera && own.ambient.count_frame() {
        info.ambient = Some(Default::default());
    }
    let direction = camera_direction(sim_world);
    info.yaw = um::um_arctan2(-direction.x, direction.y) - RO_YAW_OFFSET;
    {
        let ticks = if camera.counts_own_frames() { None } else { Some(owner.physics().worker().rts.ticks_run.get()) };
        let clocks = &mut g.renderer().game_scene_mut().clocks;
        clocks.frame = ticks.unwrap_or(clocks.frame).wrapping_add(1);
    }
    // port (R5a.3): no reference: the unit is only compared and read while the world's lock is held
    info.picked_unit = if !free_camera {
        let at = pointer_position();
        let unit = super::picker::pick_default_at(owner, [at.x, at.y], 1, false, sim_world);
        unit.filter(|_| super::records::with_unit_in(unit, |u| u.unit.hit_points, sim_world) > 0)
    } else {
        None
    };
    super::picker::reset(owner);
    let sight = super::map::Sight::capture(player, sim_world);
    let rows = owner.terrain_views.read(super::map::map_in(sim_world)).visible_rows().to_vec();
    for [y, first, last] in rows {
        for x in first..=last {
            let tile =
                crate::gamecpp::map::map_tile(crate::gamecpp::map::map_in(sim_world), x as i64, y as i64, sim_world);
            if !sight.visible(tile, sim_world) && !free_camera {
                continue;
            }
            for first in super::map::tile_units(tile, sim_world) {
                let mut part = Part::Outer(first);
                while let Some(candidate) =
                    drawn_unit(lists, owner, part, tile, &mut drawn, player, info.scene.camera_yaw, sim_world)
                {
                    part = Part::After(candidate.id);
                    if candidate.visible {
                        if !candidate.tree && candidate.complex.is_some() {
                            count += 1.0;
                        }
                        fill_live(lists, owner, camera, &candidate, &mut info, sim_world);
                    }
                }
            }
            if !sight.seen(tile, sim_world) && !free_camera {
                for d in super::map::tile_doppelgangers(tile, sim_world) {
                    let image = dop::image(sim_world, d);
                    if PlayerHandle::opt_raw(image.object.base.player.live()) != player
                        || (image.live_foundation && image.owner != player)
                    {
                        continue;
                    }
                    let class = image.class.expect("live remembered unit");
                    let (large, tree, obstacle) = (class.tile_size > 1, class.tree, class.obstacle);
                    if large && !doppelgangers.insert(d) {
                        continue;
                    }
                    if !tree {
                        // nature's food is drawn out of sight too: its copy would stand in the same place
                        let unit = image.object.base.unit.live();
                        if super::picker::draws(owner, unit, sim_world) {
                            continue;
                        }
                        let layer = Layer::drawn(obstacle);
                        fill_doppelganger_unit(lists, owner, &image, layer, x, y, &info, sim_world);
                    } else {
                        fill_doppelganger_object(lists, owner, &image, x, y, &mut info, sim_world);
                    }
                }
            }
        }
    }
    fill_ghost_records(lists, owner, session, &info.unit_textures, sim_world);
    lists.finish();
    camera.set_lists_current(true);
    let music_due = {
        let last = g.renderer().game_scene().clocks.music_last;
        music_follows_battle() && time.wrapping_sub(last) >= RO_MUSIC_PERIOD
    };
    if music_due {
        g.renderer().game_scene_mut().clocks.music_last = time;
        let current = owner.music.current_intensity();
        owner.music.intensity(ee_render::frame::walk::music_intensity(current, info.fighting, count));
    }
    if let Some(counts) = &info.ambient {
        own.ambient.update(counts, sim_world);
    }
}

/// EERenderObject::DrawGroundCircle in mode 2, its only call's (the priest tower's range): a 50-segment ground circle
/// of a radius around a location queued as a 3D line with the area-effect texture.
fn draw_ground_circle(
    lists: &mut FrameLists,
    scene: &FillScene,
    sim_world: &ee_sim::World,
    location: &GeTransformation,
    radius: f32,
) {
    // the 50 points on the ground and the first again, the strip's width: ee_gfx capture.rs
    let ground = ee_render::gfx::effect_common::EeGfxParticleGround::Terrain(terrain_in(sim_world));
    let (points, width) = ee_render::gfx::ffi_scene::ground_circle(&ground, location.x(), location.y(), radius);
    lists.lines.push(ListLine {
        points: points.iter().map(|p| [p.x, p.y, p.z, width]).collect(),
        texture: scene.area_effect,
        width: scene.grid_phase,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipart_walk_starts_at_the_carrier_and_checks_each_link_generation() {
        use ee_sim::world::unit::Unit;
        let mut world = ee_sim::World::new();
        let units = world.units_mut();
        let (carrier, _) = units.insert(Box::new(Unit::new(true)), false);
        let (part, p) = units.insert(Box::new(Unit::new(true)), false);
        let cx = units.get_mut(carrier).unwrap();
        cx.unit.complex_unit = Some(carrier);
        cx.complex.next_part = Some(part);
        let tail = units.get_mut(part).unwrap();
        tail.unit.complex_unit = Some(part);
        tail.complex.previous_part = Some(carrier);
        let resolve = |world: &ee_sim::World, step: Part| step.resolve(world, step.anchor().resolve(world)?)?.unit_id();
        assert_eq!(resolve(&world, Part::Outer(p)), Some(carrier));
        assert_eq!(resolve(&world, Part::After(carrier)), Some(part));
        assert_eq!(resolve(&world, Part::After(part)), None);
        world.units_mut().remove(part).unwrap();
        let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        assert_ne!(replacement, part);
        assert_eq!(resolve(&world, Part::After(carrier)), None);
        assert_eq!(resolve(&world, Part::After(part)), None);
        let (simple, handle) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        assert_eq!(resolve(&world, Part::Outer(handle)), Some(simple));
        assert_eq!(resolve(&world, Part::After(simple)), None);
    }

    #[test]
    fn a_player_s_textures_go_by_its_seat_and_not_by_when_it_was_made() {
        let mut world = ee_sim::World::new();
        let seats = [3, 1].map(|seat| PlayerId::new(seat).unwrap());
        for seat in seats {
            world.set_player(seat, Box::new(ee_sim::world::Player::new()));
        }
        assert_eq!(seats.map(|seat| seat_of(world.player_key(seat), &world)), seats.map(Some));
        let gone = world.player_key(seats[0]);
        world.take_player(seats[0]);
        assert_eq!((seat_of(gone, &world), seat_of(None::<PlayerHandle>, &world)), (None, None));
    }

    /// The unit under the mouse is reported from inside the fill, which has one of the lists' render units: when the lists
    /// were behind their own lock there, the first frame of a game waited for itself with the World in hand.
    #[test]
    fn a_fill_that_has_the_pools_can_select_and_point_at_its_unit() {
        let world = ee_sim::World::new();
        let mut host = GameFill::new(&world);
        let mut lists = FrameLists::default();
        lists.add_unit(RenderUnit::default());
        let slot = lists.add_unit(RenderUnit::default());
        host.select();
        host.point_at();
        host.file(&mut lists, slot);
        let filled = lists.unit(slot);
        assert!(lists.selected_units().all(|u| std::ptr::eq(u, filled)) && lists.selected_units().count() == 1);
        assert!(lists.pointed_at().is_some_and(|u| std::ptr::eq(u, filled)));
    }

    /// Its entry was one that another unit had left, and it took that unit's owner for its own.
    #[test]
    fn a_remembered_building_stands_in_its_owners_scaffolding() {
        use ee_sim::ids::{ClassId, PlayerId};
        use ee_sim::world::{Player, UnitClass, UnitClassUpgrade};
        let mut world = ee_sim::World::new();
        let mut table = ee_sim::geom::graphic_store::GraphicTable::default();
        let graphics: [_; 3] = std::array::from_fn(|_| {
            let mut row = ee_sim::geom::graphic_store::GraphicDefinition::default();
            row.fields.media_index = 1;
            table.push(row)
        });
        world.install_graphics(table);
        let (building, scaffolding) = (ClassId::new(3), ClassId::new(1));
        world.unit_classes_mut().insert(scaffolding, UnitClass::new());
        let mut class = UnitClass::new();
        class.links.scaffolding_class = Some(scaffolding);
        let class = world.unit_classes_mut().insert(building, class);
        let [first, second] = [1, 2].map(|player_id| {
            let mut upgrade = UnitClassUpgrade::new(Some(scaffolding));
            upgrade.links.model = graphics[player_id];
            let upgrade = world.register_upgrade(upgrade);
            let mut player = Box::new(Player::new());
            player.rts.player_id = player_id as u32;
            player.objects.upgrades = vec![None, Some(upgrade)];
            let id = PlayerId::from_index(player_id).unwrap();
            world.set_player(id, player);
            world.player_handle(id) as P
        });
        let image = |owner: P, hit_points: i32| {
            let mut image = dop::Image { owner, maximum: Some(100), ..Default::default() };
            image.object.base.is_complex = true;
            image.object.complex.packed_hit_points = hit_points;
            image
        };
        let class = dop::ImageClass {
            handle: class,
            tree: false,
            obstacle: true,
            faces_camera: false,
            air: false,
            scale: 1.0,
            shadow: 0.5,
            collision: 0.0,
            tile_size: 2,
            category: ee_sim::unit_ids::EEUnitCategory::default(),
            kind: 3,
        };
        let graphic = Gobj::of(world.graphics(), graphics[0]).unwrap();
        let entry = |image| remembered_unit(&image, &class, &graphic, GeTransformation::IDENTITY, 1.0, 0.0, &world);
        for (owner, id) in [(first, 1), (second, 2)] {
            let unit = entry(image(owner, 40));
            assert_eq!((unit.player_id, unit.graphic.as_ref()), (id, Some(&graphic)));
            assert_eq!(unit.scaffolding.map(|g| g.handle()), graphics[id as usize]);
            assert_eq!(unit.transformation.m[2][2], 0.4);
            // a foundation without work on it, and a finished building
            for hit_points in [1, 100 | i32::MIN] {
                let unit = entry(image(owner, hit_points));
                assert!(unit.scaffolding.is_none());
                assert_eq!(unit.transformation.m[2][2], 1.0);
            }
        }
    }

    #[test]
    fn a_placed_model_faces_the_yaw_at_its_point() {
        let t = placed(0.0, 3.0, 4.0, 5.0);
        assert_eq!((t.x(), t.y(), t.z()), (3.0, 4.0, 5.0));
        assert_eq!(t.m[3], [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(t.m[0][0], 1.0);
        assert_eq!(t.m[1][1], 1.0);
    }

    #[test]
    fn the_cliff_textures_are_the_original_thirteen() {
        assert_eq!(RO_CLIFF_TEXTURES.len(), 13);
        assert_eq!(RO_CLIFF_TEXTURES[0].to_bytes(), b"textures\\spacecliff_1");
        assert_eq!(RO_CLIFF_TEXTURES[12].to_bytes(), b"textures\\cliffedge_5");
    }
}
