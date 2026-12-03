//! Empire Earth.cpp's host cases answered in Rust (sim round 1): the world's unit chain, the players' lists and
//! stances, the managers' Rust objects, the terrain mesh, the db lists. Each function is the C++ statement it
//! replaced: a record read or write, or the Rust export the C++ member forwarded to.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use std::ffi::{c_long, c_ulong, c_void};

use ee_sim::units::player_lists::{player_op, ListOp, EE_UNITS_LISTS_PENDING, EE_UNITS_LISTS_TOWNS};
use ee_sim::world::layout::layout;

use super::{records as rec, P};

/// ee_sim's exports that are absent from its test build
/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use std::ffi::c_void;
    extern "C" {
        pub fn ee_units_unit_call(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64, d: i64) -> i64;
        pub fn ee_units_ub_body(what: i32, a: u64, b: u64, c: i64, d: i64, e: i64) -> i64;
        pub fn ee_units_dm_dop(what: i32, d: *mut c_void, a: *mut c_void, b: *mut c_void, c: *mut c_void) -> i64;
        pub fn ee_scenario_en_manager(m: *mut c_void, op: u32);
        pub fn ee_screenscpp_ga_new(kind: u32) -> *mut c_void;
    }
}
#[cfg(not(test))]
use sys::{ee_scenario_en_manager, ee_screenscpp_ga_new, ee_units_dm_dop, ee_units_ub_body, ee_units_unit_call};
#[cfg(test)]
unsafe fn ee_screenscpp_ga_new(_: u32) -> *mut c_void {
    unreachable!("ee_screenscpp_ga_new: no C++ in the tests")
}
#[cfg(test)]
unsafe fn ee_units_dm_dop(_: i32, _: *mut c_void, _: *mut c_void, _: *mut c_void, _: *mut c_void) -> i64 {
    unreachable!("ee_units_dm_dop: no game in the tests")
}
#[cfg(test)]
unsafe fn ee_scenario_en_manager(_: *mut c_void, _: u32) {
    unreachable!("ee_scenario_en_manager: no game in the tests")
}
#[cfg(test)]
unsafe fn ee_units_unit_call(_: i32, _: *mut c_void, _: i64, _: i64, _: i64, _: i64) -> i64 {
    unreachable!("ee_units_unit_call: no game in the tests")
}
#[cfg(test)]
unsafe fn ee_units_ub_body(_: i32, _: u64, _: u64, _: i64, _: i64, _: i64) -> i64 {
    unreachable!("ee_units_ub_body: no game in the tests")
}

/// `&w->mUnits`: the world's unit chain's head (an RTSDummyUnit: its one member is `mFirst`).
pub(crate) fn world_units_head(w: P) -> P {
    w + layout().world_units_first as usize
}

/// `w->mUnits.mFirst`.
pub(crate) fn world_first_unit(w: P) -> P {
    // SAFETY: a live world's chain head
    unsafe { *(world_units_head(w) as *const P) }
}

/// `w->mUnits.mFirst = unit`.
pub(crate) fn world_set_first_unit(w: P, unit: P) {
    // SAFETY: a live world's chain head
    unsafe { *(world_units_head(w) as *mut P) = unit };
}

/// `RTSDummyHead(link)`: the link when it is the world's chain head (`&gWorld.mUnits`), else 0.
pub(crate) fn dummy_head(link: P) -> P {
    if link != 0 && link == world_units_head(rec::g_world()) {
        link
    } else {
        0
    }
}

/// `unit->Dereference()`: the count down, or the unit's LastDereference at the last reference.
pub(crate) fn unit_dereference(unit: P) {
    // SAFETY: a live unit (its head starts with the counter); the unit's own call at the last reference
    unsafe {
        let head = unit as *mut ee_sim::world::heads::UnitHead;
        if (*head).reference_count > 1 {
            (*head).reference_count -= 1;
        } else {
            ee_units_unit_call(
                ee_sim::units::unit_calls::EE_UNITS_VC_LAST_DEREFERENCE,
                unit as *mut c_void,
                0,
                0,
                0,
                0,
            );
        }
    }
}

/// `ee_units_lists_len(player->mLists, EE_UNITS_LISTS_PENDING)`.
pub(crate) fn num_pending(player: P) -> i64 {
    player_op(player as u64, EE_UNITS_LISTS_PENDING, ListOp::Len) as c_ulong as i64
}

/// `ee_units_player_diplomacy(EEPlayerRefs(player), 0, other, stance, flag)`.
pub(crate) fn set_stance(player: P, other: P, stance: c_ulong, flag: bool) {
    let refs = ee_sim::units::player::refs_of(player as u64).expect("a player host");
    // SAFETY: live players
    unsafe {
        ee_sim::units::player_diplomacy::ee_units_player_diplomacy(&refs, 0, other as *mut c_void, stance, flag)
    };
}

/// `ee_cp_influence_unit(table->mTable, true, unit, x, y)` (`mTable` is EEInfluenceTable's first member).
pub(crate) fn influence_add_unit(table: P, unit: P, x: c_long, y: c_long) {
    // SAFETY: the world's live influence table and a live unit
    unsafe { ee_sim::cp::ffi::ee_cp_influence_unit(*(table as *const *mut _), true, unit as u64, x as i32, y as i32) };
}

/// `ee_gfx_manager_clear(manager->mRust)` (`mRust` is EEEffectManager's only member).
pub(crate) fn clear_effects(manager: P) {
    // SAFETY: a live effect manager
    ee_render::gfx::ffi_manager::ee_gfx_manager_clear(unsafe { *(manager as *const *mut _) });
}

/// `&gContinentManager.mRecord` (its only member).
fn continents() -> *mut ee_sim::astar::cm::EeAStarCmRecord {
    std::ptr::addr_of_mut!(super::global_objects::gContinentManager).cast()
}

/// `ee_astar_cm_restore_loaded(&gContinentManager.mRecord)`.
pub(crate) fn continents_restore() {
    // SAFETY: the game's continent manager (Rust's storage)
    unsafe { ee_sim::astar::cm_restore::ee_astar_cm_restore_loaded(continents()) };
}

/// `gContinentManager.Clear(map)`.
pub(crate) fn continents_clear(map: P) {
    // SAFETY: as above; the world's map
    unsafe { ee_sim::astar::cm_inline::ee_astar_cm_clear_world(continents(), map as u64) };
}

/// `gWorld.mMap->mTerrainMesh->ReferenceTile(x, y)` (`dereference`: `DereferenceTile`).
pub(crate) fn mesh_reference_tile(x: c_long, y: c_long, dereference: bool) {
    // SAFETY: the world's live terrain mesh
    unsafe {
        ee_render::ge::tmobj::ee_ge_tm_tile_edit(
            super::rast::world_mesh().cast_mut(),
            x as c_ulong,
            y as c_ulong,
            u32::from(dereference),
            0,
        )
    };
}

/// `ee_ge_texman_dump(gTextureManager->mRust, file)` and `ee_ge_modman_dump(gModelManager->mRust, file)` (each
/// manager's first member is its Rust object).
pub(crate) fn dump_textures_and_models(file: P) {
    let textures = super::globals::get!(gTextureManager) as *const *mut _;
    let models = super::globals::get!(gModelManager) as *const *mut _;
    // SAFETY: the live managers (made at start-up); the dump's open file spec
    unsafe {
        ee_render::ge::texobj::ee_ge_texman_dump(*textures, file as *mut c_void);
        ee_render::ge::manobj::ee_ge_modman_dump(*models, file as *mut c_void);
    }
}

/// `upgrade->GetUnitClass()->mUnitType`.
pub(crate) fn upgrade_unit_type(upgrade: P) -> i64 {
    rec::uc(rec::stats_links(upgrade).mUnitClass as P).mUnitType as i64
}

/// `EEUpgradeHitPoints(upgrade, unit type, factor, player)`.
pub(crate) fn upgrade_hit_points(upgrade: P, unit_type: i64, factor: f32, player: P) {
    // SAFETY: the live upgrade and player
    unsafe {
        ee_units_ub_body(
            ee_sim::units::uu_body::EE_UNITS_UB_DO_UPGRADE_HIT_POINTS,
            upgrade as u64,
            player as u64,
            unit_type as c_long as i64,
            i64::from(factor.to_bits()),
            0,
        )
    };
}

/// `EEStartingResources::sTable[level]->mAmounts[index]`.
pub(crate) fn resource_level_amount(level: usize, index: usize) -> i64 {
    let r = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::StartingResources, level)
        as *const ee_data::tables::EeDataStartingResourcesFields;
    // SAFETY: the level's live record (the C++ dereferenced the same entry)
    unsafe { (*r).mAmounts[index] as i64 }
}

/// `gPhysics->GetRandom(min, max)`: an integer in [min, max] from one draw.
pub(crate) fn random_long(min: c_long, max: c_long) -> c_long {
    #[cfg(not(test))]
    {
        let physics = super::globals::get!(gPhysics) as *mut c_void;
        // SAFETY: the live physics
        unsafe { crate::rts::physics::ee_rts_physics_random_range(physics, min, max) }
    }
    #[cfg(test)]
    unreachable!("GetRandom({min}, {max}): no physics in the tests")
}

/// `gWorld.mPlayers[gPhysics->GetRandom(1, gWorld.mNumPlayers - 1)]`.
pub(crate) fn random_player() -> P {
    let count = rec::g_rts().mNumPlayers as c_long;
    rec::g_player(random_long(1, count - 1) as usize)
}

/// A random town of the player's (`ee_units_lists_at(player->mLists, EE_UNITS_LISTS_TOWNS, GetRandom(0, len - 1))`).
pub(crate) fn random_town(player: P) -> P {
    let len = player_op(player as u64, EE_UNITS_LISTS_TOWNS, ListOp::Len) as c_ulong as c_long;
    let index = random_long(0, len - 1) as c_ulong;
    player_op(player as u64, EE_UNITS_LISTS_TOWNS, ListOp::At(index as usize)) as P
}

/// `ee_cp_area_random_point(area)` as a `U2DPoint<long>`.
pub(crate) fn area_random_point(area: P) -> [c_long; 2] {
    // SAFETY: a live area
    let q = unsafe { ee_sim::cp::town_game::ee_cp_area_random_point(area as *mut c_void) };
    [q.mX, q.mY]
}

/// `gPathManager.Call(what)`: Reset (2), Clear (3), FreePaths (4), RequestPendingPaths (5).
pub(crate) fn path_manager_call(what: i32) {
    // SAFETY: the game's path manager (its Rust object is its first member)
    unsafe {
        let manager = *(std::ptr::addr_of!(super::global_objects::gPathManager)
            as *const *mut ee_sim::astar::pm::EePathManager);
        ee_sim::astar::pm::ee_path_manager_call_values(manager, what, 0, 0, std::ptr::null(), 0, std::ptr::null_mut());
    }
}

/// `gContinentManager.BuildRegions(map)`.
pub(crate) fn continents_build_regions(map: P) {
    // SAFETY: the game's continent manager; the world's map
    unsafe { ee_sim::astar::cm_inline::ee_astar_cm_build_regions_world(continents(), map as u64) };
}

/// `EEAIContinentManager::Shutdown()`.
pub(crate) fn continents_shutdown() {
    // SAFETY: the game's continent manager
    unsafe { ee_sim::astar::cm_passes::ee_astar_cm_shutdown(continents()) };
}

/// `gDoppelgangerManager.Release()`: each pool's statistics, then its release.
pub(crate) fn doppelgangers_release() {
    let null = std::ptr::null_mut();
    // SAFETY: the manager's own walk (no object)
    unsafe { ee_units_dm_dop(ee_sim::units::dm_dop::EE_UNITS_DM_DG_DO_MANAGER_RELEASE, null, null, null, null) };
}

/// `gWorld.mScenarioManager->Prepare()`.
pub(crate) fn scenario_prepare() {
    // SAFETY: the world's live scenario manager
    unsafe {
        ee_scenario_en_manager(rec::g_fields().mScenarioManager.cast(), ee_sim::scenario::entry::EE_SCENARIO_MN_PREPARE)
    };
}

/// `world->SetGameSpeed(speed)`: the speed, then the physics' timing.
pub(crate) fn set_game_speed(w: P, speed: f32) {
    rec::world_rts(w).mGameSpeed = speed;
    crate::physics::ee_physics_update_timing(super::globals::get!(gPhysics) as *mut c_void);
}

/// `ee_ge_texman_set_path(gTextureManager->mRust, gDataPath)` and the model manager's.
pub(crate) fn managers_set_path() {
    let textures = super::globals::get!(gTextureManager) as *const *mut _;
    let models = super::globals::get!(gModelManager) as *const *mut _;
    let path = super::globals::get!(gDataPath) as *mut c_void;
    // SAFETY: the live managers and data path
    unsafe {
        ee_render::ge::texobj::ee_ge_texman_set_path(*textures, path);
        ee_render::ge::manobj::ee_ge_modman_set_path(*models, path);
    }
}

/// An `EESoundObject`'s `GetSampleID()`.
pub(crate) fn sound_sample(sound: P) -> i64 {
    // SAFETY: a live sound object's member at the world layout's offset
    unsafe { *((sound + layout().sound_sample_id as usize) as *const c_ulong) as i64 }
}

/// A new `EEARust` of a kind (`EE_SCREENS_GA_*`) as its `EEAction*`, its record's fields set by `set`: the original
/// action classes are constructors over the one class (ee/EEARust.h).
fn action_new(kind: u32, set: impl FnOnce(&mut crate::screens::game_actions::EeScreensGaFields)) -> P {
    if cfg!(test) {
        let _ = &set; // no C++ in the tests: no action
        return 0;
    }
    // SAFETY: a new action
    let action = unsafe { ee_screenscpp_ga_new(kind) } as P;
    // SAFETY: the new action's record
    set(unsafe { &mut *crate::screens::actions::ga_fields(action) });
    action
}

/// `new EEARemovePlayer(player, exiting)`.
pub(crate) fn remove_player_action(player: u8, exiting: bool) -> P {
    action_new(crate::screens::game_actions::EE_SCREENS_GA_REMOVE_PLAYER, |f| {
        f.mPlayer = player;
        f.mIsExiting = exiting;
    })
}

/// `new EEABootClientFromCanceledGame(string id)`.
pub(crate) fn boot_client_action(string_id: c_long) -> P {
    action_new(crate::screens::game_actions::EE_SCREENS_GA_BOOT, |f| {
        f.mStringID = string_id as i32;
        f.mNoPop = false;
    })
}

/// `new EEAServerMigration`.
pub(crate) fn server_migration_action() -> P {
    action_new(crate::screens::game_actions::EE_SCREENS_GA_MIGRATION, |_| ())
}

/// `world->mLock->WriteLock()` (`lock`) or `WriteUnlock()`.
pub(crate) fn world_write_lock(w: P, lock: bool) {
    let l = rec::world_rts(w).mLock as *const ee_base::ts::EeTsLock;
    // SAFETY: the world's live lock
    unsafe {
        if lock {
            ee_base::ts::ee_ts_lock_write(l);
        } else {
            ee_base::ts::ee_ts_lock_write_unlock(l);
        }
    }
}

/// `world->mGhostUnitsLock->Enter()` (`enter`) or `Leave()`.
pub(crate) fn ghost_lock(w: P, enter: bool) {
    let section = rec::world(w).mGhostUnitsLock as *const ee_base::ts::EeTsSection;
    // SAFETY: the world's live section
    unsafe {
        if enter {
            ee_base::ts::ee_ts_section_enter(section);
        } else {
            ee_base::ts::ee_ts_section_leave(section);
        }
    }
}

/// `TSScheduler::CreateCriticalSection(world->mGhostUnitsLock)`.
pub(crate) fn ghost_lock_create(w: P) {
    rec::world(w).mGhostUnitsLock = ee_base::ts::ee_ts_section_new().cast();
}

/// `TSScheduler::DestroyCriticalSection(world->mGhostUnitsLock)` (the member keeps its value, as the C++).
pub(crate) fn ghost_lock_free(w: P) {
    // SAFETY: the world's section (NULL is ignored)
    unsafe { ee_base::ts::ee_ts_section_free(rec::world(w).mGhostUnitsLock.cast()) };
}

/// `gWorld.GetGameVariant()->GetFactor(unit type)` (screens civ_direct2.rs, absent from the test build).
pub(crate) fn variant_factor(unit_type: i64) -> f32 {
    #[cfg(not(test))]
    return crate::screens::civ_direct2::civh_variant_factor(unit_type);
    #[cfg(test)]
    unreachable!("the variant factor of {unit_type}: no game in the tests")
}
