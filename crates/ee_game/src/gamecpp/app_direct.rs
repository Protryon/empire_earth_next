//! Empire Earth.cpp's host cases answered in Rust (sim round 1): the world's unit chain, the players' lists and
//! stances, the managers' Rust objects, the terrain mesh, the db lists. Each function is the C++ statement it
//! replaced: a record read or write, or the Rust export the C++ member forwarded to.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use ee_sim::astar::cm_passes::{self, RegionJob};

use super::{records as rec, P};

/// Apply a stance between two live player records.
pub(crate) fn set_stance(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: P,
    other: P,
    stance: u32,
    flag: bool,
    sim_world: &mut ee_sim::World,
) {
    let refs = ee_sim::units::player::refs_of(owner, player as u64).expect("live player");
    ee_sim::units::player_diplomacy::set_stance(
        owner,
        &refs,
        other as u64,
        stance,
        flag,
        super::minimap::ee_gamecpp_minimap_redraw,
        sim_world,
    );
}

/// `manager->mRust`'s `ClearEffects` (`mRust` is EEEffectManager's only member).
pub(crate) fn clear_effects(manager: P, sim_world: &mut ee_sim::World) {
    if let Some(m) = super::fx_world::manager_in(manager) {
        crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| m.clear(scope.token(), sim_world));
    }
}

/// A nonempty pending block is restored after player creation. Rebuilding a
/// damaged block re-enters simulation, so keep each world borrow local.
pub(crate) fn continents_restore(owner: &crate::sim_world::WorldCell, block: &[u8], sim_world: &mut ee_sim::World) {
    if let Some(diagnostics) = {
        let world = &mut *sim_world;
        cm_passes::restore_regions(world, block)
    } {
        for message in diagnostics {
            ee_base::error::debug_out_str(&message);
        }
        return;
    }
    ee_base::error::debug_out_str("EEAIContinentSave: the saved regions could not be read: the load builds its own\n");
    run_regions(owner, RegionJob::clear(None), sim_world);
    run_regions(owner, RegionJob::build(None), sim_world);
    cm_passes::register_rebuilt_areas(sim_world);
}

/// Capture writers may consult or change the current map.
fn run_regions(_owner: &crate::sim_world::WorldCell, mut job: RegionJob, sim_world: &mut ee_sim::World) {
    while let Some(output) = {
        let world = &mut *sim_world;
        job.advance(world)
    } {
        job = output.commit();
    }
}

/// `gContinentManager.Clear(map)`.
pub(crate) fn continents_clear(owner: &crate::sim_world::WorldCell, map: P, sim_world: &mut ee_sim::World) {
    run_regions(owner, RegionJob::clear(Some(map as u64)), sim_world);
}

/// `gWorld.mMap->mTerrainMesh->ReferenceTile(x, y)` (`dereference`: `DereferenceTile`).
pub(crate) fn mesh_reference_tile(sim_world: &ee_sim::World, x: i32, y: i32, dereference: bool) {
    let terrain = crate::rts::map::terrain_mut(super::map::map_in(sim_world));
    if dereference {
        terrain.dereference_tile(x as u32, y as u32);
    } else {
        terrain.reference_tile(x as u32, y as u32);
    }
}

/// Append the texture manager and model cache reports to the same stream.
pub(crate) fn dump_textures_and_models(owner: &crate::sim_world::WorldCell, file: ee_base::fs::FileHandle) {
    file.with(|dump| {
        let file = dump.spec_mut();
        if let Some(manager) = super::texture_manager::current() {
            manager.dump(file);
        }
        file.write_stream(&owner.graphics().media().models.dump_text());
    });
}

/// `EEStartingResources::sTable[level]->mAmounts[index]`.
pub(crate) fn resource_level_amount(level: usize, index: usize) -> i64 {
    ee_data::tables::starting_resources(level).and_then(|row| row.mAmounts.get(index).copied()).map_or(0, i64::from)
}

/// `gPathManager.Call(what)`: Reset (2), Clear (3), FreePaths (4), RequestPendingPaths (5).
pub(crate) fn path_manager_call(what: i32, sim_world: &mut ee_sim::World, world_cell: &crate::sim_world::WorldCell) {
    use ee_sim::astar::pm::PathCall;
    let call = match what {
        2 => PathCall::Reset,
        3 => PathCall::Clear,
        4 => PathCall::FreePaths,
        5 => PathCall::RequestPendingPaths,
        _ => return,
    };
    ee_sim::astar::pm::call(world_cell, call, sim_world);
}

/// `gContinentManager.BuildRegions(map)`.
pub(crate) fn continents_build_regions(owner: &crate::sim_world::WorldCell, map: P, sim_world: &mut ee_sim::World) {
    run_regions(owner, RegionJob::build(Some(map as u64)), sim_world);
}

/// `EEAIContinentManager::Shutdown()`.
pub(crate) fn continents_shutdown(_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    cm_passes::shutdown(sim_world);
}

/// A retained network packet must never change a replacement game's
/// multiplier or borrow its worker's rate.
pub(crate) fn set_game_speed(
    session: &ee_sim::world::game_hooks::SharedWorld,
    speed: ee_sim::netmsg::bodies::GameSpeed,
    sim_world: &mut ee_sim::World,
) {
    let worker = super::globals::get!(gPhysics) as P;
    if worker == 0 {
        return;
    }
    let Some(rate) = rec::with_physics(worker, |worker| receiver_rate(session, worker)) else {
        return;
    };
    ({
        let world = &mut *sim_world;
        rec::with_world_rts_mut(session, |header| speed.apply_live(world, session, rate, header));
    });
}

fn receiver_rate(
    session: &ee_sim::world::game_hooks::SharedWorld,
    worker: &crate::physics::EePhysicsObject,
) -> Option<u32> {
    if std::ptr::eq(session, worker.shared.as_ref()) {
        Some(worker.rts.mTicksPerSecond.get())
    } else {
        None
    }
}

#[test]
fn stale_speed_input_cannot_take_a_replacement_workers_rate() {
    let old = ee_sim::World::new();
    let worker = crate::physics::EePhysicsObject::default();
    worker.rts.mTicksPerSecond.set(16);
    assert_eq!(receiver_rate(&old.shared, &worker), None);
    assert_eq!(receiver_rate(&worker.shared, &worker), Some(16));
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
