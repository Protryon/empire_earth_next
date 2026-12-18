//! Assemble the renderer services, effect manager and save-file adapters.
//! Per-effect queries and goal projections live in [`super::effect_host`].
//!
//! The session token supplies clock and display fields. Every map query
//! borrows the world that issued the operation, including during load.
//! Queueing samples ground positions while that borrow is live so replay
//! can draw marching icons without retaining a borrow of the map.

use ee_base::fs::FileHandle;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_render::gfx::effect_common::EeGfxEffectFile;
use ee_render::gfx::effect_obj::{register_effect_world, EeGfxEffectTick, EeGfxEffectWorld};
use ee_render::gfx::effect_reads::{EeGfxObjectLayout, GraphicEffectId};
use ee_render::gfx::effect_state::SaveVersion;
use ee_render::gfx::manager_obj::{register_manager_world, EeGfxEffectArgs, EeGfxEffectManager, EeGfxManagerWorld};
use ee_sim::world::effect_store::EffectEntry;

use super::effect_host;
use super::persistent::Pf;
use super::P;

use ee_sim::world::game_hooks::GameWorld;

fn media_load(o: u64) -> i32 {
    super::media_load(o as P, true)
}
fn media_unload(o: u64) {
    super::media_load(o as P, false);
}
fn loading_saved_game(sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::records::world_fields(&sim_world.shared).mLoadingSavedGame
}
fn regions(world: &ee_sim::World) -> Option<ee_render::gfx::effect_obj::EffectRegionsId> {
    ee_sim::world::WorldView::from_world(world)?.map()?.as_map().effect_regions()
}
fn in_view(point: &Ge3DPoint, radius: f32) -> bool {
    let vp = super::rast::game_viewport();
    ee_render::gfx::view::effect_in_view(&vp, super::global_objects::with_settings(|p| p.mB5D6), *point, radius)
}

// Creation and queue construction run outside the admitted update. Read
// the manager's own session here, including while loading a staged game.
fn tick(scope: ee_render::gfx::effect_reads::EffectScope<'_>) -> EeGfxEffectTick {
    scope.session.clock.effect_tick().map(|timing| with_display(timing, scope.world)).unwrap_or_default()
}

pub(crate) fn with_display(timing: EeGfxEffectTick, world: &ee_sim::world::WorldRead<'_>) -> EeGfxEffectTick {
    let (w, viewer) = {
        let fields = *world.view().expect("effect world").fields().get();
        (fields.mWindDirection, fields.mCurrentPlayer)
    };
    let wind = Ge3DPoint { x: w.x, y: w.y, z: w.z };
    let world_speed = world.view().expect("effect world").rts().get().mGameSpeed;
    effect_frame(timing, viewer, wind, world_speed)
}

/// The admitted timing and any projectile deadlines remain frozen even
/// when a presentation callback changes speed or advances another frame.
fn effect_frame(timing: EeGfxEffectTick, viewer: i32, wind: Ge3DPoint, world_speed: f32) -> EeGfxEffectTick {
    EeGfxEffectTick { viewer, world_speed, wind, ..timing }
}
fn screen(preferences: bool) -> u32 {
    let _ = preferences;
    super::rast::screen_index()
}
pub(super) fn terrain(world: &ee_sim::World) -> &ee_sim::terrain::TerrainField {
    &ee_sim::world::WorldView::from_world(world).and_then(|view| view.map()).expect("effect map").as_map().terrain
}
fn unit_graphic(_owner: &dyn GameWorld, u: u64, sim_world: &ee_sim::World) -> u64 {
    crate::gamecpp::gameops_direct::unit_model_in(u as P, sim_world) as u64
}

fn world() -> EeGfxEffectWorld {
    EeGfxEffectWorld {
        effect_graphic: crate::preload_media::effect_graphic,
        media_load,
        media_unload,
        sound_release: effect_host::sound_release,
        sound_object_unload: |id| effect_host::sound_media(id, false),
        sound_object_load: |id| effect_host::sound_media(id, true),
        loading_saved_game,
        regions,
        tile_seen: effect_host::tile_seen,
        doppelganger: effect_host::doppelganger,
        in_view,
        tick,
        screen,
        terrain,
        raster: super::ro_raster::raster_table(),
        unit_graphic,
        storm: effect_host::storms(),
        answers3d: effect_host::effects_3d(),
        answers2d: effect_host::effects_2d(),
    }
}

// ---- the manager's world (ee_gfx manager_obj.rs EeGfxManagerWorld)

/// An `EEEffectManager` slot's word: its Rust manager (the slot is the C++ shell's one member, `mRust`).
pub(crate) type EffectSlot = Option<Box<EeGfxEffectManager>>;

/// A new slot holding `manager`.
pub(crate) fn new_slot(manager: EeGfxEffectManager) -> Box<EffectSlot> {
    Box::new(Some(Box::new(manager)))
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
pub(crate) fn free_slot(world: &ee_sim::world::WorldRead, slot: P, sim_world: &mut ee_sim::World) {
    if slot == 0 {
        return;
    }
    // SAFETY: a `new_slot` slot, given up by its holder
    let boxed = unsafe { Box::from_raw(slot as *mut EffectSlot) };
    if let Some(manager) = *boxed {
        manager.free(world, sim_world);
    }
}

/// The game's manager (`gWorld.mEffectManager`'s; none between games).
pub(crate) fn current(sim_world: &ee_sim::World) -> Option<&'static EeGfxEffectManager> {
    manager_in(super::records::world_fields(&sim_world.shared).mEffectManager as P)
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
        damaged_tick: effect_host::damaged_tick,
        current: |world| manager_in(world.view()?.fields().get().mEffectManager as P),
        goals: &effect_host::Markers,
        memory_file,
        memory_file_data: |file| super::with_mem_bytes(file, <[u8]>::to_vec),
        memory_file_rewind,
        memory_file_free,
        save_version: SaveVersion::new(
            super::global_objects::kSaveGameMajorVersion as u32,
            super::global_objects::kSaveGameMinorVersion as u32,
        ),
    }
}

/// Registers the effects' layout, world and manager world (was EEGraphics.cpp's `EEGfxObjectLayoutRegister`).
/// Called once from `init` right after `EEWorldLayoutRegister`.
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
    sim_world: &mut ee_sim::World,
) -> i32 {
    let Some(m) = m else { return 0 };
    let f = file(file_);
    crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
        if let Some(owner) = save {
            m.save(scope.token(), &f, version, super::weather::missing_storms(owner, m, sim_world), sim_world)
        } else {
            m.load(scope.token(), &f, version, sim_world)
        }
    })
}

/// EEEffectManager::Load: the manager's effects from the file.
pub fn load_effects(
    m: Option<&EeGfxEffectManager>,
    file_: FileHandle,
    version: SaveVersion,
    sim_world: &mut ee_sim::World,
) -> i32 {
    manager_io(m, file_, version, None, sim_world)
}

/// EEEffectManager::Save: the manager's effects to the file.
pub fn save_effects(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    m: Option<&EeGfxEffectManager>,
    file_: FileHandle,
    version: SaveVersion,
    sim_world: &mut ee_sim::World,
) -> i32 {
    manager_io(m, file_, version, Some(owner), sim_world)
}

// ---- the manager's entry points (EEEffectManager's Create methods: the entry's arguments)

/// An entry's arguments: the graphic effect, everything else zero (the C++'s `= {}`).
fn args<'a>(entry: EffectEntry, graphic: Option<GraphicEffectId>) -> EeGfxEffectArgs<'a> {
    EeGfxEffectArgs {
        entry,
        graphic_effect: graphic,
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
pub fn create(graphic: Option<GraphicEffectId>, site: EffectSite<'_>, sim_world: &mut ee_sim::World) -> Made {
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
    let Some(m) = current(sim_world) else { return Made::default() };
    let (result, handle) =
        crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| m.create(scope.token(), &a, None, sim_world));
    Made { result, handle }
}

/// DestroyEffect: the effect with `handle` (none without a manager).
pub fn destroy(handle: u32, sim_world: &ee_sim::World) {
    if let Some(m) = current(sim_world) {
        m.destroy(handle);
    }
}

/// FindEffect: the live effect with `handle`.
pub fn find(handle: u32, sim_world: &ee_sim::World) -> Option<ee_render::gfx::effect_obj::EffectId> {
    current(sim_world)?.find(handle)
}

/// Attach presentation to a slot already reserved by the storm simulation.
/// A low-detail session leaves the slot without a visual effect.
pub(super) fn create_storm(
    shape: &ee_sim::app::storm::StormFootprint,
    graphic: Option<GraphicEffectId>,
    sim_world: &mut ee_sim::World,
) -> Option<ee_render::gfx::effect_obj::EffectId> {
    let manager = current(sim_world)?;
    let args = weather_args(&shape.tiles, Some(graphic?));
    let slot = ee_sim::world::effects::EffectHandle(shape.handle);
    let (_, made) = crate::sim_world::WorldScope::outputs(sim_world)
        .apply(|scope| manager.create(scope.token(), &args, Some(slot), sim_world));
    manager.visual(made?)
}

fn weather_args(tiles: &[[i32; 2]], graphic: Option<GraphicEffectId>) -> EeGfxEffectArgs<'_> {
    EeGfxEffectArgs {
        tiles,
        entry: EffectEntry::Weather,
        graphic_effect: graphic,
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
        use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
        let mut world = ee_sim::World::new();
        world.install_legacy_physics(EeUnitsPhysicsSaved {
            mGameTime: -1,
            mGameClock: 50.25,
            mTickSeconds: 0.125,
            ..Default::default()
        });
        let resources = world.shared.effect_resources().clone();
        assert_eq!(resources.clock.effect_tick().unwrap().speed, 1.);
        world.shared.clock.set_timer_seconds(1.5);
        let admitted = resources.clock.effect_tick().unwrap();
        world.shared.clock.set_timer_seconds(2.);
        world.install_legacy_physics(EeUnitsPhysicsSaved {
            mGameTime: 201,
            mGameClock: 201.5,
            mTickSeconds: 0.25,
            ..Default::default()
        });
        let wind = Ge3DPoint::new(1., 2., 3.);
        let frame = effect_frame(admitted, 2, wind, 1.25);
        let created = effect_frame(resources.clock.effect_tick().unwrap(), 3, Ge3DPoint::default(), 1.);
        assert_eq!((created.speed, created.world_speed), (2., 1.));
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
        let a = weather_args(&tiles, GraphicEffectId::from_handle(0x10));
        assert_eq!(a.tiles, tiles);
        assert!(weather_args(&[], None).tiles.is_empty());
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
