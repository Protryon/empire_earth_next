//! Empire Earth.cpp's host cases answered in Rust (sim round 1): the world's unit chain, the players' lists and
//! stances, the managers' Rust objects, the terrain mesh, the db lists. Each function is the C++ statement it
//! replaced: a record read or write, or the Rust export the C++ member forwarded to.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use ee_sim::astar::cm_passes::RegionJob;

use super::{records as rec, P};

/// Apply a stance between two live player records.
pub(crate) fn set_stance(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: P,
    other: P,
    stance: u32,
    flag: bool,
) {
    let refs = ee_sim::units::player::refs_of(owner, player as u64).expect("live player");
    ee_sim::units::player_diplomacy::set_stance(
        owner,
        &refs,
        other as u64,
        stance,
        flag,
        super::minimap::redraw_if_installed,
    );
}

/// `manager->mRust`'s `ClearEffects` (`mRust` is EEEffectManager's only member).
pub(crate) fn clear_effects(manager: P) {
    if let Some(m) = super::fx_world::manager_in(manager) {
        crate::sim_world::WorldScope::with_current(|scope| m.clear(scope.token()));
    }
}

/// `&gContinentManager.mRecord` (its only member).
fn continents<'a>() -> &'a mut ee_sim::astar::cm::EeAStarCmRecord {
    rec::at_head_mut(super::global_objects::gContinentManager.as_mut_ptr() as P, 0)
}

/// A nonempty pending block is restored after player creation. Rebuilding a
/// damaged block re-enters simulation, so keep each world borrow local.
pub(crate) fn continents_restore(owner: &crate::sim_world::WorldCell, block: &[u8]) {
    use std::panic::Location;

    if let Some(restored) = owner.update(Location::caller(), |world| continents().restore_loaded_in(world, block)) {
        continents().finish_region_restore(restored);
        return;
    }
    ee_base::error::debug_out_str("EEAIContinentSave: the saved regions could not be read: the load builds its own\n");
    run_regions(owner, RegionJob::clear(None));
    run_regions(owner, RegionJob::build(None));
    owner.update(Location::caller(), |world| continents().register_rebuilt_areas(world));
}

/// Capture writers may consult or change the current map.
fn run_regions(owner: &crate::sim_world::WorldCell, mut job: RegionJob) {
    while let Some(output) = owner.update(std::panic::Location::caller(), |world| job.advance(world)) {
        job = output.commit();
    }
}

/// `gContinentManager.Clear(map)`.
pub(crate) fn continents_clear(owner: &crate::sim_world::WorldCell, map: P) {
    run_regions(owner, RegionJob::clear(Some(map as u64)));
}

/// `gWorld.mMap->mTerrainMesh->ReferenceTile(x, y)` (`dereference`: `DereferenceTile`).
pub(crate) fn mesh_reference_tile(x: i32, y: i32, dereference: bool) {
    let terrain = crate::rts::map::terrain_mut(super::map::world_map());
    if dereference {
        terrain.dereference_tile(x as u32, y as u32);
    } else {
        terrain.reference_tile(x as u32, y as u32);
    }
}

/// Append the texture manager and model cache reports to the same stream.
pub(crate) fn dump_textures_and_models(file: ee_base::fs::FileHandle) {
    file.with(|dump| {
        let file = dump.spec_mut();
        if let Some(manager) = super::texture_manager::current() {
            manager.dump(file);
        }
        file.write_stream(&ee_render::model_cache::cache().dump_text());
    });
}

/// `EEStartingResources::sTable[level]->mAmounts[index]`.
pub(crate) fn resource_level_amount(level: usize, index: usize) -> i64 {
    ee_data::tables::starting_resources(level).and_then(|row| row.mAmounts.get(index).copied()).map_or(0, i64::from)
}

/// `gPathManager.Call(what)`: Reset (2), Clear (3), FreePaths (4), RequestPendingPaths (5).
pub(crate) fn path_manager_call(what: i32) {
    use ee_sim::astar::pm::PathCall;
    let call = match what {
        2 => PathCall::Reset,
        3 => PathCall::Clear,
        4 => PathCall::FreePaths,
        5 => PathCall::RequestPendingPaths,
        _ => return,
    };
    ee_sim::astar::pm::call(crate::sim_world::cell(), call);
}

/// `gContinentManager.BuildRegions(map)`.
pub(crate) fn continents_build_regions(owner: &crate::sim_world::WorldCell, map: P) {
    run_regions(owner, RegionJob::build(Some(map as u64)));
}

/// `EEAIContinentManager::Shutdown()`.
pub(crate) fn continents_shutdown(owner: &crate::sim_world::WorldCell) {
    owner.update(std::panic::Location::caller(), |w| continents().shutdown(w.areas_mut()));
}

/// A retained network packet must never change a replacement game's
/// multiplier or borrow its worker's rate.
pub(crate) fn set_game_speed(
    session: &ee_sim::world::game_hooks::SharedWorld,
    speed: ee_sim::netmsg::bodies::GameSpeed,
) {
    let worker = super::globals::get!(gPhysics) as P;
    if worker != 0 {
        rec::with_physics(worker, |worker| {
            rec::with_world_rts_mut(|header| apply_game_speed(session, worker, header, speed))
        });
    }
}

fn apply_game_speed(
    session: &ee_sim::world::game_hooks::SharedWorld,
    worker: &crate::physics::EePhysicsObject,
    header: &mut ee_sim::records::EeRtsWorldFields,
    speed: ee_sim::netmsg::bodies::GameSpeed,
) {
    if std::ptr::eq(session, worker.shared.as_ref()) {
        speed.apply_live(&session.clock, worker.rts.mTicksPerSecond.get(), header);
    }
}

#[test]
fn stale_speed_input_cannot_take_a_replacement_workers_rate() {
    use ee_sim::netmsg::bodies::GameSpeed;
    let old = ee_sim::World::new();
    let worker = crate::physics::EePhysicsObject::default();
    worker.rts.mTicksPerSecond.set(16);
    let mut header = ee_sim::records::EeRtsWorldFields { mGameSpeed: 1., ..Default::default() };
    apply_game_speed(&old.shared, &worker, &mut header, GameSpeed(2.));
    assert_eq!(header.mGameSpeed, 1.);
    assert_eq!(worker.shared.clock.saved(), Default::default());
    assert_eq!(old.shared.clock.saved(), Default::default());
    apply_game_speed(&worker.shared, &worker, &mut header, GameSpeed(2.));
    assert_eq!(header.mGameSpeed, 2.);
    assert_eq!(worker.shared.clock.saved().mTicksPerGameSecond, 8.);
}

/// Retain the current data path for subsequent texture lookups.
pub(crate) fn managers_set_path() {
    super::texture_manager::set_data_path();
}

/// An `EESoundObject`'s `GetSampleID()`.
pub(crate) fn sound_sample(sound: P) -> i64 {
    // SAFETY: a live sound object's member at the world layout's offset
    crate::preload_media::sound_sample_id(sound) as i64
}

/// A new `EEARust` of a kind (`EE_SCREENS_GA_*`) as its `EEAction*`, its record's fields set by `set`: the original
/// action classes are constructors over the one class (ee/EEARust.h).
fn action_new(kind: u32, set: impl FnOnce(&mut crate::screens::game_actions::EeScreensGaFields)) -> P {
    if cfg!(test) {
        let _ = &set; // no C++ in the tests: no action
        return 0;
    }
    crate::gamecpp::game_actions_cpp_host::ga_new_with(kind, set)
}

/// `new EEARemovePlayer(player, exiting)`.
pub(crate) fn remove_player_action(player: u8, exiting: bool) -> P {
    action_new(crate::screens::game_actions::EE_SCREENS_GA_REMOVE_PLAYER, |f| {
        f.mPlayer = player;
        f.mIsExiting = exiting;
    })
}

/// `new EEABootClientFromCanceledGame(string id)`.
pub(crate) fn boot_client_action(string_id: i32) -> P {
    action_new(crate::screens::game_actions::EE_SCREENS_GA_BOOT, |f| {
        f.mStringID = string_id as i32;
        f.mNoPop = false;
    })
}

/// `new EEAServerMigration`.
pub(crate) fn server_migration_action() -> P {
    action_new(crate::screens::game_actions::EE_SCREENS_GA_MIGRATION, |_| ())
}

/// `world->mLock->WriteLock()` (`lock`) or `WriteUnlock()` via [`crate::sim_world::WorldCell`].
pub(crate) fn world_write_lock(_w: P, lock: bool) {
    super::world_write_lock(lock);
}
