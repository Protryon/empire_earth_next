//! The render objects' per-frame bodies (was EERenderObject.cpp; game core lane round 9): the frame's render lists
//! (FillRenderLists: the visible tiles' units, map objects and remembered ones, the ghost units, the music and the
//! ambient sounds), the scene's clocks, fade, letterbox, camera and time-of-day lights (Fn10C036), the terrain pass's
//! set-up (Fn10E8D1), the effects' rows, the lighting set-ups' rasterizer calls, the scene's start and release, the
//! render objects' posts, and the raster table's and the fill host's answers that were more than one C++ statement.
//! Each C++ call or member is a case of EERenderObject.cpp's `EECore9OpA` ([`super::EeGameCpp`]); the C++ functions
//! forward here. The arithmetic is ee_gfx's (scene.rs, capture.rs, fill.rs, lighting.rs), called as the C++ called it.
//!
//! Only a game with a window runs these (the tour, gates.sh): EE-SIM draws nothing.

use std::collections::BTreeSet;
use std::ffi::CStr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeRectangle, GeTransformation, GeVector};
use ee_base::math::um;
use ee_render::gestate::StageOperation;
use ee_render::gfx::capture;
use ee_render::gfx::effect_reads::Gobj;
use ee_render::gfx::effects::EeGfxColor;
use ee_render::gfx::fill::{fill_object_fields, fill_unit_fields, EeGfxFillFrame, FillHost};
use ee_render::gfx::lighting::{lighting, EeGfxLighting, EeGfxLightingInputs, EeGfxRasterOpKind, EeGfxRasterOps};
use ee_render::gfx::raster::EeGfxTextureLoad;
use ee_render::gfx::rfil::{EeGfxListGhost, EeGfxListLine, EeGfxListUnit};
use ee_render::gfx::scene::{self, EeGfxSceneClocks, EeGfxSceneFade};
use ee_render::gfx::walk::DrawnHost;
use ee_render::renderer::textures::AnimatedTextureId;
use ee_render::renderer::Renderer;

use super::map::terrain_in;
use super::rast::{game_viewport, rast};
use super::records::{dop, read_unit_in, UnitKey};
use super::ro_lists::{
    insert, object_at, object_count, set_object_count, set_unit_count, unit_at, unit_count, with_pools, Layer,
    RenderMap,
};
use super::{set_position, P};
use ee_sim::ids::UnitId;

/// `gMouse->mPosition`.
#[cfg(not(test))]
fn pointer_position() -> Ge2DPoint {
    crate::rts::mouse::position()
}

#[cfg(test)]
fn pointer_position() -> Ge2DPoint {
    unreachable!("no mouse in the tests")
}

/// A player's colour (`mColor`).
fn player_color(player: P, sim_world: &ee_sim::World) -> [f32; 3] {
    super::pcolor(player, sim_world)
}

/// The class's scaffolding model for player `player` (`gWorld.mPlayers[player]`'s upgrade of the scaffolding class),
/// 0 for a class without one.
fn scaffolding_model(_owner: &crate::sim_world::WorldCell, class: P, player: usize, sim_world: &ee_sim::World) -> P {
    let Some(scaffolding) = sim_world.unit_classes().by_handle(class as u64).and_then(|c| c.links.mScaffoldingClass)
    else {
        return 0;
    };
    (|world: &ee_sim::World| {
        let Some(owner) = ee_sim::world::WorldView::from_world(world).and_then(|v| v.player(player)) else { return 0 };
        let upgrade = ee_sim::units::player_upgrades::at(world, owner.handle(), usize::from(scaffolding.raw()));
        world.upgrade(upgrade).map_or(0, |u| u.links.mModel.raw())
    })(sim_world)
}

/// `gMusicFollowsBattle` (a reference into the preferences).
fn music_follows_battle() -> bool {
    super::global_objects::with_settings(|p| p.mMusicEnabled)
}

/// `kUnitTypeRoboticFarm`, `kUnitTypeSpaceTurret`, `kUnitTypeOrbitalSpaceStation` (static_asserted by the C++).
const RO_TYPE_ROBOTIC_FARM: u32 = 0x33a;
const RO_TYPE_SPACE_TURRET: i64 = 0x302;
const RO_TYPE_ORBITAL_STATION: i64 = 0x31f;
/// How far above the ground space turrets and orbital stations are drawn.
const SPACE_TURRET_HEIGHT: f32 = 0.7;
const SPACE_STATION_HEIGHT: f32 = 1.5;
/// `kAreaEffectMorale`, `kAreaEffectMoraleFromBuildings`, `kAreaEffectMoraleFromMilitaryHeroes`.
#[cfg_attr(test, allow(dead_code))]
const RO_AE_MORALE: [i64; 3] = [2, 5, 6];
/// The render pools' sizes (`EERenderLists::mRenderUnits`, `mRenderShadows`).
const RO_UNIT_POOL: u32 = 0x200;
const RO_OBJECT_POOL: u32 = 0x600;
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

// the file's statics that only these bodies read (the original's .bss; provisional names)
/// `sSwayClock` (0x529084) and its last time `sU529094`
static SWAY_CLOCK: AtomicU32 = AtomicU32::new(0);
static SWAY_LAST: AtomicU32 = AtomicU32::new(0);
/// `sU529090`: the music check's last time; `sL52908C`: the frame counter
static MUSIC_LAST: Mutex<u32> = Mutex::new(0);
static FRAME_COUNTER: Mutex<u32> = Mutex::new(0);
/// Fn10C036's and Fn10E8D1's `static unsigned long sLastTime = TMGetTime()`
static SCENE_LAST: Mutex<Option<u32>> = Mutex::new(None);
static TERRAIN_LAST: Mutex<Option<u32>> = Mutex::new(None);
/// The space-cliff textures (was gU4E8EF0, 0x4e8ef0; the renderer's, loaded once by LoadCliffTextures and kept for
/// the session, handed to the terrain mesh).
pub(crate) static CLIFF_TEXTURES: Mutex<Vec<Option<AnimatedTextureId>>> = Mutex::new(Vec::new());
/// `sSceneInitialised` (0x529064)
static SCENE_INITIALISED: AtomicBool = AtomicBool::new(false);

/// Render environment and its scene state. Fade, fog and sunlight are copied
/// together for each lighting pass, before calling the renderer.
struct SceneEnvironment {
    env: RenderEnv,
    fade: EeGfxSceneFade,
    ambient: [f32; 3],
    fog: [f32; 3],
    sun: GeVector,
}

/// Original EERenderEnvironment fields in layout order.
struct RenderEnv {
    direction: [f32; 3],
    terrain_ambient_color: [f32; 3],
    terrain_light_color: [f32; 3],
    unit_ambient_color: [f32; 3],
    unit_light_color: [f32; 3],
    prelit_color: [f32; 3],
    dim_prelit_color: [f32; 3],
    color54: [f32; 3],
    unit_ambient_intensity: f32,
    unit_light_intensity: f32,
    terrain_ambient_intensity: f32,
    terrain_light_intensity: f32,
    sea_level: f32,
    time_of_day: f32,
    water_phase: f32,
    cloud_offset: f32,
    wind_speed: f32,
    camera_yaw: f32,
    show_hidden_units: i32,
    b8c: bool,
    time_of_day_changed: bool,
}

/// `EERenderFrameInfo` (ee/EERenderLists.h), member for member: FillRenderLists' frame state.
pub(super) struct FrameInfo {
    pub(super) picked_unit: P,
    pub(super) yaw: f32,
    pub(super) fighting: f32,
    pub(super) frame: u32,
    pub(super) ambient: bool,
}

fn now() -> u32 {
    ee_base::time::current_time() as u32
}

/// `gRenderEnvironment` (0x528ce0; its ctor 0x111722): the graphics thread's lighting and sky state, Rust's since
/// round 10 (no C++ reads it).
const RO_WHITE: [f32; 3] = [1.0, 1.0, 1.0];
impl Default for SceneEnvironment {
    fn default() -> Self {
        Self {
            fade: EeGfxSceneFade::default(),
            ambient: RO_WHITE,
            fog: RO_WHITE,
            sun: GeVector::default(),
            env: RenderEnv {
                direction: [0.0; 3],
                terrain_ambient_color: RO_WHITE,
                terrain_light_color: RO_WHITE,
                unit_ambient_color: RO_WHITE,
                unit_light_color: RO_WHITE,
                prelit_color: RO_WHITE,
                dim_prelit_color: RO_WHITE,
                color54: RO_WHITE,
                unit_ambient_intensity: 0.0,
                unit_light_intensity: 0.0,
                terrain_ambient_intensity: 0.0,
                terrain_light_intensity: 0.0,
                sea_level: 0.0,
                time_of_day: 0.0,
                water_phase: 0.0,
                cloud_offset: 0.0,
                wind_speed: 1.25e-6,
                camera_yaw: 0.0,
                show_hidden_units: 1,
                b8c: false,
                time_of_day_changed: true,
            },
        }
    }
}

impl SceneEnvironment {
    fn reset_scene(&mut self) {
        self.env.time_of_day = -100.0;
        self.ambient = [0.663, 0.784, 1.0];
        scene::reset(&mut self.fade);
    }
}

static RENDER_ENV: std::sync::LazyLock<Mutex<SceneEnvironment>> = std::sync::LazyLock::new(Mutex::default);

fn with_env<R>(f: impl FnOnce(&mut SceneEnvironment) -> R) -> R {
    f(&mut RENDER_ENV.lock().unwrap_or_else(|e| e.into_inner()))
}

/// `gRenderEnvironment.mCameraYaw` (the units' scene).
pub fn camera_yaw() -> f32 {
    with_env(|e| e.env.camera_yaw)
}

/// `gRenderEnvironment.mTimeOfDay` and `mCloudOffset` (the terrain's frame).
pub fn time_of_day_and_cloud_offset() -> (f32, f32) {
    with_env(|e| (e.env.time_of_day, e.env.cloud_offset))
}

/// Publish the terrain frame's fog and cloud state before its lighting pass.
pub(super) fn set_terrain_atmosphere(fog: EeGfxColor, offset: f32) {
    with_env(|e| {
        e.fog = rgb(fog);
        e.env.cloud_offset = offset;
    });
}

/// A C++ bool global by its address op.
/// `gOrthographicView`.
pub(crate) fn orthographic() -> bool {
    super::orthographic()
}

/// `gUnitPicker.AddUnit(unit, transformation, pixel size)`.
fn picker_add(
    owner: &crate::sim_world::WorldCell,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    unit: P,
    t: &GeTransformation,
    size: f32,
    sim_world: &ee_sim::World,
) {
    super::picker::add_unit(owner, camera, unit, t, size, sim_world);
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
    let t = crate::gamecpp::records::world_rts(&sim_world.shared).mTransformation;
    t.apply_vector(GeVector::new(0.0, 1.0, 0.0))
}

/// `GEPhysicalModel::Intersects(gViewport, gOrthographicView)` (false without a model).
fn placed_visible(owner: &crate::sim_world::WorldCell, placed: &ee_render::model_cache::PlacedModel) -> bool {
    placed.visible(&owner.graphics().media().models, &super::rast::game_viewport(), orthographic()).unwrap_or(false)
}

/// `GEPhysicalModel(model, location, scale).Intersects(gViewport, gOrthographicView)`.
fn model_in_view(
    owner: &crate::sim_world::WorldCell,
    model: Option<ee_sim::geom::model_handle::ModelHandle>,
    t: &GeTransformation,
    scale: f32,
) -> bool {
    placed_visible(owner, &ee_render::model_cache::PlacedModel { location: *t, model, scale, frame: 0 })
}

// ---------------------------------------------------------------------------------------------- the scene

/// EEInitialiseScene: the light and the time-of-day colour, the fade and letterbox, the scene's flags, the effect
/// queues, the render units' bars, once per scene, and the shared bitmap.
pub fn initialise_scene(camera: &ee_sim::world::camera_targets::CameraTargets) {
    if SCENE_INITIALISED.load(Relaxed) {
        return;
    }
    super::gfxops_direct::light_set_attenuation(0, 1.0);
    super::gfxops_direct::light_set_attenuation(1, 0.0);
    with_env(SceneEnvironment::reset_scene);
    super::gfxops_direct::light_set_style(1);
    super::gfxops_direct::light_set_attenuation(2, 0.0);
    ee_render::gfx::effect_obj::reset_scene_queues();
    super::globals::set!(gB529066, false);
    camera.set_following(false);
    super::globals::set!(gB529068, false);
    super::globals::set!(gF4BE374, 1.0);
    with_pools(|p| {
        for u in p.units.iter_mut() {
            u.health_bars.resize(1, 0.0);
        }
    });
    SCENE_INITIALISED.store(true, Relaxed);
}

pub(super) fn scene_initialised() -> bool {
    SCENE_INITIALISED.load(Relaxed)
}

/// EEReleaseScene: the effect queues' references dropped, the render pools and lists emptied, the shared bitmap
/// released and the unit picker reset (only after EEInitialiseScene).
pub fn release_scene(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    if !scene_initialised() {
        return;
    }
    super::world_read_lock(true);
    ee_render::gfx::effect_obj::queues_clear(sim_world);
    unload_render_objects();
    unload_render_units();
    clear_lists();
    set_unit_count(0);
    set_object_count(0);
    unload_ghost_records();
    super::world_read_lock(false);
    crate::gamecpp::sim_calls::picker_reset(owner);
    SCENE_INITIALISED.store(false, Relaxed);
}

/// The six texture maps and the two selected lists emptied (FillRenderLists' and EEReleaseScene's order).
fn clear_lists() {
    super::ro_lists::clear();
}

/// UnloadRenderShadows: every pooled map object's media unloaded, the pool emptied.
fn unload_render_objects() {
    let count = object_count();
    for i in 0..count {
        let object = with_pools(|p| p.objects[i as usize].object as P);
        super::media_load(object, false);
    }
    set_object_count(0);
}

/// UnloadRenderUnits: every pooled render unit's media unloaded, its bars and turning parts reset; the pointed-at
/// unit and object cleared, the pool emptied.
fn unload_render_units() {
    let count = unit_count();
    for i in 0..count {
        let head = with_pools(|p| p.units[i as usize].head);
        super::media_load(head.source as P, false);
        if head.source2 != 0 {
            super::media_load(head.source2 as P, false);
        }
        with_pools(|p| {
            let u = &mut p.units[i as usize];
            u.health_bars.resize(1, 0.0);
            u.turret_angles.clear();
            u.turret_models.clear();
            u.orbital_angles.clear();
            u.orbital_models.clear();
            u.wheel_angles.clear();
            u.wheel_models.clear();
        });
    }
    super::ro_lists::clear_selected();
    set_unit_count(0);
}

/// UnloadGhostRecords: the ghost records emptied from the back, each one's media unloaded.
fn unload_ghost_records() {
    while let Some(g) = with_pools(|p| p.ghosts.pop()) {
        super::media_load(g.unit.head.source as P, false);
    }
}

/// EEStartLetterboxOut / EEStartLetterboxIn over a number of frames (at once for 0).
pub fn letterbox(out: bool, frames: u32) {
    let zoom = super::globals::get!(gF4BE374);
    with_env(|e| scene::start_letterbox(&mut e.fade, out, frames, zoom))
}

/// TEST ONLY (the renderer's reference scenes, fixture/scene.rs): the frame clocks restarted at time `now` (the
/// graphics thread's frozen clock): the grid, water, ripple, cloud and sway clocks at 0 and the last frame times at `now`,
/// so the frames show the same phases whatever the run's history.
pub fn restart_frame_clocks(system: &mut ee_render::renderer::system::System, now: u32) {
    *SCENE_LAST.lock().unwrap() = Some(now);
    *TERRAIN_LAST.lock().unwrap() = Some(now);
    with_env(|e| {
        e.env.water_phase = 0.0;
        e.env.cloud_offset = 0.0;
    });
    super::globals::set!(gU4E9330, 0.0);
    super::rast::scene_in(system, |s| {
        s.restart_terrain_water();
        s.restart_water_time();
    });
    // the trees' sway: its clock at 0, its last step now (it steps every period of the frozen clock: never)
    SWAY_CLOCK.store(0, Relaxed);
    SWAY_LAST.store(now, Relaxed);
}

/// EERenderObject::Fn10C036: the grid, water and cloud clocks, the light fade, the letterbox and the view zoom (the
/// bars cleared, the view band set, the UI's backgrounds shown or hidden), the camera and viewport, and the light
/// colours on a time-of-day change; once per frame (gB529066).
pub fn frame_clocks_and_camera(
    g: &mut ee_render::renderer::system::System,
    owner: &crate::sim_world::WorldCell,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    sim_world: &mut ee_sim::World,
) {
    let time_of_day = crate::gamecpp::records::world_fields(&sim_world.shared).mTimeOfDay;
    let last = {
        let mut s = SCENE_LAST.lock().unwrap();
        *s.get_or_insert_with(now)
    };
    if super::globals::get!(gB529066) {
        return;
    }
    let now = now();
    let elapsed = now.wrapping_sub(last) as f32;
    *SCENE_LAST.lock().unwrap() = Some(now);
    // the clocks, the fade and the letterbox: ee_gfx scene.rs
    let manager = crate::gamecpp::records::world_fields(&sim_world.shared).mEnvironmentManager as P;
    let wind = crate::gamecpp::records::with_environment(manager, |e| e.mWind);
    let grid = super::globals::get!(gU4E9330);
    let zoom = super::globals::get!(gF4BE374);
    let (grid_next, step) = with_env(|e| {
        e.env.wind_speed = wind;
        let mut clocks =
            EeGfxSceneClocks { grid_phase: grid, water_phase: e.env.water_phase, cloud_offset: e.env.cloud_offset };
        scene::step_clocks(&mut clocks, elapsed, e.env.wind_speed);
        e.env.water_phase = clocks.water_phase;
        e.env.cloud_offset = clocks.cloud_offset;
        (clocks.grid_phase, scene::step(&mut e.fade, elapsed, zoom))
    });
    super::globals::set!(gU4E9330, grid_next);
    let height = (super::records::with_settings(|s| s.mGameWindowHeight) as i64) as i32 as f32;
    let width = (super::records::with_settings(|s| s.mGameWindowWidth) as i64) as i32 as f32;
    let bars = scene::letterbox(step.zoom, height);
    let mut clear = |top: f32, bottom: f32| {
        let r = GeRectangle { bottom, left: 0.0, right: width, top };
        rast().clear_black_on(&mut g.gx(), &r);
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
            super::gfxops_direct::show_all_backgrounds(true, sim_world);
            crate::frame::request_redraw();
        }
        if step.hide_backgrounds {
            super::gfxops_direct::show_all_backgrounds(false, sim_world);
            crate::frame::request_redraw();
        }
    }
    super::globals::set!(gF4BE374, step.zoom);
    let transformation = crate::gamecpp::records::world_rts(&sim_world.shared).mTransformation;
    let game = super::rast::update_game_viewport(|game| {
        game.set_camera(&transformation);
        *game
    });
    super::rast::publish_projection(camera, &game);
    rast().set_viewport_in(g, &game);
    super::rast::scene_viewport(g.renderer(), &game);
    camera.frame.publish(game);
    let direction = camera_direction(sim_world);
    let wind = crate::gamecpp::records::world_fields(&sim_world.shared).mWindDirection;
    let wind_direction = [wind.x, wind.y, wind.z];
    let changed = with_env(|e| {
        e.env.camera_yaw = um::um_arctan2(-direction.x, direction.y);
        e.env.direction = wind_direction;
        e.env.sea_level = 0.0;
        e.env.b8c = false;
        e.env.time_of_day != time_of_day
    });
    if changed {
        let (ambient, sun, moon) = (
            with_env(|e| e.ambient),
            crate::gamecpp::records::world_fields(&sim_world.shared).mSunDirection,
            crate::gamecpp::records::world_fields(&sim_world.shared).mMoonDirection,
        );
        // the blend of the 17 key frames, the lit direction and the prelit colour: ee_gfx scene.rs
        let mut tables = scene::initial_tables();
        tables.ambient_color = color(ambient);
        tables.sun = sun;
        tables.moon = moon;
        let light = scene::daylight(&tables, time_of_day);
        with_env(|e| {
            e.sun = light.direction;
            e.env.time_of_day = time_of_day;
            e.env.time_of_day_changed = true;
            let blend = rgb(light.light);
            let prelit = rgb(light.prelit);
            e.env.terrain_light_color = blend;
            e.env.unit_light_color = blend;
            e.env.terrain_ambient_color = ambient;
            e.env.unit_ambient_color = ambient;
            e.env.terrain_light_intensity = light.light_intensity;
            e.env.unit_light_intensity = light.light_intensity;
            e.env.terrain_ambient_intensity = light.ambient_intensity;
            e.env.unit_ambient_intensity = light.unit_ambient_intensity;
            e.env.prelit_color = prelit;
            e.env.dim_prelit_color = rgb(light.dim_prelit);
            e.env.color54 = prelit;
        });
    } else {
        with_env(|e| e.env.time_of_day_changed = false);
    }
    if (changed || step.fade_changed) && camera.following() {
        let ops = lighting_ops(EeGfxLighting::Terrain);
        let rows = owner.terrain_views.read(super::map::map_in(sim_world)).visible_rows().len();
        let lights = {
            let r = g.renderer();
            apply_lighting(r, &ops);
            super::rast::light_terrain(r, rows)
        };
        super::ro_views::te_terrain_lights(g, lights);
    }
    let hidden = super::global_objects::with_settings(|p| p.mL5BC);
    with_env(|e| e.env.show_hidden_units = hidden);
    super::globals::set!(gB529066, true);
}

/// EERenderObject::Fn10E8D1: the terrain pass's set-up: the frame's scene state, the space-cliff textures, the
/// visible terrain and its lighting, then the camera transform (at most every 100 ms while the camera follows).
pub fn terrain_setup(
    g: &mut ee_render::renderer::system::System,
    owner: &crate::sim_world::WorldCell,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    sim_world: &mut ee_sim::World,
) {
    let last = {
        let mut s = TERRAIN_LAST.lock().unwrap();
        *s.get_or_insert_with(now)
    };
    let viewport = game_viewport();
    let now = now();
    let elapsed = now.wrapping_sub(last);
    if !camera.following() {
        frame_clocks_and_camera(g, owner, camera, sim_world);
        if super::map::terrain_in(sim_world).is_space_map()
            && owner.terrain_views.read(super::map::map_in(sim_world)).space_cliff_texture_count() < 1
            && CLIFF_TEXTURES.lock().unwrap().is_empty()
        {
            load_cliff_textures(&g.renderer().media().textures);
        }
        let need_cliffs = super::map::terrain_in(sim_world).is_space_map()
            && owner.terrain_views.read(super::map::map_in(sim_world)).space_cliff_texture_count() < 1;
        let mut render = owner.terrain_views.write(super::map::map_in(sim_world));
        if need_cliffs {
            render.set_space_cliff_textures(&CLIFF_TEXTURES.lock().unwrap());
        }
        render.update_visible_terrain(terrain_in(sim_world), &viewport, orthographic());
        drop(render);
        let ops = lighting_ops(EeGfxLighting::Terrain);
        let rows = owner.terrain_views.read(super::map::map_in(sim_world)).visible_rows().len();
        let lights = {
            let r = g.renderer();
            apply_lighting(r, &ops);
            super::rast::light_terrain(r, rows)
        };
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
        *TERRAIN_LAST.lock().unwrap() = Some(now);
    }
    camera.set_following(true);
}

/// LoadCliffTextures: the space-cliff and cliff-edge textures loaded into gU4E8EF0 (16 bits with alpha and MIP
/// levels, modulated; the renderer's: R4.5b step 5 part 2).
fn load_cliff_textures(library: &ee_render::renderer::textures::TextureLibrary) {
    let load = EeGfxTextureLoad {
        pixel_depth: 16,
        mip_levels_to_drop: 0,
        frame_format: 0,
        volatility: 1,
        use_pack: true,
        has_alpha: true,
        mip_maps: true,
        alpha_mode: StageOperation::Modulate,
        color_mode: StageOperation::Modulate,
        min_filter: 0,
        mag_filter: 0,
        mip_filter: 1,
        mip_bias: 0.0,
        addressing: 0,
    };
    let mut textures = CLIFF_TEXTURES.lock().unwrap();
    for name in RO_CLIFF_TEXTURES {
        textures.push(super::ro_models::load_animated(library, &name.to_string_lossy(), &load));
    }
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
pub(crate) fn sky_lights() -> (f32, EeGfxColor) {
    with_env(|e| (e.fade.light_fade, color(e.env.color54)))
}

/// The scene's fog (`SceneFog`'s ops): (start, end, colour), None when it is off (the orthographic view).
#[cfg(not(test))]
pub(crate) fn scene_fog() -> Option<(f32, f32, [f32; 3])> {
    let ops = lighting(EeGfxLighting::SceneFog, &lighting_inputs());
    let (mut on, mut range, mut color) = (false, (0.0, 0.0), [0.0; 3]);
    for op in ops.as_slice() {
        match op.kind {
            EeGfxRasterOpKind::Fog => on = op.value != 0,
            EeGfxRasterOpKind::FogRange => range = (op.f[0], op.f[1]),
            EeGfxRasterOpKind::FogColor => color = op.f,
            _ => {}
        }
    }
    on.then_some((range.0, range.1, color))
}

/// The lighting's inputs as the frame has them.
pub(super) fn lighting_inputs() -> EeGfxLightingInputs {
    with_env(|e| EeGfxLightingInputs {
        light_fade: e.fade.light_fade,
        fog_color: color(e.fog),
        orthographic: super::orthographic(),
        unit_lighting: super::global_objects::with_settings(|p| p.mUnitLighting),
        rear_clipping: game_viewport().rear_clipping_distance,
        zoom_lock: super::global_objects::with_settings(|p| p.mZoomLock),
        prelit: color(e.env.prelit_color),
        dim_prelit: color(e.env.dim_prelit_color),
        cloud: color(e.env.color54),
        terrain_ambient: color(e.env.terrain_ambient_color),
        terrain_light: color(e.env.terrain_light_color),
        unit_ambient: color(e.env.unit_ambient_color),
        unit_light: color(e.env.unit_light_color),
        terrain_ambient_intensity: e.env.terrain_ambient_intensity,
        terrain_light_intensity: e.env.terrain_light_intensity,
        unit_ambient_intensity: e.env.unit_ambient_intensity,
        unit_light_intensity: e.env.unit_light_intensity,
        sun: e.sun,
    })
}

/// The lighting set-up `kind`'s operations, from the frame's inputs. Read them before taking the renderer: the
/// inputs' locks (the environment, the settings, the viewport) are not taken inside it.
pub(super) fn lighting_ops(kind: EeGfxLighting) -> EeGfxRasterOps {
    lighting(kind, &lighting_inputs())
}

/// A lighting set-up's operations applied to the 3D scene's draw state and lights.
pub(super) fn apply_lighting(r: &mut Renderer, ops: &EeGfxRasterOps) {
    for op in ops.as_slice() {
        let (v, f) = (op.value, op.f);
        match op.kind {
            EeGfxRasterOpKind::Fog => r.scene_state_mut().fog_state = v,
            EeGfxRasterOpKind::FogColor => r.scene_state_mut().set_fog_color(f),
            EeGfxRasterOpKind::FogRange => r.scene_state_mut().set_fog_range(f[0], f[1]),
            EeGfxRasterOpKind::FogType => r.scene_state_mut().fog.kind = v,
            EeGfxRasterOpKind::AmbientColor => r.scene_state_mut().set_ambient_color(f),
            EeGfxRasterOpKind::AmbientIntensity => r.scene_state_mut().set_ambient_intensity(f[0]),
            EeGfxRasterOpKind::RemoveLights => r.scene_lights_mut().clear(),
            EeGfxRasterOpKind::Lighting => r.scene_state_mut().lighting = v,
            EeGfxRasterOpKind::LightColor => super::gfxops_direct::light_set_color([f[0], f[1], f[2]]),
            EeGfxRasterOpKind::LightIntensity => super::gfxops_direct::light_set_intensity(f[0]),
            EeGfxRasterOpKind::LightDirection => super::gfxops_direct::light_set_direction([f[0], f[1], f[2]]),
            EeGfxRasterOpKind::AddLight => super::gfxops_direct::rast_light(r, false),
            EeGfxRasterOpKind::UpdateLight => super::gfxops_direct::rast_light(r, true),
        };
    }
}

/// The raster table's `lighting`: the set-up `kind` applied in the graphics system the replay holds. The lighting's
/// inputs are leaf reads (the environment, the settings, the viewport), which never take the system.
pub(crate) fn apply_lighting_kind_in(g: &mut ee_render::renderer::system::System, kind: EeGfxLighting) {
    let ops = lighting_ops(kind);
    apply_lighting(g.renderer(), &ops);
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
struct GameFill<'a>(&'a ee_sim::World, Option<Vec<u8>>);

impl<'a> GameFill<'a> {
    fn unit_rec(&self, unit: UnitId) -> &'a ee_sim::world::unit::Unit {
        self.0.units().get(unit).expect("live unit")
    }
    fn complex_rec(&self, unit: UnitId) -> &'a ee_sim::world::unit::Unit {
        let u = self.unit_rec(unit);
        u.unit.mComplexUnit.and_then(|id| self.0.units().get(id)).unwrap_or(u)
    }
    /// The complex unit's handle, as the selected groups hold it.
    fn complex_handle(&self, unit: UnitId) -> u64 {
        let units = self.0.units();
        let complex = self.unit_rec(unit).unit.mComplexUnit.and_then(|id| units.handle_of(id));
        complex.or_else(|| units.handle_of(unit)).expect("live unit")
    }
    fn player_rec(&self, player: u64) -> Option<&'a ee_sim::world::player::Player> {
        let id = self.0.player_id_of_addr(player as usize)?;
        self.0.player(id)
    }
}

impl FillHost for GameFill<'_> {
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        terrain_in(self.0).mesh_z(x, y)
    }
    fn model_frames(&mut self, object: u64, index: u64) -> u64 {
        super::gfxops_direct::gobj_frame_count(&self.0.shared, object as P, index as usize) as u64
    }
    fn water_tile(&mut self, x: i32, y: i32) -> bool {
        terrain_in(self.0).is_water_tile(x as u32, y as u32)
    }
    fn valid_tile(&mut self, x: i32, y: i32) -> bool {
        terrain_in(self.0).is_valid_tile(x as u32, y as u32)
    }
    fn ground_z(&mut self, point: [f32; 3]) -> f32 {
        ground_z(self.0, point)
    }
    fn physical_scale(&mut self, unit: UnitId) -> f32 {
        self.complex_rec(unit).physical_model.scale
    }
    fn physical_frame(&mut self, unit: UnitId) -> u32 {
        self.complex_rec(unit).physical_model.frame as u32
    }
    fn tint(&mut self, unit: UnitId) -> EeGfxColor {
        let mc = self.complex_rec(unit).complex.mColor;
        color([mc.red, mc.green, mc.blue])
    }
    fn side_part(&mut self, unit: UnitId) -> bool {
        let g = self.complex_rec(unit);
        let (next, previous) = (g.complex.mNextPart, g.complex.mPreviousPart);
        previous.is_some()
            && match next {
                None => true,
                Some(nid) => self.0.units().get(nid).expect("live gate next").complex.mNextPart.is_none(),
            }
    }
    fn land_building(&mut self, class: u64) -> bool {
        ee_sim::world::ClassView::from_world_handle(self.0, class).is_some_and(|c| c.land_building())
    }
    fn ground_location(&mut self, class: u64, mut point: [f32; 3]) -> [f32; 3] {
        if let Some(cls) = self.0.unit_classes().by_handle(class) {
            let f = &cls.fields;
            ee_sim::units::uck_dispatch::project_ground(
                f.mCategory,
                f.mUnitType,
                f.mCruiseAltitude,
                &mut point,
                |x, y| self.mesh_z(x, y),
            );
        }
        point
    }
    fn group_contains(&mut self, player: u64, unit: UnitId) -> bool {
        let complex = self.complex_handle(unit);
        let Some(p) = self.player_rec(player) else { return false };
        let g = p.objects.mSelectedGroup.map_or(0, ee_sim::ids::GroupId::to_raw);
        self.0.groups().get_raw(g).is_some_and(|gr| gr.units.contains(&complex))
    }
    fn parts(&mut self, ru: &mut EeGfxListUnit, unit: UnitId) {
        let cx = &self.complex_rec(unit).complex;
        let Some(object) = Gobj::of(&self.0.shared.graphics, ru.head.source as usize) else { return };
        object.with_parts(|parts| {
            ru.turret_angles.resize(parts.turrets.len(), 0.0);
            ru.turret_models.resize(parts.turrets.len(), None);
            for (i, part) in parts.turrets.iter().enumerate() {
                ru.turret_angles[i] = cx.mTurretAngles[i];
                ru.turret_models[i] = part.mModel;
            }
        });
        let orbitals = cx.mOrbitals.len();
        ru.orbital_angles.resize(orbitals, 0.0);
        ru.orbital_models.resize(orbitals, None);
        for (i, o) in cx.mOrbitals.iter().enumerate() {
            ru.orbital_angles[i] = o.angle;
            ru.orbital_models[i] = o.model;
        }
        let wheels = cx.mWheels.len();
        ru.wheel_angles.resize(wheels, 0.0);
        ru.wheel_models.resize(wheels, None);
        for (i, w) in cx.mWheels.iter().enumerate() {
            ru.wheel_angles[i] = w.angle;
            ru.wheel_models[i] = w.model;
        }
    }
    fn stats_name(&mut self, unit: UnitId) -> Vec<u8> {
        let stats = ee_sim::ids::StatsHandle::opt_u64(self.unit_rec(unit).unit.mStats);
        // the held World's upgrade (no second World access from inside the fill)
        self.0.upgrade(stats).map_or_else(Vec::new, |u| u.name().bytes().to_vec())
    }
    fn select(&mut self, out: &EeGfxListUnit) {
        super::ro_lists::select_unit(std::ptr::from_ref(out) as usize);
    }
    fn point_at(&mut self, out: &EeGfxListUnit) {
        super::ro_lists::set_selected_unit(std::ptr::from_ref(out) as usize);
    }
    fn label(&mut self, _out: &EeGfxListUnit, player: u64) {
        let Some(p) = self.player_rec(player) else { return };
        let bytes = if !p.is_human() && !p.civilization.mUnchanged {
            p.civilization.mName.bytes_vec()
        } else {
            p.names.mName.bytes_vec()
        };
        self.1 = Some(bytes);
    }
    fn morale(&mut self, unit: UnitId) -> Option<u32> {
        let list = &self.complex_rec(unit).complex.mAffectingAreaEffects;
        let records = &self.0.area_effects;
        list.items().iter().find_map(|&effect| {
            let snapshot = records.snapshot(effect.raw());
            RO_AE_MORALE.contains(&i64::from(snapshot.template.mKind)).then(|| snapshot.strength_in(self.0))
        })
    }
    fn scaffolding(&mut self, player: i32, class: u64) -> u64 {
        let Some(cls) = self.0.unit_classes().by_handle(class) else { return 0 };
        let Some(scaffolding) = cls.links.mScaffoldingClass else { return 0 };
        let Some(pid) = ee_sim::ids::PlayerId::from_index(player as usize) else { return 0 };
        let Some(p) = self.0.player(pid) else { return 0 };
        let upgrade = p.objects.upgrades.get(usize::from(scaffolding.raw())).copied().unwrap_or(0) as P;
        self.0.upgrade(upgrade as u64).map_or(0, |u| u.links.mModel.raw() as u64)
    }
    fn unit(&mut self, world: &ee_sim::World, id: i32) -> Option<u64> {
        u32::try_from(id)
            .ok()
            .and_then(|raw| world.units().id_by_saved(ee_sim::ids::SavedUnitId::new(raw)))
            .and_then(|uid| world.units().handle_of(uid))
            .filter(|&handle| handle != 0)
    }
    fn waypoint(&mut self, world: &ee_sim::World, carrier: u64, x: i32, y: i32) -> Option<[f32; 3]> {
        let uid = world.units().id_of_handle(carrier)?;
        ee_sim::units::waypoints::waypoint_at_tile_in(world, uid, x, y).map(|waypoint| waypoint.location)
    }
}

/// `theMap->GetGroundPoint(point)`'s z.
fn ground_z(sim_world: &ee_sim::World, point: [f32; 3]) -> f32 {
    let p = Ge3DPoint::new(point[0], point[1], point[2]);
    super::map::ground_point(super::map::map_in(sim_world), &p, sim_world).z
}

/// The fill's frame (EEFillFrame): the frame state and the render globals.
fn fill_frame(
    sim_world: &ee_sim::World,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    info: &FrameInfo,
) -> EeGfxFillFrame {
    let picked = with_pools(|p| p.picked.clone());
    let sea_level = with_env(|e| e.env.sea_level);
    EeGfxFillFrame {
        yaw: info.yaw,
        free_camera: camera.free(),
        sway_clock: SWAY_CLOCK.load(Relaxed),
        player: crate::gamecpp::map::local_player(sim_world) as u64,
        map: crate::gamecpp::records::world_rts(&sim_world.shared).mMap as u64,
        picked,
        world_player: crate::gamecpp::records::player_at(&sim_world.shared, 0) as u64,
        pointed: info.picked_unit as u64,
        music_follows_battle: music_follows_battle(),
        // the original's debug display of every unit's collision sphere: nothing ever turns it on
        collision_spheres: false,
        sea_level,
        space_turret_height: SPACE_TURRET_HEIGHT,
        space_station_height: SPACE_STATION_HEIGHT,
    }
}

/// A unit's opacity this frame and whether it is drawn translucent (EERenderObject::GetUnitOpacity, the C++'s).
fn unit_opacity(
    owner: &crate::sim_world::WorldCell,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    candidate: &DrawnUnit,
    sim_world: &ee_sim::World,
) -> ee_render::gfx::fill::UnitOpacity {
    let show_hidden = with_env(|e| e.env.show_hidden_units);
    super::ro_units::unit_opacity(owner, camera, candidate.id, candidate.scale, show_hidden, sim_world)
}

/// Fill one live entry. Ambient counting and the primary model load precede
/// the world read for both pools. Each pool has its own drawing and picker order.
fn fill_live(
    owner: &crate::sim_world::WorldCell,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    candidate: &DrawnUnit,
    info: &mut FrameInfo,
    sim_world: &ee_sim::World,
) {
    enum Filled {
        Tree { selected: bool, transformation: GeTransformation },
        Unit { fighting: f32, circle_draw: Option<(GeTransformation, P)>, is_foundation: bool },
    }
    let unit = candidate.unit;
    let complex = candidate.complex;
    let (pool_index, out, layer) = if candidate.tree {
        let index = object_count();
        let out = object_at(index as usize) as P;
        let seen = unit_opacity(owner, camera, candidate, sim_world);
        with_pools(|p| p.objects[index as usize].opacity = seen.opacity);
        (index, out, Layer::drawn(seen.translucent))
    } else {
        let index = unit_count();
        let out = unit_at(index as usize) as P;
        let seen = unit_opacity(owner, camera, candidate, sim_world);
        with_pools(|p| p.units[index as usize].head.opacity = seen.opacity);
        (index, out, Layer::drawn(seen.translucent))
    };
    if info.ambient {
        if candidate.tree || complex == 0 {
            super::ambient_io::game_count_tree(owner, unit, sim_world);
        } else {
            super::ambient_io::game_count_unit(complex, sim_world);
        }
    }
    let source = crate::gamecpp::gameops_direct::unit_model_in(unit, sim_world);
    let Some(graphic) = Gobj::of(&owner.shared().graphics, source) else { return };
    if candidate.tree {
        with_pools(|p| p.objects[pool_index as usize].object = source as u64);
    } else {
        with_pools(|p| p.units[pool_index as usize].head.source = source as u64);
    }
    super::media_load(source, true);
    let frame = fill_frame(sim_world, camera, info);
    let filled = read_unit_in(
        UnitKey::Id(candidate.id),
        |sim_world, record| {
            let view = ee_sim::world::UnitView::from_world_id(sim_world, candidate.id)?;
            if candidate.tree {
                let mut transformation = GeTransformation::default();
                let selected = with_pools(|p| {
                    fill_object_fields(
                        sim_world,
                        view,
                        &mut p.objects[pool_index as usize],
                        &frame,
                        &mut transformation,
                        &mut GameFill(sim_world, None),
                    )
                });
                return Some(Filled::Tree { selected, transformation });
            }
            let cls = view.class_in(sim_world).expect("a unit's class");
            let mut host = GameFill(sim_world, None);
            let r = with_pools(|p| {
                let list_u = &mut p.units[pool_index as usize];
                list_u.inner_collision_sphere = cls.inner_collision_sphere();
                list_u.class_scale = cls.unit_class().fields.mScale;
                list_u.air = cls.domains() & 1 != 0;
                fill_unit_fields(sim_world, view, list_u, &frame, &mut host)
            });
            if let Some(bytes) = host.1 {
                super::ro_lists::set_label(out, &bytes);
            }
            // A normal complex unit is its own physical model. Keep the
            // original draw target for circles even if a callback changed links.
            let circle_draw = r.circle.then(|| {
                let owner = if complex == unit {
                    record
                } else {
                    sim_world.units().get_by_handle(complex as u64).expect("complex unit")
                };
                (owner.physical_model.location, ee_sim::ids::StatsHandle::opt_raw(record.unit.mStats))
            });
            let is_foundation = complex != 0
                && record.unit.mComplexUnit.is_some_and(|id| {
                    if id == candidate.id {
                        record.complex.mIsFoundation
                    } else {
                        sim_world.units().get(id).is_some_and(|u| u.complex.mIsFoundation)
                    }
                });

            Some(Filled::Unit { fighting: r.fighting, circle_draw, is_foundation })
        },
        sim_world,
    )
    .expect("a live render candidate");
    match filled {
        Filled::Tree { selected, transformation } => {
            if selected {
                super::ro_lists::select_object(out);
            }
            let (index, opacity) = with_pools(|p| {
                let head = &p.objects[pool_index as usize];
                (head.model_index, head.opacity)
            });
            insert(RenderMap::Objects(layer), graphic.texture(index as usize), out);
            picker_add(owner, camera, unit, &transformation, opacity, sim_world);
            insert(RenderMap::Objects(Layer::Shadow), graphic.shadow_texture(), out);
            set_object_count(pool_index + 1);
        }
        Filled::Unit { fighting, circle_draw, is_foundation } => {
            info.fighting += fighting;
            if let Some((location, stats)) = circle_draw {
                draw_ground_circle(
                    sim_world,
                    &location,
                    sim_world.upgrade(stats as u64).expect("unit stats").fields.mRange,
                );
            }
            let head = with_pools(|p| p.units[pool_index as usize].head);
            let (source2, opacity, animation, transformation) =
                (head.source2 as P, head.opacity, head.animation, head.transformation);
            if source2 != 0 {
                super::media_load(source2, true);
            }
            picker_add(owner, camera, unit, &transformation, opacity, sim_world);
            insert(RenderMap::Units(layer), graphic.texture(animation as usize), out);
            if complex != 0 && !is_foundation {
                insert(RenderMap::Units(Layer::Shadow), graphic.shadow_texture(), out);
            }
            set_unit_count(pool_index + 1);
        }
    }
}

/// GetTileHasTree: whether any unit on a tile is a map object (its class has mIsTree).
fn tile_has_tree(tile: P, sim_world: &ee_sim::World) -> bool {
    super::map::tile_units(tile, sim_world)
        .any(|unit| super::records::try_with_unit_class_in(unit, |c| c.fields.mIsTree, sim_world).unwrap_or(false))
}

/// EERenderObject::FillDoppelgangerObject: a render object for a remembered map object on a tile the current player
/// cannot see, when the pool has room and the model is in the view.
#[allow(clippy::too_many_arguments)]
fn fill_doppelganger_object(
    owner: &crate::sim_world::WorldCell,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    image: &dop::Image,
    out: P,
    x: i32,
    y: i32,
    info: &FrameInfo,
    sim_world: &ee_sim::World,
) {
    let unit = image.object.base.mUnit.raw();
    let class = image.class.expect("live image class");
    let scale = class.scale;
    let id = super::unit_id(unit, sim_world) as i32;
    let size = class.tile_size;
    let place = capture::object_place(id, size, x as i32, y as i32);
    let z = terrain_in(sim_world).mesh_z(place.0, place.1);
    let t = placed(info.yaw, place.0, place.1, z);
    let Some(graphic) = Gobj::of(&owner.shared().graphics, image.model) else { return };
    let model = graphic.model(image.animation() as usize);
    if object_count() >= RO_OBJECT_POOL || !model_in_view(owner, model, &t, scale) {
        return;
    }
    let maximum = image.maximum.expect("live image upgrade");
    let hit_points = image.object.hit_points();
    let object = image.model;
    with_pools(|p| {
        let head = &mut p.objects[p.object_count as usize];
        head.location = [place.0, place.1, z];
        head.model_scale = scale;
        head.health = hit_points as f32 / maximum as f32;
        head.is_fogged = true;
        head.opacity = 1.0;
        head.model_scale = capture::object_scale(super::unit_id(unit, sim_world) as i32) * scale;
        head.object = object as u64;
    });
    super::media_load(object, true);
    let shadowed = !tile_has_tree(
        crate::gamecpp::map::map_tile(crate::gamecpp::map::map_in(sim_world), x as i64 - 1, y as i64 - 1, sim_world),
        sim_world,
    ) || !tile_has_tree(
        crate::gamecpp::map::map_tile(crate::gamecpp::map::map_in(sim_world), x as i64 + 1, y as i64 + 1, sim_world),
        sim_world,
    );
    let (shadow_scale, f1c) = if shadowed { (class.shadow, class.ff4) } else { (0.0, 0.0) };
    let index = image.animation() as u32;
    let frame = image.frame();
    let frames = super::gfxops_direct::gobj_frame_count(&owner.shared(), object, index as usize);
    with_pools(|p| {
        let head = &mut p.objects[p.object_count as usize];
        head.scale = shadow_scale;
        head.f1c = f1c;
        head.model_index = index;
        head.current_frame = frame;
        head.next_frame = frame;
        if frame.wrapping_add(1) < frames {
            head.current_frame = frame.wrapping_add(1);
            head.fraction = capture::sway_fraction(SWAY_CLOCK.load(Relaxed), super::unit_id(unit, sim_world) as i32);
        } else {
            head.fraction = 0.0;
        }
    });
    if info.ambient {
        super::ambient_io::game_count_tree(owner, unit, sim_world);
    }
    insert(RenderMap::Objects(Layer::Solid), graphic.texture(0), out);
    picker_add(owner, camera, unit, &t, 1.0, sim_world);
    insert(RenderMap::Objects(Layer::Shadow), graphic.shadow_texture(), out);
    set_object_count(object_count() + 1);
}

/// EERenderObject::FillDoppelgangerUnit: a render unit for a remembered unit on a tile the current player cannot
/// see, when the pool has room and the model is in the view: the remembered location (or the tile's centre on the
/// ground), the class's orientation flag and the model; the render unit's fields, the ground height (0 over water) and
/// the build progress scale.
#[allow(clippy::too_many_arguments)]
fn fill_doppelganger_unit(
    owner: &crate::sim_world::WorldCell,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    image: &dop::Image,
    out: P,
    layer: Layer,
    x: i32,
    y: i32,
    info: &FrameInfo,
    sim_world: &ee_sim::World,
) {
    let unit = image.object.base.mUnit.raw();
    let class = image.class.expect("live image class");
    let scale = image.object.complex_fields().map_or(class.scale, |c| c.mScale);
    let mut t;
    if let Some(c) = image.object.complex_fields() {
        t = c.mTransformation;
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
    if class.faces_camera {
        t.set_orientation(RotationOrder::Ypr, info.yaw, 0.0, 0.0);
    }
    let Some(graphic) = Gobj::of(&owner.shared().graphics, image.model) else { return };
    let model = graphic.model(image.animation() as usize);
    if unit_count() >= RO_UNIT_POOL || !model_in_view(owner, model, &t, scale) {
        return;
    }
    let foundation = image.object.complex_fields().is_some_and(|c| c.mIsFoundation);
    let shadow_scale = if !foundation { class.shadow } else { 0.0 };
    let ff4 = class.ff4;
    with_pools(|p| {
        let u = &mut p.units[p.unit_count as usize];
        u.head.info = class.handle as u64;
        u.head.category = class.category as i32;
        u.head.unit_class_index = class.kind;
        u.head.l118 = class.family as i32;
        u.head.shadow_scale = shadow_scale;
        u.head.ff4 = ff4;
        u.inner_collision_sphere = class.collision;
        u.class_scale = class.scale;
        u.air = class.air;
        u.set_name(&[]);
    });
    let player_color = player_color(image.owner, sim_world);
    let source = image.model;
    with_pools(|p| {
        let head = &mut p.units[p.unit_count as usize].head;
        head.source2 = 0;
        head.player_color = player_color;
        head.area_effect_strength = 0;
        head.scale = scale;
        head.opacity = 1.0;
        head.is_tinted = false;
        head.has_sub_model_offset = false;
        head.grid_size = class.tile_size;
        head.is_fogged = true;
        head.source = source as u64;
    });
    if !image.object.is_built() && image.object.hit_points() > 1 {
        let player_id = with_pools(|p| p.units[p.unit_count as usize].head.player_id);
        let source2 = scaffolding_model(owner, class.handle, player_id as usize, sim_world);
        with_pools(|p| p.units[p.unit_count as usize].head.source2 = source2 as u64);
        if source2 != 0 {
            super::media_load(source2, true);
        }
    }
    super::media_load(source, true);
    let water = terrain_in(sim_world).is_water_tile(um::floor(t.x()) as u32, um::floor(t.y()) as u32);
    let ground = if water && t.z() >= 0.0 { 0.0 } else { ground_z(sim_world, [t.x(), t.y(), t.z()]) };
    if !image.object.is_built() && image.object.hit_points() != 1 {
        let maximum = image.maximum.expect("live image upgrade");
        let hit_points = image.object.hit_points();
        t.scale(1.0, 1.0, hit_points as f32 / maximum as f32);
    }
    let frame = image.frame();
    let animation = image.animation();
    with_pools(|p| {
        let head = &mut p.units[p.unit_count as usize].head;
        head.transformation = t;
        head.ground_z = ground;
        head.current_frame = frame;
        head.next_frame = frame;
        head.fraction = 0.0;
        head.animation = animation;
        head.command_type = 0;
    });
    picker_add(owner, camera, unit, &t, 1.0, sim_world);
    insert(RenderMap::Units(layer), graphic.texture(0), out);
    insert(RenderMap::Units(Layer::Shadow), graphic.shadow_texture(), out);
    set_unit_count(unit_count() + 1);
}

/// EERenderObject::FillGhostRecords: a render record for every ghost unit, when the ghost units changed.
fn fill_ghost_records(
    _owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &ee_sim::World,
) {
    let mut record = EeGfxListGhost::default();
    let _guard = session.ghost_units.section.lock();
    let mut cursor = None;
    while let Some(obj) = {
        let world = sim_world;
        cursor.get_or_insert_with(|| session.ghost_units.draw_cursor(world)).next_in(world)
    } {
        let g = &obj.fields;
        let class = obj.class.handle as P;
        let upgrade = obj.upgrade as P;
        let source = sim_world.upgrade(upgrade as u64).expect("ghost stats").links.mModel.raw();
        record.unit.head.source = source as u64;
        super::media_load(source, true);
        let player_color = player_color(g.mPlayer.raw(), sim_world);
        let mut t = obj.transformation;
        t.m[2][3] += 0.001;
        let unit_type =
            sim_world.unit_classes().by_handle(class as u64).expect("ghost class").fields.mUnitType as i32 as i64;
        if unit_type == RO_TYPE_SPACE_TURRET {
            t.m[2][3] += SPACE_TURRET_HEIGHT;
        } else if unit_type == RO_TYPE_ORBITAL_STATION {
            t.m[2][3] += SPACE_STATION_HEIGHT;
        }
        let frame = (g.mFrame as i64) as u32;
        record.unit.head.fraction = 0.0;
        record.unit.head.current_frame = frame;
        record.unit.head.next_frame = frame;
        record.unit.head.animation = (g.mAnimation as i64) as i32;
        record.unit.head.source2 = 0;
        record.unit.head.is_fogged = false;
        record.unit.head.scale = sim_world.upgrade(upgrade as u64).expect("ghost stats").fields.mScale;
        record.unit.head.can_place = (g.mCanPlace as i64) != 0;
        let uc = &sim_world.unit_classes().by_handle(class as u64).expect("ghost class").fields;
        record.unit.head.grid_size = (uc.mTileSize as i64) as i32;
        record.unit.head.player_color = player_color;
        record.unit.head.info = class as u64;
        record.unit.head.category = (uc.mCategory as i64) as i32;
        record.unit.head.is_tinted = false;
        record.unit.head.has_sub_model_offset = false;
        record.unit.head.transformation = t;
        record.unit.inner_collision_sphere = uc.mInnerCollisionSphere;
        record.unit.class_scale = uc.mScale;
        record.unit.air = (uc.mDomains & 1) != 0;
        record.land_building = uc.mIsLandBuildingClass;
        (record.tile_x, record.tile_y) = (g.mTileX, g.mTileY);
        for (x, row) in g.mFootprint.iter().enumerate() {
            for (y, &cell) in row.iter().enumerate() {
                record.cells[x][y] = cell as u8;
                record.heights[x][y] = g.mHeights[x * 12 + y];
            }
        }
        with_pools(|p| p.ghosts.push(record.clone()));
    }
}

/// A candidate owns the small model snapshot needed by the viewport. Neither
/// the renderer nor the picker's callbacks need a borrowed simulation unit.
struct DrawnAsk<'a> {
    owner: &'a crate::sim_world::WorldCell,
    unit: P,
    scale: f32,
    drawn: &'a mut BTreeSet<P>,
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
                let viewport = super::rast::game_viewport();
                ee_sim::geom::visibility::volumes_visible(
                    &placed.location,
                    placed.scale,
                    volumes,
                    &viewport,
                    orthographic(),
                )
            }
            None => placed_visible(self.owner, placed),
        }
    }

    fn model_in_view(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
        let z = terrain_in(sim_world).mesh_z(x, y);
        let t = placed(camera_yaw(), x, y, z);
        let model = ee_render::gfx::effect_reads::Gobj::of(
            &self.owner.shared().graphics,
            crate::gamecpp::gameops_direct::unit_model_in(self.unit, sim_world),
        )
        .and_then(|g| g.model(0));
        model_in_view(self.owner, model, &t, self.scale)
    }
}

/// Follow each link only after the previous part's visibility and fill calls.
#[derive(Clone, Copy)]
enum Part {
    Outer(P),
    After(UnitId),
}

impl Part {
    fn anchor(self) -> UnitKey {
        match self {
            Self::Outer(unit) => UnitKey::Handle(unit),
            Self::After(id) => UnitKey::Id(id),
        }
    }

    fn resolve<'a>(
        self,
        world: &'a ee_sim::World,
        anchor: &ee_sim::world::unit::Unit,
    ) -> Option<ee_sim::world::UnitView<'a>> {
        let units = world.units();
        let cx = anchor.unit.mComplexUnit;
        let id = match self {
            Self::Outer(_) => match cx {
                Some(complex) => super::records::outer_carrier(units, complex),
                None => units.id_of_handle(anchor.as_handle())?,
            },
            Self::After(_) => units.get(cx?)?.complex.mNextPart?,
        };
        ee_sim::world::UnitView::from_world_id(world, id)
    }
}

struct DrawnUnit {
    id: UnitId,
    unit: P,
    scale: f32,
    tree: bool,
    complex: P,
    visible: bool,
}

/// Resolve the next part, its draw facts and its physical model together.
/// A unit whose footprint spans several tiles counts once (`drawn`).
fn drawn_unit(
    owner: &crate::sim_world::WorldCell,
    part: Part,
    tile: P,
    drawn: &mut BTreeSet<P>,
    player: P,
    free_camera: bool,
    sim_world: &ee_sim::World,
) -> Option<DrawnUnit> {
    let (units, objects) = (unit_count(), object_count());
    let (id, unit, facts, complex, physical) = read_unit_in(
        part.anchor(),
        |w, anchor| {
            let u = part.resolve(w, anchor)?;
            let t = ee_sim::world::TileView::from_world_handle(w, tile as u64).expect("a tile");
            let p = ee_sim::world::PlayerView::from_world_handle(w, player as u64).expect("a player");
            let facts = ee_render::gfx::fill::unit_drawn_facts(w, u, t, p, free_camera, units, objects);
            let complex = u.complex_unit_handle_in(w) as P;
            let physical = u.unit_fields().mComplexUnit.and_then(|id| w.units().get(id)).map(|c| {
                let pm = &c.physical_model;
                let placed = ee_render::model_cache::PlacedModel {
                    location: pm.location,
                    model: pm.model,
                    scale: pm.scale,
                    frame: pm.frame,
                };
                (placed, pm.built_volumes)
            });
            Some((u.unit_id()?, u.handle() as P, facts, complex, physical))
        },
        sim_world,
    )?;
    let mut ask = DrawnAsk { owner, unit, drawn, scale: facts.scale, physical };
    let visible =
        ee_render::gfx::walk::unit_drawn(&facts, &mut ask, sim_world) && !super::picker::contains(facts.id as u32);
    Some(DrawnUnit { id, unit, scale: facts.scale, tree: facts.is_tree, complex, visible })
}

/// EERenderObject::FillRenderLists: the frame's render lists: the pools reset, the units picked, the visible tiles
/// walked (units, map objects, remembered ones), the ghost units, then the music intensity and the ambient sounds.
pub fn fill_render_lists(
    g: &mut ee_render::renderer::system::System,
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let mut drawn: BTreeSet<P> = BTreeSet::new();
    let mut doppelgangers: BTreeSet<ee_sim::ids::DoppelgangerId> = BTreeSet::new();
    let player = crate::gamecpp::map::local_player(sim_world);
    let mut info = FrameInfo { picked_unit: 0, yaw: 0.0, fighting: 0.0, frame: 0, ambient: false };
    let mut count = 0.0f32;
    let time = now();
    if super::globals::get!(gB529068) {
        return;
    }
    {
        let mut sway = capture::SwayClock { clock: SWAY_CLOCK.load(Relaxed), last: SWAY_LAST.load(Relaxed) };
        sway.tick(time as u32);
        SWAY_CLOCK.store(sway.clock, Relaxed);
        SWAY_LAST.store(sway.last, Relaxed);
    }
    let camera = &session.camera;
    terrain_setup(g, owner, camera, sim_world);
    unload_render_objects();
    unload_render_units();
    with_pools(|p| p.lines.clear());
    clear_lists();
    unload_ghost_records();
    with_pools(|p| p.label_unit = 0);
    let free_camera = camera.free();
    // the units in a drawn selection box (the main game's, else the editor's or its trigger tab's)
    let pick = |rectangle: &ee_base::math::types::GeRectangle, player: P, sim_world: &mut ee_sim::World| {
        let scope = if player == 0 {
            super::picker::PickScope::Pickable
        } else {
            super::picker::PickScope::Owned(Some(player as u64))
        };
        let ids = super::picker::pick_ids(rectangle, scope, 0, sim_world);
        with_pools(|p| p.picked = ids);
    };
    if !free_camera {
        if let Some(rect) = crate::iced_ui::hud_model::world_selection().outline() {
            pick(&rect, player, sim_world);
        } else {
            with_pools(|p| p.picked.clear());
        }
    } else {
        #[cfg(not(test))]
        let editor = crate::editor::editor_form_ffi::editor_selection_box();
        #[cfg(test)]
        let editor = None::<ee_base::math::types::GeRectangle>;
        if let Some(rect) = editor {
            pick(&rect, 0, sim_world);
        } else {
            with_pools(|p| p.picked.clear());
        }
    }
    info.fighting = 0.0;
    if !free_camera {
        info.ambient = super::ambient_io::game_count_frame();
    } else {
        info.ambient = false;
    }
    let direction = camera_direction(sim_world);
    info.yaw = um::um_arctan2(-direction.x, direction.y) - RO_YAW_OFFSET;
    {
        let ticks =
            if super::globals::get!(gB529065) { None } else { Some(owner.physics().worker().rts.mTicksRun.get()) };
        let mut counter = FRAME_COUNTER.lock().unwrap();
        *counter = ticks.unwrap_or(*counter).wrapping_add(1);
        info.frame = *counter;
    }
    // port (R5a.3): no reference: the unit is only compared and read while the world's lock is held
    info.picked_unit = if !free_camera {
        let at = pointer_position();
        super::picker::pick_default_at(owner, [at.x, at.y], 1, false, sim_world)
    } else {
        0
    };
    if info.picked_unit != 0 && super::records::with_unit_in(info.picked_unit, |u| u.unit.mHitPoints, sim_world) <= 0 {
        info.picked_unit = 0;
    }
    let picker_guard = super::picker::lock_default();
    crate::gamecpp::sim_calls::picker_reset(owner);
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
                while let Some(candidate) = drawn_unit(owner, part, tile, &mut drawn, player, free_camera, sim_world) {
                    part = Part::After(candidate.id);
                    if candidate.visible {
                        if !candidate.tree && candidate.complex != 0 {
                            count += 1.0;
                        }
                        fill_live(owner, camera, &candidate, &mut info, sim_world);
                    }
                }
            }
            if !sight.seen(tile, sim_world) && !free_camera {
                for d in super::map::tile_doppelgangers(tile, sim_world) {
                    let image = dop::image(sim_world, d);
                    if image.object.base.mPlayer.raw() != player || (image.live_foundation && image.owner != player) {
                        continue;
                    }
                    let class = image.class.expect("live remembered unit");
                    let (large, tree, obstacle) = (class.tile_size > 1, class.tree, class.obstacle);
                    if large && !doppelgangers.insert(d) {
                        continue;
                    }
                    if !tree {
                        let out = unit_at(unit_count() as usize) as P;
                        fill_doppelganger_unit(
                            owner,
                            camera,
                            &image,
                            out,
                            Layer::drawn(obstacle),
                            x,
                            y,
                            &info,
                            sim_world,
                        );
                    } else {
                        let out = object_at(object_count() as usize) as P;
                        fill_doppelganger_object(owner, camera, &image, out, x, y, &info, sim_world);
                    }
                }
            }
        }
    }
    drop(picker_guard);
    fill_ghost_records(owner, session, sim_world);
    // port (R5a.3): what EEROUnits::DrawUnitModel read from the live unit after the lock was released, read here
    // with the same lookup (a pure one: the player's id table); the doppelgangers' render units keep the id their pool
    // slot had, as before
    for i in 0..unit_count() {
        let (class_index, id) = {
            let head = with_pools(|p| p.units[i as usize].head);
            (head.unit_class_index, head.unit_id)
        };
        let second = class_index == RO_TYPE_ROBOTIC_FARM && {
            let live = super::map::world_unit(id as i64, sim_world);
            live == 0 || super::records::with_unit_in(live, |u| u.unit.mHitPoints == 1, sim_world)
        };
        with_pools(|p| p.units[i as usize].head.second_full_opacity = second);
    }
    // RFIL (TEST ONLY)
    super::ro_views::rc_fill(owner, camera, &info, SWAY_CLOCK.load(Relaxed), count, sim_world);
    super::globals::set!(gB529068, true);
    let music_due = {
        let last = *MUSIC_LAST.lock().unwrap();
        music_follows_battle() && time.wrapping_sub(last) >= RO_MUSIC_PERIOD
    };
    if music_due {
        *MUSIC_LAST.lock().unwrap() = time;
        let current = super::music_io::current_intensity();
        super::music_io::request_intensity(ee_render::gfx::walk::music_intensity(current, info.fighting, count));
    }
    if info.ambient {
        super::ambient_io::game_update(sim_world);
    }
}

/// EERenderObject::DrawGroundCircle in mode 2, its only call's (the priest tower's range): a 50-segment ground circle
/// of a radius around a location queued as a 3D line with the area-effect texture.
fn draw_ground_circle(sim_world: &ee_sim::World, location: &GeTransformation, radius: f32) {
    let texture = super::ro_views::area_effect_texture();
    // the 50 points on the ground and the first again, the strip's width: ee_gfx capture.rs
    let ground = ee_render::gfx::effect_common::EeGfxParticleGround::Terrain(terrain_in(sim_world));
    let (points, width) = ee_render::gfx::ffi_scene::ground_circle(&ground, location.x(), location.y(), radius);
    with_pools(|p| {
        p.lines.push(EeGfxListLine {
            points: points.iter().map(|p| [p.x, p.y, p.z, width]).collect(),
            texture,
            width: super::globals::get!(gU4E9330),
        });
    });
}

/// RFIL's world key (TEST ONLY; EERenderCapture.cpp's WorldKey): the fill's world as far as two runs can differ in it,
/// FNV-1a over the current player and its viewed units, every tile of the visible rows (its sight and remembered
/// units) and every unit on them (its id, hit points, resource, and a complex unit's location, frame, animation,
/// command, build state and selection).
pub(super) fn world_key(owner: &crate::sim_world::WorldCell, world: &ee_sim::World, player: u64, group: u64) -> u64 {
    let mut key = Fnv::new();
    let player = world.player_by_handle(player).expect("published RFIL player");
    let selected = world.groups().get_raw(group).map_or(&[][..], |g| g.units.as_slice());
    let id = |handle: usize| {
        if handle == 0 {
            0
        } else {
            world.units().get_by_handle(handle as u64).expect("live viewed unit").rts.mUnitID
        }
    };
    key.add(player.raw_id());
    key.add(id(player.objects.mViewedUnit.raw()));
    key.add(id(player.objects.mSelectedViewedUnit.raw()));
    let header = ee_sim::world::WorldView::from_world(world).expect("RFIL header");
    let map = world.map_by_handle(header.rts().get().mMap as u64).expect("published RFIL map");
    let terrain = owner.terrain_views.read(header.rts().get().mMap as usize);
    for &[y, first, last] in terrain.visible_rows() {
        for x in first..=last {
            let tile = map.tile(i64::from(x as u32), i64::from(y as u32));
            key.add(x as u32);
            key.add(y as u32);
            let visibility = tile.map_or(0, |tile| tile.visibility(player.raw_id() as usize));
            let visible = player.rts.mSeesAll || visibility > 0;
            let seen = player.rts.mSeesAll || visibility > 1;
            key.add(visible as u32 | (seen as u32) << 1);
            key.add(tile.map_or(0, |tile| tile.doppelgangers().len() as u32));
            let Some(tile) = tile else { continue };
            for &handle in tile.units() {
                let Some(unit) = world.units().get_by_handle(handle) else { continue };
                key.add(unit.rts.mUnitID);
                key.add(unit.unit.mHitPoints as u32);
                key.add(unit.unit.mResourceAmount as u32);
                let Some(cx) = unit.unit.mComplexUnit.and_then(|id| world.units().get(id)) else { continue };
                for row in cx.physical_model.location.m {
                    for v in row {
                        key.bytes(&v.to_le_bytes());
                    }
                }
                key.add(cx.physical_model.frame);
                key.add(cx.complex.mNextFrame as u32);
                key.bytes(&cx.complex.mAnimationFraction.to_le_bytes());
                key.add(cx.complex.mAnimation);
                key.add(ee_sim::units::script::command_kind(world, cx.complex.mCommand));
                let member = selected.contains(&cx.as_handle());
                key.add(cx.complex.mIsBuilt as u32 | (member as u32) << 1);
            }
        }
    }
    key.0
}

/// FNV-1a, 64 bits (RFIL's world key).
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(14695981039346656037)
    }
    fn bytes(&mut self, data: &[u8]) {
        for b in data {
            self.0 ^= *b as u64;
            self.0 = self.0.wrapping_mul(1099511628211);
        }
    }
    fn add(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }
}

// the member functions' forwarders (EERenderObject.cpp)

/// EERenderObject::FillUnit et al. are FillRenderLists' own; the scene's pieces the C++ still names.
pub fn light_fade(down: bool, frames: u32) {
    with_env(|e| scene::start_fade(&mut e.fade, down, frames))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn multipart_walk_starts_at_the_carrier_and_checks_each_link_generation() {
        use ee_sim::world::unit::Unit;
        let mut world = ee_sim::World::new();
        let units = world.units_mut();
        let (carrier, _) = units.insert(Box::new(Unit::new(true)), false);
        let (part, p) = units.insert(Box::new(Unit::new(true)), false);
        let cx = units.get_mut(carrier).unwrap();
        cx.unit.mComplexUnit = Some(carrier);
        cx.complex.mNextPart = Some(part);
        let tail = units.get_mut(part).unwrap();
        tail.unit.mComplexUnit = Some(part);
        tail.complex.mPreviousPart = Some(carrier);
        let resolve = |world: &ee_sim::World, step: Part| step.resolve(world, step.anchor().resolve(world)?)?.unit_id();
        assert_eq!(resolve(&world, Part::Outer(p as P)), Some(carrier));
        assert_eq!(resolve(&world, Part::After(carrier)), Some(part));
        assert_eq!(resolve(&world, Part::After(part)), None);
        world.units_mut().remove(part).unwrap();
        let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        assert_ne!(replacement, part);
        assert_eq!(resolve(&world, Part::After(carrier)), None);
        assert_eq!(resolve(&world, Part::After(part)), None);
        let (simple, handle) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        assert_eq!(resolve(&world, Part::Outer(handle as P)), Some(simple));
        assert_eq!(resolve(&world, Part::After(simple)), None);
    }

    #[test]
    fn resetting_scene_restarts_lighting_but_preserves_the_bar_clear_flag() {
        let mut state = SceneEnvironment::default();
        assert_eq!(state.ambient, RO_WHITE);
        assert_eq!(state.fog, RO_WHITE);
        scene::start_fade(&mut state.fade, true, 4);
        scene::step(&mut state.fade, 2.0, 1.0);
        assert_eq!(state.fade.light_fade, 0.5);
        state.fade.bars_cleared = true;
        state.reset_scene();
        assert!(state.fade.bars_cleared);
        assert_eq!(state.fade.light_fade, 1.0);
        assert_eq!(state.ambient, [0.663, 0.784, 1.0]);
        assert_eq!(state.env.time_of_day, -100.0);
    }

    #[test]
    fn the_environment_mirrors_the_render_environment() {
        // ee/EERenderLists.h's offsets (the 32-bit long of the Windows build; LP64 moves the tail by four)
        assert_eq!(offset_of!(RenderEnv, terrain_ambient_color), 0x0c);
        assert_eq!(offset_of!(RenderEnv, color54), 0x54);
        assert_eq!(offset_of!(RenderEnv, unit_ambient_intensity), 0x60);
        assert_eq!(offset_of!(RenderEnv, camera_yaw), 0x84);
        assert_eq!(offset_of!(RenderEnv, show_hidden_units), 0x88);
        assert_eq!(offset_of!(RenderEnv, time_of_day_changed), 0x89 + size_of::<i32>());
    }

    #[test]
    fn the_frame_info_mirrors_the_cpp() {
        assert_eq!(offset_of!(FrameInfo, yaw), size_of::<usize>());
        assert_eq!(offset_of!(FrameInfo, frame), size_of::<usize>() + 8);
        assert_eq!(offset_of!(FrameInfo, ambient), size_of::<usize>() + 8 + size_of::<u32>());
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
    fn pooled_render_units_are_a_strided_array() {
        // the fills file the pool's render unit (`unit_at`) itself in the maps (units_lists.rs indexes them by the
        // unit's stride)
        let (first, unit) = (unit_at(0), unit_at(3));
        assert_eq!(unit as usize - first as usize, 3 * size_of::<EeGfxListUnit>());
    }

    #[test]
    fn the_world_key_is_fnv_1a() {
        let mut k = Fnv::new();
        k.bytes(b"a");
        assert_eq!(k.0, 0xaf63dc4c8601ec8c);
        let mut k = Fnv::new();
        k.add(1);
        let mut j = Fnv::new();
        j.bytes(&[1, 0, 0, 0]);
        assert_eq!(k.0, j.0);
    }

    #[test]
    fn the_cliff_textures_are_the_original_thirteen() {
        assert_eq!(RO_CLIFF_TEXTURES.len(), 13);
        assert_eq!(RO_CLIFF_TEXTURES[0].to_bytes(), b"textures\\spacecliff_1");
        assert_eq!(RO_CLIFF_TEXTURES[12].to_bytes(), b"textures\\cliffedge_5");
    }
}
