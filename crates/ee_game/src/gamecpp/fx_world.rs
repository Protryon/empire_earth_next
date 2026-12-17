//! The effects' world tables in Rust (game core lane, round 11; was EEEffectHost.cpp's `EEGfxObjectLayoutRegister`,
//! `EEMakeWorld`, `EEMakeManagerWorld`, `Ask`, `EEGoalOps`, `EEFileOps`, `EEStormHostOps`, `EEEffectFile` and
//! `CreateWeatherEffect`, and EEEffectManager.h's entry points, Load and Save): the members ee_gfx reads in place
//! (each offset one case), the C++ world the effects and their manager call into (each C++ call one case of
//! EEEffectHost.cpp's `EECore11OpA2`), the effects' file over an `FSFile`, and the manager's `Create*` arguments.
//! The tables are registered before `main` (EEEffectHost.cpp's static initializer calls [`ee_gamecpp_fw_register`]).
//!
//! The effects run in EE-SIM (the oracle, the `effects` and `calamity` captures); their drawing only in a game with a
//! window.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_base::fs::FileHandle;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_render::gfx::effect_common::{EeGfxEffectFile, EeGfxStormHost};
use ee_render::gfx::effect_obj::{
    register_effect_world, EeGfxEffectAnswers2D, EeGfxEffectAnswers3D, EeGfxEffectAsk, EeGfxEffectTick,
    EeGfxEffectWorld,
};
use ee_render::gfx::effect_reads::EeGfxObjectLayout;
use ee_render::gfx::effect_state::SaveVersion;
use ee_render::gfx::goal_markers::EeGfxGoalHost;
use ee_render::gfx::manager_obj::{register_manager_world, EeGfxEffectArgs, EeGfxEffectManager, EeGfxManagerWorld};
use ee_sim::world::effect_store::EffectEntry;

use super::effect_host::{
    ee_gamecpp_fx_animation_sound, ee_gamecpp_fx_confirm_goal, ee_gamecpp_fx_damaged_tick, ee_gamecpp_fx_doppelganger,
    ee_gamecpp_fx_emitter_sound, ee_gamecpp_fx_farm_doppelganger, ee_gamecpp_fx_farm_drop_site,
    ee_gamecpp_fx_farm_opacity, ee_gamecpp_fx_glow_area, ee_gamecpp_fx_goal_count, ee_gamecpp_fx_goal_facts,
    ee_gamecpp_fx_goal_location, ee_gamecpp_fx_goal_player, ee_gamecpp_fx_goal_step, ee_gamecpp_fx_goal_unit_location,
    ee_gamecpp_fx_ground_at, ee_gamecpp_fx_ground_point, ee_gamecpp_fx_icons_selected, ee_gamecpp_fx_memory_file_data,
    ee_gamecpp_fx_part_sound, ee_gamecpp_fx_rain_sounds, ee_gamecpp_fx_set_area_effects,
    ee_gamecpp_fx_sound_object_load, ee_gamecpp_fx_sound_object_unload, ee_gamecpp_fx_sound_release,
    ee_gamecpp_fx_storm_is_water, ee_gamecpp_fx_tile_seen, ee_gamecpp_fx_volcano_build, ee_gamecpp_fx_wall_gate_posts,
    ee_gamecpp_fx_wall_piece,
};
use super::persistent::Pf;
use super::P;

// ---- the layout (ee_gfx effect_reads.rs EeGfxObjectLayout): the C++ fills it (EEEffectHost.cpp's
// EEGfxObjectLayoutRegister, every member's place as its compiler put it)

// ---- the effects' world (ee_gfx effect_obj.rs EeGfxEffectWorld)

use ee_sim::world::game_hooks::GameWorld;

fn media_load(o: u64) -> i32 {
    super::media_load(o as P, true)
}
fn media_unload(o: u64) {
    super::media_load(o as P, false);
}
fn loading_saved_game() -> bool {
    crate::gamecpp::records::world_fields().mLoadingSavedGame
}
fn regions() -> Option<ee_render::gfx::effect_obj::EffectRegionsId> {
    let map = super::map::world_map();
    if map == 0 {
        return None;
    }
    crate::rts::map::map(map).effect_regions()
}
fn in_view(point: &Ge3DPoint, radius: f32) -> bool {
    let vp = super::rast::game_viewport();
    ee_render::gfx::view::effect_in_view(&vp, super::global_objects::with_settings(|p| p.mB5D6), *point, radius)
}

// Creation and queue construction run outside the admitted update. Read
// the manager's own session here, including while loading a staged game.
fn tick(scope: ee_render::gfx::effect_reads::EffectScope<'_>) -> EeGfxEffectTick {
    scope.session.clock.effect_tick().map(with_display).unwrap_or_default()
}

pub(crate) fn with_display(timing: EeGfxEffectTick) -> EeGfxEffectTick {
    let (w, viewer) = {
        let fields = crate::gamecpp::records::world_fields();
        (fields.mWindDirection, fields.mCurrentPlayer)
    };
    let wind = Ge3DPoint { x: w.x, y: w.y, z: w.z };
    let speed = crate::gamecpp::records::with_g_physics(|o| o.rts.mSpeed.get());
    let world_speed = crate::gamecpp::records::world_rts().mGameSpeed;
    effect_frame(timing, viewer, wind, speed, world_speed)
}

/// The admitted timing and any projectile deadlines remain frozen even
/// when a presentation callback changes speed or advances another frame.
fn effect_frame(
    timing: EeGfxEffectTick,
    viewer: i32,
    wind: Ge3DPoint,
    speed: f32,
    world_speed: f32,
) -> EeGfxEffectTick {
    EeGfxEffectTick { viewer, speed, world_speed, wind, ..timing }
}
fn screen(preferences: bool) -> u32 {
    let _ = preferences;
    super::rast::screen_index()
}
fn height(at: &Ge3DPoint) -> f32 {
    crate::gamecpp::map::world_terrain().mesh_z(at.x, at.y)
}
fn terrain() -> &'static ee_sim::terrain::TerrainField {
    crate::gamecpp::map::world_terrain()
}
fn unit_graphic(owner: &dyn GameWorld, u: u64) -> u64 {
    crate::gamecpp::gameops_direct::unit_model_in(owner, u as P) as u64
}

// the weather storms' map
fn storm_ground_z(x: i32, y: i32) -> f32 {
    crate::rts::map::terrain(super::map::world_map()).z(x as u32, y as u32)
}

/// The retained unit of an answer's effect.
fn ask_effect_unit(ask: &EeGfxEffectAsk) -> Option<ee_sim::ids::UnitId> {
    ask.head().unit.id()
}

fn farm_set_variant(ask: &EeGfxEffectAsk, variant: i32) {
    let unit = ask_effect_unit(ask);
    ask.owner
        .update(|world| {
            let complex = world.units().get(unit?)?.unit.mComplexUnit?;
            world.units_mut().get_mut(complex)?.complex.mCloaked = variant as u32;
            Some(())
        })
        .expect("live complex unit");
}
fn farm_doppelganger_any(ask: &EeGfxEffectAsk) -> bool {
    use super::records::{read_unit_in, UnitKey};
    let Some(id) = ask_effect_unit(ask) else { return false };
    read_unit_in(ask.owner, UnitKey::Id(id), |world, unit| {
        let tile = world.map()?.tile_at_pos(unit.rts.mTile?)?;
        Some(ee_sim::units::dm_body::has_doppelganger(world, tile.as_handle(), unit.as_handle()))
    })
    .unwrap_or(false)
}
fn effect_visibility() -> ee_render::gfx::effect_obj::EffectVisibility {
    super::global_objects::with_settings(|p| ee_render::gfx::effect_obj::EffectVisibility {
        blood: p.mShowBlood,
        battlefield: p.mDisplayBattlefieldAmbients,
    })
}
fn tile_blocked(x: i32, y: i32) -> bool {
    let tile = super::map::map_tile(super::map::world_map(), x as i64, y as i64);
    super::map::tile_height(tile) < 0.0
}
fn area_effects(ask: &EeGfxEffectAsk) -> i32 {
    let unit = ask_effect_unit(ask).expect("a live effect unit");
    super::records::read_unit_in(ask.owner, super::records::UnitKey::Id(unit), |world, u| {
        Some(world.units().get(u.unit.mComplexUnit?)?.complex.mNumAreaEffects as i32)
    })
    .expect("live complex unit")
}
fn glow_rows() -> u32 {
    super::gfxops_direct::glow_rows()
}

fn world() -> EeGfxEffectWorld {
    EeGfxEffectWorld {
        effect_graphic: crate::preload_media::effect_graphic,
        media_load,
        media_unload,
        sound_release: ee_gamecpp_fx_sound_release,
        sound_object_unload: ee_gamecpp_fx_sound_object_unload,
        sound_object_load: ee_gamecpp_fx_sound_object_load,
        loading_saved_game,
        regions,
        tile_seen: ee_gamecpp_fx_tile_seen,
        doppelganger: ee_gamecpp_fx_doppelganger,
        in_view,
        tick,
        screen,
        height,
        terrain,
        raster: super::ro_raster::raster_table(),
        unit_graphic,
        storm: EeGfxStormHost { is_water: ee_gamecpp_fx_storm_is_water, ground_z: storm_ground_z },
        answers3d: EeGfxEffectAnswers3D {
            animation_sound: ee_gamecpp_fx_animation_sound,
            wall_gate_posts: ee_gamecpp_fx_wall_gate_posts,
            wall_piece: ee_gamecpp_fx_wall_piece,
            volcano_build: ee_gamecpp_fx_volcano_build,
            farm_terrain: &super::effect_host::FarmWorldTerrain,
            farm_drop_site: ee_gamecpp_fx_farm_drop_site,
            farm_set_variant,
            farm_doppelganger_any,
            farm_doppelganger: ee_gamecpp_fx_farm_doppelganger,
            farm_opacity: ee_gamecpp_fx_farm_opacity,
            ground_point: ee_gamecpp_fx_ground_point,
            rain_sounds: ee_gamecpp_fx_rain_sounds,
            emitter_sound: ee_gamecpp_fx_emitter_sound,
        },
        answers2d: EeGfxEffectAnswers2D {
            confirm_goal: ee_gamecpp_fx_confirm_goal,
            animation_sound: ee_gamecpp_fx_part_sound,
            effect_visibility,
            tile_blocked,
            area_effects,
            set_area_effects: ee_gamecpp_fx_set_area_effects,
            icons_selected: ee_gamecpp_fx_icons_selected,
            ground_point: ee_gamecpp_fx_ground_at,
            glow_area: ee_gamecpp_fx_glow_area,
            glow_rows,
        },
    }
}

// ---- the manager's world (ee_gfx manager_obj.rs EeGfxManagerWorld)

/// An `EEEffectManager` slot's word: its Rust manager (the slot is the C++ shell's one member, `mRust`).
pub(crate) type EffectSlot = Option<Box<EeGfxEffectManager>>;

/// A new slot holding `manager`.
pub(crate) fn new_slot(manager: EeGfxEffectManager) -> *mut EffectSlot {
    Box::into_raw(Box::new(Some(Box::new(manager))))
}

/// The manager in the slot at `slot` (none: no slot, or an empty one).
pub(crate) fn manager_in(slot: P) -> Option<&'static EeGfxEffectManager> {
    if slot == 0 {
        return None;
    }
    // SAFETY: a live slot (`new_slot`'s), alive while its manager is used
    super::records::at_head_mut::<EffectSlot>(slot, 0).as_deref()
}

/// The slot at `slot` (null or a `new_slot` slot, not used again) freed, its manager first (`ee_gfx`'s
/// destructor).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn free_slot(world: &ee_sim::world::WorldRead, slot: P) {
    if slot == 0 {
        return;
    }
    // SAFETY: a `new_slot` slot, given up by its holder
    let boxed = unsafe { Box::from_raw(slot as *mut EffectSlot) };
    if let Some(manager) = *boxed {
        manager.free(world);
    }
}

/// The game's manager (`gWorld.mEffectManager`'s; none between games).
pub(crate) fn current() -> Option<&'static EeGfxEffectManager> {
    manager_in(super::records::world_fields().mEffectManager as P)
}
fn goal_current_player(owner: &dyn GameWorld) -> u32 {
    owner.inspect(|world| {
        ee_sim::world::WorldView::from_world(world).expect("live marker world").current_player_index() as u32
    })
}
fn goal_player_count(owner: &dyn GameWorld) -> u32 {
    owner.inspect(|world| ee_sim::world::WorldView::from_world(world).expect("live marker world").num_players() as u32)
}
fn memory_file() -> EeGfxEffectFile {
    file(ee_base::fs::path_obj::new_memory_file(ee_base::fs::MemoryBuffer::new(1000, true, 1)))
}
fn memory_file_rewind(file: FileHandle) {
    super::cpp_file_rewind(file);
}
fn memory_file_free(file: FileHandle) {
    super::file_spec_delete(file);
}

fn manager_world() -> EeGfxManagerWorld {
    EeGfxManagerWorld {
        damaged_tick: ee_gamecpp_fx_damaged_tick,
        current,
        goals: EeGfxGoalHost {
            current_player: goal_current_player,
            player_count: goal_player_count,
            player: ee_gamecpp_fx_goal_player,
            unit: ee_gamecpp_fx_goal_facts,
            goal_count: ee_gamecpp_fx_goal_count,
            goal: ee_gamecpp_fx_goal_step,
            goal_location: ee_gamecpp_fx_goal_location,
            unit_location: ee_gamecpp_fx_goal_unit_location,
            target: super::effect_host::goal_target,
            ground: super::effect_host::goal_ground,
        },
        memory_file,
        memory_file_data: ee_gamecpp_fx_memory_file_data,
        memory_file_rewind,
        memory_file_free,
        save_version: SaveVersion::new(
            super::global_objects::kSaveGameMajorVersion as u32,
            super::global_objects::kSaveGameMinorVersion as u32,
        ),
    }
}

/// Registers the effects' layout, world and manager world (was EEGraphics.cpp's `EEGfxObjectLayoutRegister`).
/// Called once from `ee_gamecpp_world_init` right after `EEWorldLayoutRegister`.
pub(crate) fn register_gfx_layout() {
    use ee_sim::world::stats_fields::EeUnitsUnitClassUpgradeLinks as UpLinks;
    use ee_sim::world::unit::Unit;
    use ee_sim::world::unit_fields::EeUnitsComplexUnitFields as CuF;
    use ee_sim::world::UnitClassUpgrade as Up;
    use std::mem::{offset_of, size_of};

    let layout = EeGfxObjectLayout {
        size: size_of::<EeGfxObjectLayout>() as u64,
        complex_turret_angles: (offset_of!(Unit, complex) + offset_of!(CuF, mTurretAngles)) as u64,
        stats_model: (offset_of!(Up, links) + offset_of!(UpLinks, mModel)) as u64,
    };
    layout.install();
    register_effect_world(Box::leak(Box::new(world())));
    register_manager_world(Box::leak(Box::new(manager_world())));
}

// ---- the effects' file over an FSFile (each the FSFile call of that type)

fn file_is_open(file: FileHandle) -> bool {
    Pf(file).is_open()
}
// `FSFile::Read(v, 4)`: the bytes read land in `*v` itself, so a failed or short read leaves the rest of the old value
// in place (as the C++ and the host op these replaced did).
fn file_read_u32(file: FileHandle, v: &mut u32) -> i32 {
    let mut buf = v.to_ne_bytes();
    let r = super::cpp_file_read_bytes(file, &mut buf);
    *v = u32::from_ne_bytes(buf);
    r
}
fn file_read_i32(file: FileHandle, v: &mut i32) -> i32 {
    let mut buf = v.to_ne_bytes();
    let r = super::cpp_file_read_bytes(file, &mut buf);
    *v = i32::from_ne_bytes(buf);
    r
}
fn file_read_f32(file: FileHandle, v: &mut f32) -> i32 {
    Pf(file).read_f32(v) as i32
}
fn file_read_bool(file: FileHandle, v: &mut bool) -> i32 {
    Pf(file).read_bool(v) as i32
}
fn file_write_u32(file: FileHandle, v: u32) -> i32 {
    super::cpp_file_write_bytes(file, &v.to_ne_bytes())
}
fn file_write_i32(file: FileHandle, v: i32) -> i32 {
    super::cpp_file_write_bytes(file, &v.to_ne_bytes())
}
fn file_write_f32(file: FileHandle, v: f32) -> i32 {
    Pf(file).write_f32(v) as i32
}
fn file_write_bool(file: FileHandle, v: bool) -> i32 {
    Pf(file).write_bool(v) as i32
}

fn file(handle: FileHandle) -> EeGfxEffectFile {
    EeGfxEffectFile {
        context: handle,
        is_open: file_is_open,
        read_u32: file_read_u32,
        read_i32: file_read_i32,
        read_f32: file_read_f32,
        read_bool: file_read_bool,
        write_u32: file_write_u32,
        write_i32: file_write_i32,
        write_f32: file_write_f32,
        write_bool: file_write_bool,
    }
}

fn manager_io(
    m: Option<&EeGfxEffectManager>,
    file_: FileHandle,
    version: SaveVersion,
    save: Option<&dyn ee_sim::world::game_hooks::GameWorld>,
) -> i32 {
    let Some(m) = m else { return 0 };
    let f = file(file_);
    crate::sim_world::WorldScope::with_current(|scope| {
        if let Some(owner) = save {
            m.save(scope.token(), &f, version, super::weather::missing_storms(owner, m))
        } else {
            m.load(scope.token(), &f, version)
        }
    })
}

/// EEEffectManager::Load: the manager's effects from the file.
pub fn ee_gamecpp_fw_load(m: Option<&EeGfxEffectManager>, file_: FileHandle, version: SaveVersion) -> i32 {
    manager_io(m, file_, version, None)
}

/// EEEffectManager::Save: the manager's effects to the file.
pub fn ee_gamecpp_fw_save(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    m: Option<&EeGfxEffectManager>,
    file_: FileHandle,
    version: SaveVersion,
) -> i32 {
    manager_io(m, file_, version, Some(owner))
}

// ---- the manager's entry points (EEEffectManager's Create methods: the entry's arguments)

/// An entry's arguments: the graphic effect, everything else zero (the C++'s `= {}`).
fn args<'a>(entry: EffectEntry, graphic: usize) -> EeGfxEffectArgs<'a> {
    EeGfxEffectArgs {
        entry,
        graphic_effect: ee_render::gfx::effect_reads::GraphicEffectId::from_handle(graphic),
        transformation: GeTransformation { m: [[0.0; 4]; 4] },
        ..Default::default()
    }
}

/// What an entry made: the manager's result (0 without a manager) and the new effect's handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Made {
    pub result: i32,
    pub handle: Option<u32>,
}

/// Where an entry puts its effect (EEEffectManager's `Create*` methods).
#[derive(Clone, Copy, Debug)]
pub enum EffectSite<'a> {
    /// CreateUnitEffect: on a unit (`keeps_unit`: the light glow's; `goal_index`: the confirmation's goal queue).
    Unit { unit: u64, keeps_unit: bool, goal_index: u32 },
    /// CreateEffectBetweenUnits: from a unit to a unit.
    BetweenUnits { from: u64, to: u64 },
    /// CreateEffect: from a unit to a point.
    UnitToPoint { unit: u64, at: Ge3DPoint, goal_index: u32 },
    /// CreatePlacedEffect: at a point.
    Placed(Ge3DPoint),
    /// Weather over tile pairs (copied synchronously).
    Weather(&'a [[i32; 2]]),
}

/// The entry for the graphic effect `graphic` at `site` on the game's manager (none: nothing made).
pub fn create(graphic: usize, site: EffectSite<'_>) -> Made {
    let a = match site {
        EffectSite::Unit { unit, keeps_unit, goal_index } => {
            EeGfxEffectArgs { unit, keeps_unit, goal_index, ..args(EffectEntry::Unit, graphic) }
        }
        EffectSite::BetweenUnits { from, to } => {
            EeGfxEffectArgs { unit: from, to_unit: to, ..args(EffectEntry::BetweenUnits, graphic) }
        }
        EffectSite::UnitToPoint { unit, at, goal_index } => {
            EeGfxEffectArgs { unit, at, goal_index, ..args(EffectEntry::UnitToPoint, graphic) }
        }
        EffectSite::Placed(at) => EeGfxEffectArgs { at, ..args(EffectEntry::Placed, graphic) },
        EffectSite::Weather(tiles) => weather_args(tiles, graphic),
    };
    let Some(m) = current() else { return Made::default() };
    let (result, handle) = crate::sim_world::WorldScope::with_current(|scope| m.create(scope.token(), &a, None));
    Made { result, handle }
}

/// DestroyEffect: the effect with `handle` (none without a manager).
pub fn destroy(handle: u32) {
    if let Some(m) = current() {
        m.destroy(handle);
    }
}

/// FindEffect: the live effect with `handle`.
pub fn find(handle: u32) -> Option<ee_render::gfx::effect_obj::EffectId> {
    current()?.find(handle)
}

/// Attach presentation to a slot already reserved by the storm simulation.
/// A low-detail session leaves the slot without a visual effect.
pub(super) fn create_storm(
    shape: &ee_sim::app::storm::StormFootprint,
    graphic: usize,
) -> Option<ee_render::gfx::effect_obj::EffectId> {
    let manager = current()?;
    if graphic == 0 {
        return None;
    }
    let args = weather_args(&shape.tiles, graphic);
    let slot = ee_sim::world::effects::EffectHandle(shape.handle);
    let (_, made) =
        crate::sim_world::WorldScope::with_current(|scope| manager.create(scope.token(), &args, Some(slot)));
    manager.visual(made?)
}

fn weather_args(tiles: &[[i32; 2]], graphic: usize) -> EeGfxEffectArgs<'_> {
    EeGfxEffectArgs {
        tiles,
        entry: EffectEntry::Weather,
        graphic_effect: ee_render::gfx::effect_reads::GraphicEffectId::from_handle(graphic),
        transformation: GeTransformation { m: [[0.0; 4]; 4] },
        ..Default::default()
    }
}

/// EEEffect::SetLocalTo on the effect [`find`] returned: shown only to `player`, not saved.
pub fn set_local(effect: Option<ee_render::gfx::effect_obj::EffectId>, player: i32) {
    if let Some(e) = effect {
        ee_render::gfx::manager_obj::set_local_to(e, player);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admitted_effect_time_is_independent_of_later_creation_and_both_display_rates() {
        let clock = ee_sim::units::physics_save::SessionClock::default();
        clock.update(|saved| {
            saved.mGameTime = -1;
            saved.mGameClock = 50.25;
            saved.mTickSeconds = 0.125;
        });
        let admitted = clock.saved().into();
        clock.update(|saved| {
            saved.mGameTime = 201;
            saved.mGameClock = 201.5;
            saved.mTickSeconds = 0.25;
        });
        let wind = Ge3DPoint::new(1., 2., 3.);
        let frame = effect_frame(admitted, 2, wind, 1.5, 1.25);
        let created = effect_frame(clock.saved().into(), 3, Ge3DPoint::default(), 2., 1.);
        assert_eq!((frame.game_time, frame.game_time_bits, frame.game_clock), (-1, u32::MAX, 50.25));
        assert_eq!(
            (frame.tick_seconds, frame.viewer, frame.wind, frame.speed, frame.world_speed),
            (0.125, 2, wind, 1.5, 1.25)
        );
        assert_eq!(
            (created.game_time, created.game_clock, created.tick_seconds, created.viewer),
            (201, 201.5, 0.25, 3)
        );
    }

    #[test]
    fn the_tiles_are_pairs_of_32_bits_and_the_arguments_start_at_zero() {
        let tiles = [[1, 2], [-3, 4]];
        let a = weather_args(&tiles, 0x10);
        assert_eq!(a.tiles, tiles);
        assert!(weather_args(&[], 0).tiles.is_empty());
        assert_eq!(a.graphic_effect, ee_render::gfx::effect_reads::GraphicEffectId::from_handle(0x10));
        assert_eq!(a.transformation.m, [[0.0; 4]; 4]);
        assert!(a.unit == 0 && !a.keeps_unit);
    }

    #[test]
    fn a_failed_read_keeps_the_old_value() {
        // wave 7 (877a8bae1) read into a zeroed local and always stored it: a failed read wrote 0 over `*v`
        let f = memory_file();
        let (mut u, mut i) = (0xdead_beef_u32, -7_i32);
        assert_ne!((f.read_u32)(f.context, &mut u), 0);
        assert_ne!((f.read_i32)(f.context, &mut i), 0);
        memory_file_free(f.context);
        assert_eq!((u, i), (0xdead_beef, -7));
    }
}
