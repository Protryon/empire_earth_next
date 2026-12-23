//! The game world's own bodies (was EEWorld.cpp, 0x137ba3..0x13e967): the game's setup from a game state
//! (`StartGame`, `CreatePlayers`, `AddComputerPlayers`), its tear-down (`Clear`, `RemoveAllUnits`, `Reset`), the
//! replacement of a player, the queued placements and the x-sorted unit list (`PlaceQueuedUnits`, `ResortUnit`), the
//! active lists' queues, the diplomacy and slot moves, the shared media, the time of day. Each
//! C++ call or member is a case of EEGameOps.cpp; EEWorld's methods forward here.
//!
//! The order of every call is the C++'s: the sight scope of the revealed map (TSGT), the load progress, the locks.

// the C++'s own casts (`long` and `unsigned long` are 32-bit here, 64-bit on LP64), literals, products and
// loops, kept as written
#![allow(
    clippy::unnecessary_cast,
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::neg_multiply,
    clippy::assign_op_pattern,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]
// the C++'s own tests, kept as written
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::bool_comparison, clippy::nonminimal_bool)]

use ee_base::error::checksum::ErrorChecksum;
use ee_base::math::types::Ge3DPoint;
#[cfg(test)]
use ee_base::math::{
    transform::RotationOrder,
    types::{GeTransformation, GeVector},
};
use ee_sim::ids::PlayerHandle;
use ee_sim::units::player_body as pb;

use super::{state::Start, P};

/// The per-player media the world loads and unloads, in the C++'s order: the foundations 1x1, 2x2, 3x3, 6x6 and
/// the airport's, the citizen and the female citizen.
const FOUNDATION_MEDIA: [i64; 7] = [0x136, 0x132, 0x133, 0x168, 0x2cd, 0x20, 0x1e0];
/// The shared effects LoadMedia loads, in its order (UnloadMedia's order is [`UNLOAD_EFFECTS`]).
const LOAD_EFFECTS: [i64; 8] = [0xb8, 0xb9, 0xba, 0xbc, 0x56, 0x60, 0x62, 0xd2];
const UNLOAD_EFFECTS: [i64; 8] = [0xb8, 0xb9, 0xba, 0xbc, 0x60, 0x62, 0xd2, 0x56];
/// `kSoundButton1`, `kSoundButton2`.
const BUTTON_SOUNDS: [i64; 2] = [0x207, 0x208];
/// The load progress steps (a unit-local .rdata block of the original).
const PROGRESS: [f32; 14] = [
    0.53333336, 0.56666666, 0.60000002, 0.63333333, 0.66666669, 0.69999999, 0.73333335, 0.76666665, 0.80000001,
    0.83333331, 0.86666667, 0.89999998, 0.93333334, 0.96666664,
];

// ---- the records

fn num_players(sim_world: &ee_sim::World) -> u32 {
    crate::gamecpp::records::world_rts(&sim_world.shared).mNumPlayers
}

fn player(i: u32, sim_world: &ee_sim::World) -> P {
    super::records::player_at(&sim_world.shared, i as usize)
}

/// `SetPlayer(index, player)` (RTSWorld's, rts world.rs; its FFI is absent from a test binary).
fn set_player(
    owner: &crate::sim_world::WorldCell,
    w: P,
    index: i32,
    player: P,
    binding: pb::TreeBinding,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::ids::TechTreeId> {
    #[cfg(not(test))]
    {
        crate::rts::world::ffi::set_player_direct(owner, w, index as usize, player, binding, sim_world)
    }
    #[cfg(test)]
    {
        let _ = (w, index);
        match binding {
            pb::TreeBinding::Keep => None,
            pb::TreeBinding::Bind => {
                let change = pb::InstallPlayer { slot: None, handle: PlayerHandle::from_u64(player as u64), binding };
                let (_, tree) = {
                    let world = &mut *sim_world;
                    change.install(world)
                };
                tree
            }
        }
    }
}

fn current(sim_world: &ee_sim::World) -> i32 {
    crate::gamecpp::records::world_fields(&sim_world.shared).mCurrentPlayer
}

fn media_loaded(sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::records::world_fields(&sim_world.shared).mMediaLoaded
}

fn map(sim_world: &ee_sim::World) -> P {
    crate::gamecpp::records::world_rts(&sim_world.shared).mMap as P
}

/// `gUserInterface->mRandomSeed = seed` (no interface: nothing to seed).
pub(super) fn set_ui_seed(seed: i32) {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        ui.set_seed(seed as u32);
    }
}

/// A map's `mSize` (`RTSMap`'s record).
fn map_size(m: P, sim_world: &ee_sim::World) -> i32 {
    // SAFETY: the live map's record
    super::map::rts(m, sim_world).mSize
}

/// A map's `mU19561C` (the players its visibility words are for).
fn map_players(m: P, sim_world: &ee_sim::World) -> i64 {
    // SAFETY: as map_size
    super::map::rts(m, sim_world).mU19561C as i64
}

fn unit_class(u: P, sim_world: &ee_sim::World) -> P {
    crate::gamecpp::records::unit_class(u, sim_world)
}

fn next_unit(u: P, sim_world: &ee_sim::World) -> P {
    crate::gamecpp::records::unit_next(u, sim_world)
}

fn tile_next(u: P, sim_world: &ee_sim::World) -> P {
    crate::gamecpp::records::unit_tile_next(u, sim_world)
}

/// The RTS world's and player's members (rts world.rs, units.rs; the tests run no host).
#[cfg(not(test))]
mod rts {
    use super::P;
    use crate::rts::world::ffi as world;

    /// `RTSWorld::Clear`: the players and the map deleted.
    pub fn clear(owner: &crate::sim_world::WorldCell, w: P, sim_world: &mut ee_sim::World) {
        world::clear_direct(owner, w, sim_world);
    }

    /// `RTSWorld::Reset`.
    pub fn reset(owner: &crate::sim_world::WorldCell, w: P, sim_world: &mut ee_sim::World) {
        world::reset_direct(owner, w, sim_world);
    }

    /// `RTSWorld::SetNumPlayers`.
    pub fn set_num_players(owner: &crate::sim_world::WorldCell, w: P, n: u32, sim_world: &mut ee_sim::World) {
        world::set_num_players_direct(owner, w, n, sim_world);
    }

    /// `EEPlayer::ReleasePendingUnits`.
    pub fn release_pending(owner: &crate::sim_world::WorldCell, pl: P, sim_world: &mut ee_sim::World) {
        if let Some(player) = ee_sim::ids::PlayerHandle::from_raw(pl) {
            ee_sim::units::player_units::release_pending_units(owner, player, sim_world);
        }
    }
}

#[cfg(test)]
mod rts {
    use super::P;
    pub fn clear(_: &crate::sim_world::WorldCell, _: P, _sim_world: &mut ee_sim::World) {
        panic!("no host in the tests")
    }
    pub fn reset(_: &crate::sim_world::WorldCell, _: P, _sim_world: &mut ee_sim::World) {
        panic!("no host in the tests")
    }
    pub fn set_num_players(_: &crate::sim_world::WorldCell, _: P, _: u32, _sim_world: &mut ee_sim::World) {
        panic!("no host in the tests")
    }
    pub fn release_pending(_: &crate::sim_world::WorldCell, _: P, _sim_world: &mut ee_sim::World) {
        panic!("no host in the tests")
    }
}

use rts::release_pending as rts_release_pending;

fn progress(step: usize) {
    crate::ui_runtime::ui_objects::ui_set_load_progress(PROGRESS[step - 16]);
}

fn load_foundations(owner: &dyn ee_sim::world::game_hooks::GameWorld, pl: P, sim_world: &mut ee_sim::World) {
    for t in FOUNDATION_MEDIA {
        super::pl_upgrade_media(owner, pl, t as usize, true, 0x7f, sim_world);
    }
}

fn unload_foundations(owner: &dyn ee_sim::world::game_hooks::GameWorld, pl: P, sim_world: &mut ee_sim::World) {
    for t in FOUNDATION_MEDIA {
        super::pl_upgrade_media(owner, pl, t as usize, false, 0, sim_world);
    }
}

/// The queued placements' units dereferenced and the queue emptied.
fn drop_queued(owner: &dyn ee_sim::world::game_hooks::GameWorld, sim_world: &mut ee_sim::World) {
    for (u, _) in ee_sim::units::placement::take_queued(sim_world) {
        super::unit_dereference(owner, u as P, sim_world);
    }
}

/// The player's units' media and, for a built land building, its class's buttons.
fn load_unit_media(
    owner: &crate::sim_world::WorldCell,
    pl: P,
    button_player_of_unit: bool,
    sim_world: &mut ee_sim::World,
) {
    let mut u = super::records::with_player(pl, |p| p.objects.mFirstUnit, sim_world).raw();
    while u != 0 {
        ee_sim::units::unit_calls::game::load_media(owner, u as u64, super::is_foundation(u, sim_world), sim_world);
        let class = unit_class(u, sim_world);
        if ee_sim::units::cls_dispatch::class_is_land_building(ee_sim::ids::UnitClassHandle::from_raw(class), sim_world)
        {
            let buttons = super::records::read_unit_in(
                super::records::UnitKey::Handle(u),
                |world, unit| {
                    if !world.units().get(unit.unit.mComplexUnit?)?.complex.mIsBuilt {
                        return None;
                    }
                    let owner = if button_player_of_unit {
                        unit.rts.mPlayer.map_or(0, |id| world.player_handle(id) as P)
                    } else {
                        pl
                    };
                    Some((owner, world.class(unit.unit.mUnitClass?)?.fields.mUnitType as i32))
                },
                sim_world,
            );
            if let Some((player, kind)) = buttons {
                super::player_class_media(
                    owner,
                    player,
                    kind,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
                    sim_world,
                );
            }
        }
        u = next_unit(u, sim_world);
    }
}

// ---- EEWorld

/// The ctor's members (the world layout registered first; the ghost lock made; the statistics reset).
pub fn init(sim_world: &mut ee_sim::World) {
    super::fx_world::register_gfx_layout();
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mWindYaw = 0.0;
        r.mEffectManager = 0;
        r.mUB80 = 0;
        r.mEnvironmentManager = 0;
        r.mCalamityHelper = 0;
    });
    set_time_of_day(0.35, sim_world);
    for i in 0..10 {
        crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mUB30[i] = 1);
    }
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mSavedGameSpeed = 0.0;
        r.mUB58 = 2;
        r.mCurrentPlayer = 0;
        r.mNumberOfWondersToWin = 1;
        r.mScenarioManager = 0;
        r.mGameScreenActive = false;
        r.mMaxPlayers = 3;
        r.mLoadingSavedGame = false;
        r.mUnitImprovementsAllowed = true;
        r.mCheatsEnabled = true;
        r.mTeamsLocked = false;
        r.mClearing = false;
        r.mStartTime = 0;
        r.mLagStatus = 0;
        r.mLoadingPlayerMedia = false;
        r.mUserPaused = false;
        r.mUsingCarbon = false;
        r.mInCinematic = false;
        r.mShowCollisionSpheres = false;
        r.mBB9D = true;
        r.mMediaLoaded = false;
    });
    sim_world.stats_history = Default::default();
}

/// `EEPlayer::SetGameResult(long)` (exported under its MSVC name on Windows x64 for `tools/harness/no_human_defeat.py`).
///
/// # Safety
/// `player` must be a live `EEPlayer` pointer.
///
/// cbindgen:ignore
#[cfg_attr(all(windows, target_arch = "x86_64"), expect(unsafe_code, reason = "legacy harness symbol"))]
#[cfg_attr(all(windows, target_arch = "x86_64"), export_name = "?SetGameResult@EEPlayer@@QEAAXJ@Z")]
#[inline(never)]
pub fn set_player_game_result(
    player: P,
    state: i32,
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) {
    let Some(player) = PlayerHandle::from_raw(player) else { return };
    finish_result(world_cell, ee_sim::units::game_over::SeatResult::set(player, state), sim_world);
}

pub(crate) fn finish_result(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    mut result: ee_sim::units::game_over::SeatResult,
    sim_world: &mut ee_sim::World,
) {
    while let Some(next) = result.advance(sim_world) {
        result = next;
    }
}

/// `gWorld.Clear()` (game core 24: was the hosts' `WorldClear` cases).
pub fn clear_g_world(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    world_clear(owner, super::records::world_handle(&sim_world.shared), sim_world);
}

/// EEWorld::Clear: tears down the current game (the end statistics, the media, every unit, ghost, effect, calamity
/// and manager, the minimap and active lists; campaign games back to the campaign screen).
fn world_clear(owner: &crate::sim_world::WorldCell, w: P, sim_world: &mut ee_sim::World) {
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mClearing = true);
    // ids resolve to the old world's units while it is torn down (a reload has loaded its units already)
    let (session, class_count) = {
        let world = &mut *sim_world;
        ee_sim::units::ffi::set_clearing_in(world, true)
    };
    if !ee_base::util::system::shutdown_in_progress() && map(sim_world) != 0 {
        super::world_stats::record_statistics(w, sim_world);
        let picker_guard = super::picker::lock_default();
        crate::gamecpp::sim_calls::picker_reset(owner);
        drop(picker_guard);
    }
    if crate::ui_runtime::ui_objects::ready_manager().is_some() && super::editor_form() != 0 {
        super::ui_editor_clear_selection(sim_world);
    }
    if super::wstr::len(
        w + core::mem::offset_of!(super::global_objects::WorldM, mGameOptions)
            + super::global_objects::OPT_CAMPAIGN_NAME,
    ) > 0
        && crate::gamecpp::records::world_options(w).mCampaignChecksum > 0
        && !crate::gamecpp::records::world_fields(&sim_world.shared).mLoadingSavedGame
    {
        super::startup::update_data_paths(sim_world);
    }
    world_unload_media(owner, &session.environment, sim_world);
    {
        let _guard = owner.ghost_section.lock();
        clear_ghosts(owner, sim_world);
    }
    let env = crate::gamecpp::records::world_fields(&sim_world.shared).mEnvironmentManager as P;
    if env != 0 {
        super::weather::set_weather(owner, env, false, sim_world);
        delete_environment(owner, sim_world);
        crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mEnvironmentManager = 0);
    }
    super::app_direct::path_manager_call(4, sim_world, owner);
    let effects = crate::gamecpp::records::world_fields(&sim_world.shared).mEffectManager as P;
    if effects != 0 {
        super::app_direct::clear_effects(effects, sim_world);
    }
    world_remove_all_units(owner, sim_world);
    crate::gamecpp::sim_calls::ae_clear(owner, true, sim_world);
    super::app_direct_ops::w_delete_scenario(owner, sim_world);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mScenarioManager = 0);
    ee_sim::app::teams_ffi::clear_in(sim_world);
    if sim_world.calamity_classes.loaded() {
        super::calamity_objects::calamity_destroy_all(owner, &session.environment, sim_world);
    }
    let n = num_players(sim_world);
    for i in 1..n {
        let pi = player(i, sim_world);
        if pi == 0 || super::records::with_player(pi, |p| p.fields.mHackUnitClass, sim_world) as usize >= class_count {
            continue;
        }
        for j in 1..n {
            let pj = player(j, sim_world);
            if pj != 0 {
                let hack =
                    super::records::with_player(player(i, sim_world), |p| p.fields.mHackUnitClass, sim_world) as i64;
                super::player_class_media(
                    owner,
                    pj,
                    hack as i32,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                    sim_world,
                );
                let hack =
                    super::records::with_player(player(i, sim_world), |p| p.fields.mHackUnitClass, sim_world) as i64;
                super::player_class_media(
                    owner,
                    pj,
                    hack as i32,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS,
                    sim_world,
                );
            }
        }
        // kNoUnitClass
        super::records::with_player_mut(player(i, sim_world), |p| p.fields.mHackUnitClass = 0xffff_ffff, sim_world);
    }
    rts::clear(owner, w, sim_world);
    if crate::ui_runtime::ui_objects::ui().is_some() {
        ui_post_update_background();
    }
    super::startup::stop_sounds();
    crate::rts::minimap::remove(&owner.minimap, sim_world);
    super::app_direct::path_manager_call(2, sim_world, owner);
    session.local_player_out.store(false, std::sync::atomic::Ordering::Release);
    reset_active(owner, ee_sim::app::active::ActiveReset::default(), sim_world);
    set_calamity_helper(owner, 0, sim_world);
    sim_world.clear_influence_table();
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mLagStatus = 0;
    });
    if let Some(sm) = ee_audio::sound::managerobj::current() {
        sm.set_muted(false);
    }
    crate::civilization::civ_whole::free_editable();
    ({
        let world = &mut *sim_world;
        ee_sim::units::ffi::set_clearing_in(world, false)
    });
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mClearing = false);
}

/// EEWorld::RestartUnits (`on`) and RefreshUnits: every unit's sight on (off), the local player's terrain refreshed.
pub fn sight_all(owner: &crate::sim_world::WorldCell, on: bool, sim_world: &mut ee_sim::World) {
    let mut u = super::records::read_unit_in(
        super::records::UnitKey::FirstPlaced,
        |_, unit| Some(unit.as_handle() as P),
        sim_world,
    )
    .unwrap_or_default();
    while u != 0 {
        ee_sim::units::unit_calls::game::sight_here_in(owner, u as u64, on, sim_world);
        u = tile_next(u, sim_world);
    }
    if let Some(player) = PlayerHandle::from_raw(super::records::current_player_in(&sim_world.shared)) {
        pb::refresh_terrain_visibility(sim_world, player);
    }
}

/// The civilization's effects (including game-owned media) must run before
/// any player repairs. Failed upgrades do not abort pointer repair.
fn repair_loaded_player(
    owner: &crate::sim_world::WorldCell,
    player: PlayerHandle,
    roster: &mut pb::RosterRepair,
    sim_world: &mut ee_sim::World,
) {
    crate::civilization::reapply_purchased(owner, player.raw_u64(), sim_world);
    use ee_sim::units::player_body::game::{LoadedPlayerRepair, RepairProgress};
    let mut repair = LoadedPlayerRepair::new(owner, player, roster);
    loop {
        let step = {
            let world = &mut *sim_world;
            repair.advance(world)
        };
        match step.resume(sim_world) {
            RepairProgress::Continue => {}
            RepairProgress::Diagnostic(text) => {
                ee_base::error::debug_out(text.as_bytes());
            }
            RepairProgress::Blink => {
                #[cfg(not(test))]
                crate::civilization::civ_whole_ffi::ee_screens_cb_set_blinking(true, sim_world);
            }
            RepairProgress::Done => break,
        }
    }
}

/// EEWorld::ReplacePlayer: a human player copied from the player by a save and load replaces it; the old player's
/// units killed, its alliances, pending units and media moved to the copy.
fn world_replace_player(
    owner: &crate::sim_world::WorldCell,
    w: P,
    index: u32,
    (major, minor): (u32, u32),
    map_handle: u64,
    sim_world: &mut ee_sim::World,
) {
    let memory = super::persistent::MemFile::new(1000, 1);
    let file = memory.handle();
    let old = player(index, sim_world);
    ee_sim::units::placement::flush_in(owner, sim_world);
    let new = super::player_alloc::new(owner, super::player_alloc::NewKind::Human, 0, 0, sim_world);
    let [replaced, replacement] = [old, new].map(|player| PlayerHandle::from_raw(player).expect("replaced player"));
    super::player_archive::save_base(
        owner,
        replaced,
        ee_sim::units::player_save::SaveFile {
            file,
            major,
            minor,
            source: ee_sim::save_versions::LoadSource::SavedGame,
        },
        sim_world,
    );
    super::mem_file_rewind(memory.handle());
    super::player_archive::load_base(
        owner,
        replacement,
        ee_sim::units::player_save::SaveFile {
            file,
            major,
            minor,
            source: ee_sim::save_versions::LoadSource::SavedGame,
        },
        sim_world,
    );
    ee_sim::units::player_roster::kill_all(owner, replaced, sim_world);
    drop_queued(owner, sim_world);
    let players: Vec<_> =
        (0..num_players(sim_world)).filter_map(|i| PlayerHandle::from_raw(player(i, sim_world))).collect();
    ee_sim::units::player_lists::transfer_allies(sim_world, &players, replaced, replacement);
    if !media_loaded(sim_world) && super::records::player_rts(old, sim_world).mPlayerID > 0 {
        unload_foundations(owner, old, sim_world);
    }
    let tech = set_player(owner, w, index as i32, new, pb::TreeBinding::Bind, sim_world);
    let tree = ee_sim::tech::nodes::BoundTree::live(&owner.shared(), tech.expect("replacement technology tree"));
    let mut pending = ee_sim::units::player_units::PlayerStartup::new(replacement, tree, None);
    ({
        let world = &mut *sim_world;
        pending.resume_in(world, map_handle, false)
    });
    rts_release_pending(owner, new, sim_world);
    #[cfg(not(test))]
    pending.apply_saved(owner, super::records::world_fields(&sim_world.shared).mLoadingSavedGame, sim_world);
    if !media_loaded(sim_world) && super::records::player_rts(new, sim_world).mPlayerID > 0 {
        load_foundations(owner, new, sim_world);
    }
    load_unit_media(owner, new, true, sim_world);
    repair_loaded_player(owner, replacement, &mut pb::RosterRepair::individual((major, minor)), sim_world);
}

/// EEWorld::RemoveAllUnits: every player's units (pending ones included) killed and removed, the queued placements
/// dropped, the unit list emptied.
fn world_remove_all_units(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let mut was_clear = false;
    if !crate::gamecpp::records::world_fields(&sim_world.shared).mClearing {
        crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mClearing = true);
        was_clear = true;
    }
    let count = num_players(sim_world);
    for n in 0..count {
        let pl = player(n, sim_world);
        let Some(handle) = PlayerHandle::from_raw(pl) else { continue };
        super::app_direct_ops::pl_add_pending_units(owner, pl, false, true, sim_world);
        ee_sim::units::player_roster::kill_all(owner, handle, sim_world);
    }
    drop_queued(owner, sim_world);
    ee_sim::units::placement::reset_in(sim_world);
    if was_clear {
        crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mClearing = false);
    }
}

/// EEWorld::ClearGhostUnits: every ghost unit deleted, under the ghost lock.
pub fn clear_ghosts(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let _world = super::WorldReadGuard::acquire();
    if ee_sim::app::ghosts::count_in(sim_world) != 0 {
        let _guard = owner.ghost_section.lock();
        super::ghost_preview::clear_locked(owner, sim_world);
    }
}

/// EEWorld::SetDiplomaticStance: the stance; the teams joined when the alliance becomes mutual, split when a mutual
/// alliance ends.
pub fn set_stance(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    id: u32,
    other: i32,
    stance: i32,
    sim_world: &mut ee_sim::World,
) {
    let [Some(player), Some(target)] = [id, other as u32].map(|slot| PlayerHandle::from_raw(player(slot, sim_world)))
    else {
        return;
    };
    ee_sim::units::player_diplomacy::WorldStance {
        ids: [id, other as u32],
        players: [player, target],
        stance: stance as u32,
        map: map(sim_world) != 0,
    }
    .apply_with_redraw(owner, super::minimap::ee_gamecpp_minimap_redraw, sim_world);
}

/// EEWorld::RebuildTeams' stances after the teams: Gaia and every player at war with each other.
pub fn gaia_stances(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let gaia = player(0, sim_world);
    for k in 1..num_players(sim_world) {
        super::app_direct::set_stance(owner, gaia, player(k, sim_world), 1, map(sim_world) != 0, sim_world);
    }
    for m in 1..num_players(sim_world) {
        if player(m, sim_world) != 0 {
            super::app_direct::set_stance(
                owner,
                player(m, sim_world),
                player(0, sim_world),
                1,
                map(sim_world) != 0,
                sim_world,
            );
        }
    }
}

/// EEWorld::DumpMedia: every loaded medium to the file (the leaks too when asked).
pub fn dump_media(
    owner: &crate::sim_world::WorldCell,
    file: ee_base::fs::FileHandle,
    leaks: bool,
    sim_world: &mut ee_sim::World,
) {
    let (report, effects) = {
        let world = &*sim_world;
        let players = (0..num_players(sim_world)).map(|i| player(i, sim_world) as u64);
        (ee_sim::units::player_rest::MediaReport::capture(world, players, leaks), world.shared.graphic_effects.clone())
    };
    for player in report.players {
        if let Some(row) = player {
            row.write(|bytes| crate::preload_media::print(file, bytes));
        }
        dump_file_bytes(file, b"\n\n", sim_world);
    }
    crate::preload_media::dump_effect_ids(file, &effects);
    crate::preload_media::dump_graphic_objects(file);
    crate::preload_media::dump_sounds(file);
    super::db_media::button_dump(file, sim_world);
    super::db_media::terrain_dump(file, sim_world);
    super::app_direct::dump_models(owner, file);
    if leaks {
        super::unit_complex_host::dump_unit_leaks(file, report.leaks);
        dump_file_bytes(file, b"REFERENCE COUNTED MEMORY LEAKS\n\n", sim_world);
    }
}

/// EEWorld::RemovePlayerFromGame: the player out of the game (out, off its teams, the map revealed but for a lost
/// scenario, its end time, any cinematic ended; the local player's minimap redrawn).
/// The legacy harness's --no-human-defeat guard breaks at its entry (tools/harness/no_human_defeat.py OUT_SYMBOL).
#[inline(never)]
pub fn ee_gamecpp_world_remove_player(
    owner: &crate::sim_world::WorldCell,
    won: bool,
    id: u32,
    sim_world: &mut ee_sim::World,
) {
    let w = super::records::world_handle(&sim_world.shared);
    let removed = {
        let arena = &mut *sim_world;
        let pl = player(id, arena);
        let departure = ee_sim::units::player_diplomacy::Departure::Finished {
            won,
            local: id as i32 == current(arena),
            scenario: crate::gamecpp::records::world_options(w).mIsScenarioGame,
            time: if owner.try_physics().is_none() { 0 } else { arena.saved_physics().mGameTime as u32 },
        };
        PlayerHandle::from_raw(pl).is_some_and(|player| departure.record(arena, player, id)).then_some(pl)
    };
    if let Some(pl) = removed {
        mark_options_out(id, sim_world);
        notify_departure(owner, pl, sim_world);
    }
}

/// The simulation already removed the seat. Mirror the departure in the
/// game's saved options before any cinematic or minimap callbacks.
pub(crate) fn publish_departure(
    owner: &crate::sim_world::WorldCell,
    id: u32,
    player: u64,
    sim_world: &mut ee_sim::World,
) {
    mark_options_out(id, sim_world);
    notify_departure(owner, player as P, sim_world);
}

fn notify_departure(owner: &crate::sim_world::WorldCell, pl: P, sim_world: &mut ee_sim::World) {
    direct::end_cinematic(owner, sim_world);
    if pl == player(current(sim_world) as u32, sim_world) {
        local_player_out(sim_world);
    }
}

pub(super) fn local_player_out(sim_world: &mut ee_sim::World) {
    super::minimap::ee_gamecpp_minimap_redraw(sim_world);
    sim_world.shared.local_player_out.store(true, std::sync::atomic::Ordering::Release);
}

/// EEWorld::AddComputerPlayers: the empty slots after the state's players filled with computer players in unused
/// colours and 999,999 of each resource (the scenario editor), their foundation media loaded.
fn world_add_computers(owner: &crate::sim_world::WorldCell, w: P, _st: P, sim_world: &mut ee_sim::World) {
    let name = super::str_new();
    let mut used = [false; 17];
    let mut i: u32 = 0;
    while (i as usize) < super::state::players_len() {
        for c in 0..=16usize {
            let col = crate::gamecpp::database::data().player_color(c as usize, 0);
            let pl_c = super::records::with_player(player(i, sim_world), |p| p.objects.mColor, sim_world);
            if col[0] == pl_c.red && col[1] == pl_c.green && col[2] == pl_c.blue {
                used[c] = true;
                break;
            }
        }
        i += 1;
    }
    let mut i = super::state::players_len() as u32;
    while i <= 16 {
        if player(i, sim_world) != 0 {
            i += 1;
            continue;
        }
        super::wstr::resource(name, ee_base::string_ids::IDS_COMPUTER as i64);
        let pl = super::player_alloc::new(owner, super::player_alloc::NewKind::Computer, name, i as u32, sim_world);
        for c in 0..=16usize {
            if used[c] {
                continue;
            }
            super::set_player_color(pl, c as usize, sim_world);
            used[c] = true;
            break;
        }
        if let Some(player) = PlayerHandle::from_raw(pl) {
            ee_sim::units::player_rest::set_all_resources(sim_world, player, 999999);
        }
        set_player(owner, w, i as i32, pl, pb::TreeBinding::Keep, sim_world);
        if media_loaded(sim_world) || i == 0 {
            i += 1;
            continue;
        }
        load_foundations(owner, pl, sim_world);
        i += 1;
    }
    super::str_free(name);
}

/// An .ees saved during a campaign still carries the scenario's load type.
/// Only fresh starts may discard script memory restored from the archive.
fn fresh_engines(start: Start, load_type: u32) -> bool {
    !matches!(start, Start::Loaded(ee_sim::save_versions::LoadSource::SavedGame)) && matches!(load_type, 1 | 3 | 4)
}

/// The computer players' AI from the game options' engine choices: a scenario's, a campaign's or the scenario editor's
/// seats play the choice the game options hold (the editor's player tab writes it there), resolved from the seed and
/// the slot when it asks for Random. A saved game keeps the AI of its own loaded state; every other seat starts its
/// AI fresh (a scenario file can carry the state of the editor's previous test).
pub(crate) fn apply_engines(
    owner: &crate::sim_world::WorldCell,
    seed: u32,
    start: Start,
    sim_world: &mut ee_sim::World,
) {
    let w = super::records::world_handle(&sim_world.shared);
    let load_type = crate::gamecpp::records::world_options(w).mLoadType;
    if !fresh_engines(start, load_type) {
        return;
    }
    let opt = crate::gamecpp::records::world_options_ptr(w);
    for i in 1..num_players(sim_world) {
        let pl = player(i, sim_world);
        let Some(cp) = ee_sim::ai::CpHandle::resolve(sim_world, pl as u64) else {
            continue;
        };
        // the options' slot is the seat's player id less one (the editor's player rows and the lobby use it so)
        let id = super::records::player_rts(pl, sim_world).mPlayerID as u64;
        if id == 0 || id > 16 {
            continue;
        }
        let slot = super::global_objects::opt_slot(opt, (id - 1) as u32);
        // SAFETY: a live game options slot
        let choice = crate::gamecpp::records::options_player(slot).mEngine;
        let picked =
            crate::cp_engine::ee_cp_engine_resolve(&sim_world.shared.log, choice as u64, u64::from(seed), id - 1, id);
        crate::ai_host::engine_set_fresh(owner, cp, picked, sim_world);
    }
}

/// The teams of the state (StartGame's), or the teams rebuilt.
fn start_teams(owner: &crate::sim_world::WorldCell, teams: ee_sim::app::teams::Teams, sim_world: &mut ee_sim::World) {
    if !teams.is_empty() {
        ee_sim::app::teams_ffi::append_in(sim_world, teams);
        let mut i = num_players(sim_world);
        while i <= 16 {
            if player(i, sim_world) == 0 {
                ({
                    let world = &mut *sim_world;
                    ee_sim::app::teams_ffi::remove_player_in(world, i)
                });
            }
            i += 1;
        }
    } else {
        let players = num_players(sim_world);
        ({
            let world = &mut *sim_world;
            ee_sim::app::teams_ffi::rebuild_in(world, players)
        });
        gaia_stances(owner, sim_world);
    }
}

/// EEWorld::StartGame: the world set up from a game state (map, players, teams, local player, camera, sight,
/// minimap, calamities, music, media), the load progress reported; in multiplayer the local player found by name.
pub(crate) fn start_game(
    owner: &'static crate::sim_world::WorldCell,
    state: super::state::StagedGame,
    launch: super::state::Launch,
    sim_world: &mut ee_sim::World,
) {
    let (w, st) = (super::records::world_handle(&sim_world.shared), state.address());
    let _simulating = crate::mods::running::Simulating::begin();
    crate::mods::running::install(owner, sim_world);
    let mut local: u32 = 0;
    let loaded = crate::gamecpp::records::state_record(st).mIsLoadedGame;
    let mut moved = false;
    sim_world.stats_history = Default::default();
    // SAFETY: the state's lock, made by its constructor
    super::ts_lock(crate::gamecpp::records::state_record(st).mLock as P).read_lock();
    crate::ui_runtime::ui_objects::ui_set_load_progress(0.5);
    super::options::assign(
        owner,
        super::records::world_options_ptr(w),
        super::records::state_options_ptr(super::global_objects::state()),
        sim_world,
    );
    ee_sim::units::uu_cases::set_sight_updates_in(owner, false, sim_world);
    let map_seed = crate::gamecpp::records::state_record(st).mRandomSeed;
    set_ui_seed(map_seed);
    super::world_set_map(owner, w, crate::gamecpp::records::state_record(st).mMap as P, sim_world);
    super::render_object::release_scene(owner, sim_world);
    super::app_direct_ops::w_set_effect_manager(
        crate::gamecpp::records::state_record(st).mEffectManager as P,
        sim_world,
    );
    install_roster_size(owner, st, sim_world);
    progress(16);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mInCinematic = false;
        r.mSavedGameSpeed = 0.0;
        r.mMaxPlayers = crate::gamecpp::records::state_record(st).mNumPlayersMade;
    });
    // New games stage zeros. A loaded state must not overwrite the running
    // game's counters until this point, after the old world has been cleared.
    let ids = ee_sim::units::player_areas::AreaIds {
        town: crate::gamecpp::records::state_record(st).mTownIDCounter,
        herd: crate::gamecpp::records::state_record(st).mHerdIDCounter as u16,
    };
    // Keep the pending continent block through map initialization.
    let (saved_regions, session) = {
        let world = &mut *sim_world;
        world.set_ai_seed(map_seed as u32);
        world.area_ids = ids;
        let regions = if loaded { ee_sim::astar::cm_file::take_regions(world) } else { None };
        (regions, world.shared.clone())
    };
    let environment = &session.environment;
    sim_world.create_influence_table();
    progress(17);
    if crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::NumHumanPlayers) > 1 {
        let mut i: u32 = 0;
        while (i as usize) < super::state::players_len() {
            if !super::app_direct_ops::st_player_is_local_name(super::state::player(i as usize), sim_world) {
                i += 1;
                continue;
            }
            local = i;
            if crate::gamecpp::records::state_record(st).mLocalPlayer != i as i32 {
                moved = true;
            }
            break;
        }
    } else {
        local = crate::gamecpp::records::state_record(st).mLocalPlayer as u32;
    }
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mCurrentPlayer = local as i32);
    crate::gamecpp::net::global().set(ee_net::net::ffi_comms::EeNetCommsField::PlayerNumber, local as u32);
    set_population_limit(owner, crate::gamecpp::records::state_options(st).mUnitLimit as u32, sim_world);
    progress(18);
    super::app_direct::continents_clear(owner, map(sim_world), sim_world);
    progress(19);
    super::app_direct_ops::w_create_minimap(&owner.minimap, sim_world);
    progress(20);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mUsingCarbon = crate::gamecpp::records::state_record(st).mUsingCarbon
    });
    ee_sim::ai::next_game::trace::ee_ai_new_game(sim_world);
    world_create_players(owner, w, st, sim_world);
    progress(21);
    install_roster_size(owner, st, sim_world);
    for i in 0..num_players(sim_world) {
        crate::civilization::ee_gamecpp_civ_apply_deferred(owner, player(i, sim_world) as u64, sim_world);
    }
    // a scenario's, a campaign's or the scenario editor's seats play the AI the game options name
    apply_engines(owner, map_seed as u32, launch.start, sim_world);
    ee_sim::ai::next_game::schedule::collect_computer_players(sim_world);
    progress(22);
    start_teams(owner, launch.teams, sim_world);
    let victory = crate::gamecpp::records::state_options(st);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mNumberOfWondersToWin = victory.mWondersForVictory;
        r.mVictoryEnabled = victory.mVictory;
    });
    set_time_of_day(crate::gamecpp::records::state_record(st).mTimeOfDay, sim_world);
    super::app_direct::set_game_speed(
        owner,
        &session,
        ee_sim::netmsg::bodies::GameSpeed(crate::gamecpp::records::state_record(st).mGameSpeed),
        sim_world,
    );
    let observer =
        super::records::player_rts(super::records::current_player_in(&sim_world.shared), sim_world).mObserverMode;
    session.local_player_out.store(observer, std::sync::atomic::Ordering::Release);
    // the owning setters (SetScenarioManager 0x13a237, SetEnvironmentManager 0x13c1e3): the old one deleted
    super::app_direct_ops::w_delete_scenario(owner, sim_world);
    let state = crate::gamecpp::records::state_record(st);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mScenarioManager = state.mScenarioManager);
    delete_environment(owner, sim_world);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mEnvironmentManager = state.mEnvironmentManager
    });
    super::weather::install_manager(
        owner,
        crate::gamecpp::records::world_fields(&sim_world.shared).mEnvironmentManager as P,
        sim_world,
    );
    let options = crate::gamecpp::records::state_options(st);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mTeamsLocked = options.mLockTeams;
        r.mUnitImprovementsAllowed = state.mUnitImprovementsAllowed;
        r.mCheatsEnabled = options.mCheatCodes;
    });
    let mut camera = super::camera_io::CameraIoHost::new(sim_world, owner, &owner.camera);
    camera.reset_for_start(sim_world);
    if moved == true {
        let width = map_size(map(sim_world), sim_world);
        let height = map_size(map(sim_world), sim_world);
        let center = Ge3DPoint::new(width as f32 * 0.5, height as f32 * 0.5, 0.0);
        camera.set_location(center, true, true, sim_world);
    } else {
        // SAFETY: the state's record
        let center = crate::gamecpp::records::state_record(st).mMapCenter;
        camera.set_location(center, false, true, sim_world);
    }
    camera.set_changed();
    super::state::ee_gamecpp_state_repair_restorables(owner, sim_world);
    progress(23);
    ee_sim::units::uu_cases::set_sight_updates_in(owner, true, sim_world);
    if loaded {
        let checksum = super::records::with_state_checksum(st, ErrorChecksum::clone);
        super::utilities::report_load_failure(c"Game loaded.", false, Some(&checksum), sim_world);
    } else {
        super::utilities::report_load_failure(c"Game initialized.", false, None, sim_world);
    }
    if num_players(sim_world) as i64 != map_players(map(sim_world), sim_world) {
        super::map::map_set_player_count(map(sim_world), num_players(sim_world) as u32, sim_world);
    }
    if crate::gamecpp::records::state_record(st).mRevealMap == true {
        crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
            ee_sim::app::sight_capture::whole(
                scope.token(),
                Some(&session.recording),
                ee_sim::app::sight_capture::Sight::Reveal,
                0,
                sim_world,
                |sim_world| {
                    let mut y: i32 = 0;
                    while (y as i64) < map_size(map(sim_world), sim_world) as i64 {
                        let mut x: i32 = 0;
                        while (x as i64) < map_size(map(sim_world), sim_world) as i64 {
                            let tile = crate::gamecpp::map::map_tile(
                                crate::gamecpp::map::map_in(sim_world),
                                x as i64,
                                y as i64,
                                sim_world,
                            );
                            if tile == 0 {
                                x += 1;
                                continue;
                            }
                            super::app_direct::mesh_reference_tile(sim_world, x, y, false);
                            super::app_direct::mesh_reference_tile(sim_world, x, y, true);
                            for p in 1..num_players(sim_world) {
                                use ee_sim::units::tile_sight_host as ts;
                                let pl = player(p, sim_world) as u64;
                                ts::player_sight_in(owner, pl, tile as u64, [x, y], false, true, sim_world);
                                ts::player_sight_in(owner, pl, tile as u64, [x, y], false, false, sim_world);
                            }
                            x += 1;
                        }
                        y += 1;
                    }
                },
            )
        });
    }
    sight_all(owner, true, sim_world);
    super::minimap::ee_gamecpp_minimap_redraw_all(sim_world);
    super::minimap::ee_gamecpp_minimap_redraw(sim_world);
    progress(24);
    if let Some(block) = saved_regions {
        super::app_direct::continents_restore(owner, &block, sim_world); // port (0.263): the saved regions (it builds them itself if it cannot read them)
    } else {
        super::app_direct::continents_build_regions(owner, map(sim_world), sim_world);
    }
    super::app_direct::path_manager_call(2, sim_world, owner);
    progress(25);
    if (crate::gamecpp::records::world_fields(&sim_world.shared).mEnvironmentManager as P) != 0 {
        let enabled =
            super::records::with_settings(|s| s.mDisplayWeatherEffects) && !super::cheats::multiplayer_session();
        super::weather::set_weather(
            owner,
            crate::gamecpp::records::world_fields(&sim_world.shared).mEnvironmentManager as P,
            enabled,
            sim_world,
        );
    }
    set_calamity_helper(owner, crate::gamecpp::records::state_record(st).mCalamityHelper as P, sim_world);
    // The loaded casts are installed outside the chunk's lock: installing reaches the world.
    let helper = crate::gamecpp::records::world_fields(&sim_world.shared).mCalamityHelper as P;
    let loaded = super::persist_parts::with_pch(helper, |c| {
        c.owner = Some(environment.clone());
        c.calamities.take()
    });
    if let Some(mut list) = loaded {
        list.install(owner, &environment.calamities, sim_world);
        super::persist_parts::with_pch(helper, |c| c.calamities = Some(list));
    }
    progress(26);
    super::ts_lock(crate::gamecpp::records::state_record(st).mLock as P).read_unlock();
    super::music_io::request_intensity(1);
    #[cfg(not(test))]
    super::music_io::request_start();
    super::ambient_io::game_set_enabled_by_preference();
    super::ambient_io::game_restart();
    // Complete scene setup before releasing the startup writer. The LAN
    // load response can immediately take that writer and wait for a graphics
    // pause. A queued scene edit ahead of the pause would need the same writer.
    super::render_object::initialise_scene(owner, &owner.camera);
    let picker_guard = super::picker::lock_default();
    crate::gamecpp::sim_calls::picker_reset(owner);
    drop(picker_guard);
    super::app_direct::path_manager_call(5, sim_world, owner);
    progress(27);
    for i in 1..num_players(sim_world) {
        let pl = super::records::player_at(&sim_world.shared, i as usize);
        let Some(player) = PlayerHandle::from_raw(pl) else { continue };
        if let Some(cp) = ee_sim::ai::CpHandle::resolve(sim_world, player) {
            ee_sim::cp::player_game::refresh_resource_centers_in(owner, cp.player_handle(), sim_world);
        } else {
            ee_sim::units::player_kind::refresh_town_groups_in(owner, player, sim_world);
        }
    }
    ({
        let world = &mut *sim_world;
        world.mark_game_started(&session)
    });
    if crate::gamecpp::records::state_record(st).mMajorVersion == 0
        && crate::gamecpp::records::state_record(st).mMinorVersion <= 0x98
    {
        for i in 1..num_players(sim_world) {
            let pl = super::records::player_at(&sim_world.shared, i as usize);
            let color = super::records::with_player(pl, |p| p.objects.mColor, sim_world);
            let idx = super::database::data().find_player_color([color.red, color.green, color.blue]) as u32;
            let slot = super::global_objects::opt_slot(super::records::world_options_ptr(w), (i - 1) as u32);
            super::records::edit_options_player(slot, |s| s.mColor = idx);
        }
    }
    if super::wstr::len(
        super::records::world_handle(&sim_world.shared)
            + core::mem::offset_of!(super::global_objects::WorldM, mLobbyOptions)
            + super::global_objects::OPT_CAMPAIGN_NAME,
    ) > 0
        && crate::gamecpp::records::lobby_options(&sim_world.shared).mCampaignChecksum > 0
    {
        // Snapshot the state's names before restoration can reenter the world.
        #[cfg(not(test))]
        {
            let opts = super::records::state_options_ptr(st);
            let campaign = super::wstr::bytes(opts + super::global_objects::OPT_CAMPAIGN_NAME);
            let scenario = super::wstr::bytes(opts + super::global_objects::OPT_SCENARIO_NAME);
            let checksum = crate::gamecpp::records::state_options(st).mCampaignChecksum;
            crate::campaign::EeCampaignProgress::default()
                .restore_civilization(owner, b"default", &campaign, &scenario, checksum, sim_world);
        }
    }
    let civ_name = super::str_new();
    let lobby = super::records::lobby_options_ptr(&sim_world.shared);
    if super::options::campaign_map_name(lobby, civ_name) {
        super::pl_civ_set_name(super::records::current_player_in(&sim_world.shared), civ_name, sim_world);
    }
    let load_type = crate::gamecpp::records::state_options(st).mLoadType;
    if load_type == 0 || load_type == 3 {
        crate::menu::chat_log_ffi::clear(owner);
    }
    world_load_media(environment, sim_world);
    progress(28);
    direct::prepare_and_apply_pending(owner, &session, sim_world);
    progress(29);
    rebuild_active(owner, sim_world);
    if crate::ui_runtime::ui_objects::in_scenario_editor()
        && crate::gamecpp::records::world_fields(&sim_world.shared).mGameScreenActive == true
    {
        set_player_count(owner, crate::gamecpp::records::state_record(st).mNumPlayersMade as u32, sim_world);
    }
    if crate::gamecpp::records::state_record(st).mIsLoadedGame == true {
        world_notify_loaded(
            owner,
            crate::gamecpp::records::state_record(st).mMajorVersion as u32,
            crate::gamecpp::records::state_record(st).mMinorVersion,
            sim_world,
        );
    }
    for i in 0..num_players(sim_world) {
        if let Some(player) = PlayerHandle::from_raw(player(i, sim_world)) {
            ee_sim::units::player_native::restart_towns_in(owner, player, sim_world);
            ee_sim::units::player_body::restore_patrols(
                &mut ee_sim::units::group_host::GameGroups::for_owner(owner),
                player,
                sim_world,
            );
        }
    }
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mLoadingPlayerMedia = true);
    for i in 0..num_players(sim_world) {
        if let Some(player) = PlayerHandle::from_raw(player(i, sim_world)) {
            ee_sim::units::player_body::kill_stranded_units(
                &mut ee_sim::units::group_host::GameGroups::for_owner(owner),
                player,
                sim_world,
            );
        }
    }
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mLoadingPlayerMedia = false);
    update_land_continents(owner, sim_world);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mUserPaused = false;
        r.mLagStatus = 0;
    });
    super::str_free(civ_name);
    // The loading handshake also drains the normal input queue. Keep
    // saved orders on this server until its first playable tick.
    let pending = if matches!(launch.start, super::state::Start::Loaded(ee_sim::save_versions::LoadSource::SavedGame))
        && !super::cheats::multiplayer_session()
    {
        launch.pending_replants
    } else {
        Vec::new()
    };
    owner.farms.restore_replants(pending);
}

/// `EEUpdateLandContinents()`.
pub(crate) fn update_land_continents(_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    ee_sim::units::uu_cloak::update_land_continents(sim_world);
}

/// EEWorld::CreatePlayers: the game state's players installed (their pending units placed, tech trees, map
/// restrictions and variant hit points applied, media loaded); a loaded game's pointers repaired and flagged computer
/// players replaced.
/// What the civilizations of the players have from the mods' traits, for the players that a saved game or a scenario
/// brings: their units stay as they are.
pub(crate) fn apply_standing_traits(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    if sim_world.data().civilizations.traits.is_empty() {
        return;
    }
    #[cfg(not(test))]
    for i in 1..super::state::players_len() {
        if let Some(player) = ee_sim::ids::PlayerHandle::from_u64(super::state::player(i) as u64) {
            ee_sim::tech::traits::apply(owner, player, false, sim_world);
        }
    }
    #[cfg(test)]
    let _ = owner;
}

fn world_create_players(owner: &crate::sim_world::WorldCell, w: P, st: P, sim_world: &mut ee_sim::World) {
    let loaded = crate::gamecpp::records::state_record(st).mIsLoadedGame;
    let major = crate::gamecpp::records::state_record(st).mMajorVersion as i64;
    let minor = crate::gamecpp::records::state_record(st).mMinorVersion as i64;
    let mut i: i64 = 0;
    while (i as usize) < super::state::players_len() {
        let pl = super::state::player(i as usize);
        let player = PlayerHandle::from_raw(pl).expect("loaded player");
        let tree = set_player(owner, w, i as i32, pl, pb::TreeBinding::Bind, sim_world);
        let tree = ee_sim::tech::nodes::BoundTree::live(&owner.shared(), tree.expect("installed technology tree"));
        let epochs = {
            let options = crate::gamecpp::records::state_options(st);
            (options.mEpochStart, options.mEpochEnd)
        };
        let mut startup = ee_sim::units::player_units::PlayerStartup::new(player, tree, Some(epochs));
        loop {
            let (map, effects) = (
                crate::gamecpp::records::state_record(st).mMap as u64,
                !crate::gamecpp::records::state_record(st).mIsLoadedGame,
            );
            let next = {
                let world = &mut *sim_world;
                startup.resume_in(world, map, effects)
            };
            let Some(unit) = next else { break };
            ee_sim::units::cu_world::make_area_effects(
                &mut ee_sim::units::cu_body::game::Game::for_owner(owner),
                unit,
                sim_world,
            );
        }
        if crate::gamecpp::records::state_record(st).mIsLoadedGame {
            rts_release_pending(owner, pl, sim_world);
        } else {
            super::app_direct_ops::pl_add_pending_units(owner, pl, false, true, sim_world);
        }
        let mut restrictions = pb::MapRestrictions::new(player);
        while let std::ops::ControlFlow::Break(dock) = {
            let world = &mut *sim_world;
            restrictions.advance(world)
        } {
            #[cfg(not(test))]
            crate::input::hud_shortcuts::live::dock(dock);
            #[cfg(test)]
            let _ = dock;
        }
        if crate::gamecpp::records::state_record(st).mIsLoadedGame
            && (super::records::player_rts(pl, sim_world).mPlayerID as i64)
                < map_players(crate::gamecpp::records::state_record(st).mMap as P, sim_world)
        {
            ee_sim::units::tile_sight_host::fog_seen_in(owner, pl as u64, sim_world);
        }
        #[cfg(not(test))]
        startup.apply_saved(owner, super::records::world_fields(&sim_world.shared).mLoadingSavedGame, sim_world);
        ee_sim::units::uu_body::initialize_hit_points(owner, pl as u64, sim_world);
        if !media_loaded(sim_world) && i != 0 {
            load_foundations(owner, pl, sim_world);
        }
        load_unit_media(owner, pl, false, sim_world);
        i += 1;
    }
    super::app_direct_ops::pl_add_pending_units(owner, player(0, sim_world), false, false, sim_world);
    let version = (major as u32, minor as u32);
    if loaded {
        let players: Vec<_> =
            (0..super::state::players_len()).filter_map(|i| PlayerHandle::from_raw(super::state::player(i))).collect();
        let mut roster = {
            let world = &*sim_world;
            pb::RosterRepair::new(world, version, &players)
        };
        let mut i = 0;
        while i < super::state::players_len() {
            let player = PlayerHandle::from_raw(super::state::player(i)).expect("loaded player");
            repair_loaded_player(owner, player, &mut roster, sim_world);
            if pb::RosterRepair::needs_replacement(sim_world, player) {
                world_replace_player(
                    owner,
                    w,
                    i as u32,
                    version,
                    crate::gamecpp::records::state_record(st).mMap as u64,
                    sim_world,
                );
            }
            i += 1;
        }
        roster.finish(owner, sim_world);
    }
    ee_sim::units::placement::flush_in(owner, sim_world);
    if crate::gamecpp::records::state_record(st).mInScenarioEditor == true {
        world_add_computers(owner, w, st, sim_world);
    } else {
        apply_standing_traits(owner, sim_world);
    }
    let mut i: i64 = 0;
    while (i as usize) < super::state::loaded_len() {
        let pl = super::state::loaded(i as usize);
        if let Some(player) = PlayerHandle::from_raw(pl) {
            repair_loaded_player(owner, player, &mut pb::RosterRepair::individual(version), sim_world);
        }
        super::player_alloc::delete(owner, super::state::loaded(i as usize), sim_world);
        i += 1;
    }
    sim_world.announce(ee_data::mod_events::SimEvent::PlayersCreated, &[]);
}

/// EEWorld::LoadMedia: the shared command confirmation effects and button sounds, once per game.
fn world_load_media(environment: &ee_sim::world::environment::Environment, sim_world: &ee_sim::World) {
    if media_loaded(sim_world) {
        return;
    }
    crate::preload_media::effect_batch(environment, LOAD_EFFECTS, true);
    for s in BUTTON_SOUNDS {
        super::sound_object_load(s as i32, true);
    }
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mMediaLoaded = true);
}

/// EEWorld::UnloadMedia: the per-player foundation media, the shared effects and the button sounds.
fn world_unload_media(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    environment: &ee_sim::world::environment::Environment,
    sim_world: &mut ee_sim::World,
) {
    if media_loaded(sim_world) != true {
        return;
    }
    for i in 1..=16 {
        let pl = player(i, sim_world);
        if pl != 0 {
            unload_foundations(owner, pl, sim_world);
        }
    }
    crate::preload_media::effect_batch(environment, UNLOAD_EFFECTS, false);
    for s in BUTTON_SOUNDS {
        super::sound_object_load(s as i32, false);
    }
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mMediaLoaded = false);
}

/// EEWorld::PauseGame (`pause`) and UnpauseGame: a running single-player game on the server; PauseGame answers 2
/// when it is already paused.
pub fn pause(pause: bool) -> i32 {
    let running = crate::gamecpp::net::global().is_server()
        && i64::from(crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::CtsProcessed)) > 0
        && !super::cheats::multiplayer_session();
    if !running {
        return 0;
    }
    let net = crate::gamecpp::net::global();
    if !pause {
        if let Some(s) = net.server {
            crate::gamecpp::net::pause_game(s, false);
        }
        ui_post_pause_information(false);
        return 0;
    }
    if net.get(ee_net::net::ffi_comms::EeNetCommsField::IsGamePaused) == 0 {
        if let Some(s) = net.server {
            crate::gamecpp::net::pause_game(s, true);
        }
        ui_post_pause_information(true);
        0
    } else {
        2
    }
}

/// Pending queues, waiting deactivations, and stepped references drain in that order.
fn reset_active(
    owner: &crate::sim_world::WorldCell,
    mut reset: ee_sim::app::active::ActiveReset,
    sim_world: &mut ee_sim::World,
) {
    while let Some(last) = {
        let world = &mut *sim_world;
        reset.advance(world)
    } {
        last.finish(owner, sim_world);
    }
}

/// EEWorld::RebuildActiveUnits: the active list from the placed units (first parts; units of inactive classes only
/// when dead), the pending queues dropped.
pub(crate) fn rebuild_active(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    // Releasing the old references can destroy units and reenter the world.
    reset_active(owner, ee_sim::app::active::ActiveReset::rebuild(), sim_world);
}

/// EEWorld::Reset: effects and calamities cleared, a fresh calamity helper, every unit removed, the scenario and
/// environment managers dropped.
pub fn reset(world: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let w = super::records::world_handle(&sim_world.shared);
    super::app_direct::clear_effects(
        crate::gamecpp::records::world_fields(&sim_world.shared).mEffectManager as P,
        sim_world,
    );
    let owner = super::persist_parts::calamity_owner(
        crate::gamecpp::records::world_fields(&sim_world.shared).mCalamityHelper as P,
    );
    if let Some(env) = &owner {
        if sim_world.calamity_classes.loaded() {
            super::calamity_objects::calamity_destroy_all(world, env, sim_world);
        }
    }
    let helper = super::persist_parts::new_calamities();
    super::persist_parts::with_pch(helper, |c| c.owner = owner);
    set_calamity_helper(world, helper, sim_world);
    world_remove_all_units(world, sim_world);
    super::app_direct_ops::w_delete_scenario(world, sim_world);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mScenarioManager = 0);
    delete_environment(world, sim_world);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mEnvironmentManager = 0);
    rts::reset(world, w, sim_world);
}

/// EEWorld::NotifyPlayersLoaded: every player finishes loading its units.
fn world_notify_loaded(owner: &crate::sim_world::WorldCell, major: u32, minor: u32, sim_world: &mut ee_sim::World) {
    for i in 0..num_players(sim_world) {
        if let Some(player) = PlayerHandle::from_raw(player(i, sim_world)) {
            let mut units = ee_sim::units::player_rest::LoadUnits::new(player, (major, minor));
            while let Some(foundation) = {
                let world = &mut *sim_world;
                units.advance(world)
            } {
                let unit = foundation.unload(owner, sim_world);
                // Unloading may have changed both the owner and the class.
                ee_sim::world::preload::PreloadPost::class(sim_world, unit, true).post(sim_world);
            }
        }
    }
}

/// Both roster changes and population limits invalidate the player bonuses.
fn refresh_bonuses(owner: &dyn ee_sim::world::game_hooks::GameWorld, sim_world: &mut ee_sim::World) {
    for i in 1..17 {
        let pl = player(i, sim_world);
        if pl != 0 {
            super::records::with_player_mut(pl, |p| p.fields.mShareBonus = 0, sim_world);
            crate::civilization::ee_gamecpp_civ_apply_level21(owner, pl as u64, sim_world);
        }
    }
    #[cfg(not(test))]
    ee_sim::units::player_units::share_bonus_in(sim_world, false);
}

pub(crate) fn set_player_count(owner: &crate::sim_world::WorldCell, count: u32, world: &mut ee_sim::World) {
    rts::set_num_players(owner, super::records::world_handle(&world.shared), count, world);
    refresh_bonuses(owner, world);
}

pub(crate) fn set_population_limit(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    limit: u32,
    world: &mut ee_sim::World,
) {
    super::records::with_world_rts_mut(&world.shared, |r| r.mPopulationLimit = limit as _);
    refresh_bonuses(owner, world);
}

fn install_roster_size(owner: &crate::sim_world::WorldCell, state: P, world: &mut ee_sim::World) {
    let count =
        if super::records::state_record(state).mInScenarioEditor { 17 } else { super::state::players_len() as u32 };
    set_player_count(owner, count, world);
}

/// Mirror the departed seat in the game's saved options.
pub(super) fn mark_options_out(id: u32, sim_world: &ee_sim::World) {
    let entry = super::options_player_new();
    let world = crate::gamecpp::records::world_handle(&sim_world.shared);
    if id > 0 {
        let src = super::global_objects::opt_slot(super::records::world_options_ptr(world), id - 1);
        super::opt_player_assign(entry, src);
    }
    crate::gamecpp::records::edit_options_player(entry, |r| r.mType = 2);
    let dst = super::global_objects::opt_slot(super::records::world_options_ptr(world), id.wrapping_sub(1));
    super::opt_player_assign(dst, entry);
    super::options_player_delete(entry);
}

/// EEWorld::SetTimeOfDay: the time of day, the sun's and moon's light directions.
pub fn set_time_of_day(time_of_day: f32, sim_world: &mut ee_sim::World) {
    let (sun, moon) = ee_sim::scenario::player_effects::daylight(time_of_day);
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
        r.mTimeOfDay = time_of_day;
        r.mSunDirection = sun;
        r.mMoonDirection = moon;
    });
}

/// EEWorld::MovePlayerToSlot: the player to a new lobby slot and name, its old slot and name to the slot's previous
/// holder; the local view switched to it when it takes the local slot.
pub fn move_to_slot(
    owner: &crate::sim_world::WorldCell,
    slot: u8,
    new_slot: u8,
    player_index: u8,
    name: &[u8],
    sim_world: &mut ee_sim::World,
) {
    let old = player_by_slot(slot, sim_world);
    let index = player_index as u32;
    if index >= num_players(sim_world) {
        return;
    }
    let pl = player(index, sim_world);
    let own_slot = super::records::player_rts(pl, sim_world).mSlot;
    let human = super::records::player_is_human(pl, sim_world);
    let old_name = super::records::with_player_mut(
        pl,
        |player| {
            player.rts.mSlot = new_slot;
            if !human {
                return Vec::new();
            }
            let old = player.names.mHumanName.bytes().to_vec();
            player.names.mHumanName.assign_bytes(name);
            old
        },
        sim_world,
    );
    if super::records::player_rts(pl, sim_world).mSlot
        == super::records::player_rts(super::records::current_player_in(&sim_world.shared), sim_world).mSlot
    {
        // The old scan only assigned an unused local. No unit is selected
        // on a slot transfer; refresh the local player's UI directly.
        crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mCurrentPlayer = index as i32);
        super::minimap::ee_gamecpp_minimap_redraw(sim_world);
        ({
            let world = &mut *sim_world;
            if let Some(player) = PlayerHandle::from_raw(pl) {
                pb::refresh_terrain_visibility(world, player);
            }
            let tree = ee_sim::tech::nodes::active_tree(world, pl as u64).expect("local player's technology tree");
            world.update_tech_interface(tree, true);
        });
        ui_post_update_background();
        owner.camera.set_following(false);
    }
    super::records::with_player_mut(old, |p| p.rts.mSlot = own_slot, sim_world);
    let id = super::records::player_rts(pl, sim_world).mPlayerID as u8 as usize;
    if crate::gamecpp::net::global().is_server() {
        super::session_objs::with_current_server(|t| t.mFastSelectionID = t.mFastSelection[id]);
    } else {
        super::session_objs::with_current_client(|t| t.mFastSelectionID = t.mFastSelection[id]);
    }
    if crate::gamecpp::records::player_is_human(old, sim_world) {
        super::records::with_player_mut(old, |p| p.names.mHumanName.assign_bytes(&old_name), sim_world);
    }
}

/// Find the player occupying a lobby slot, skipping Gaia.
pub fn player_by_slot(slot: u8, sim_world: &ee_sim::World) -> P {
    (1..num_players(sim_world))
        .map(|i| player(i, sim_world))
        .find(|&p| super::records::player_rts(p, sim_world).mSlot == slot)
        .unwrap_or_default()
}

/// Project the screen point onto the orthographic view plane. Both axes
/// scale with the horizontal half-width, including on non-square displays.
pub(crate) fn screen_to_world(vp: &ee_render::geval::viewport::GeViewport, [px, py]: [f32; 2]) -> [f32; 3] {
    let scale = 1.0f32 / vp.half_width;
    let ortho = vp.orthographic_rectangle;
    let size = (ortho.right - ortho.left) * 0.5;
    let x = (px - vp.x_center) * scale;
    let y = (py - vp.y_center) * scale;
    [x * size, 0.0, -(y * size)]
}

/// `fwrite` to the dump file (`file`: a live `FSFileSpec*`).
fn dump_file_bytes(file: ee_base::fs::FileHandle, bytes: &[u8], sim_world: &mut ee_sim::World) {
    super::fwrite_bytes(file, bytes, sim_world);
}

fn delete_environment(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    super::delete_environment(
        owner,
        crate::gamecpp::records::world_fields(&sim_world.shared).mEnvironmentManager as P,
        sim_world,
    );
}

fn ui_post_update_background() {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        ui.posts.background_media();
    }
}

fn ui_post_pause_information(paused: bool) {
    crate::ui_runtime::ui_objects::UiSignal::PauseInformation(paused).post();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_save_keeps_the_loaded_ai_even_with_a_scenario_header() {
        use ee_sim::save_versions::LoadSource;
        for load_type in [1, 3, 4] {
            assert!(!fresh_engines(Start::Loaded(LoadSource::SavedGame), load_type));
            assert!(fresh_engines(Start::Loaded(LoadSource::Scenario), load_type));
            assert!(fresh_engines(Start::New, load_type));
        }
        assert!(!fresh_engines(Start::New, 0));
        assert!(!fresh_engines(Start::Loaded(LoadSource::SavedGame), 2));
    }

    #[test]
    fn screen_projection_centers_the_view_and_inverts_vertical_motion() {
        let vp = ee_render::geval::viewport::GeViewport {
            x_center: 512.0,
            y_center: 384.0,
            half_width: 512.0,
            orthographic_rectangle: ee_base::math::types::GeRectangle {
                left: -16.0,
                right: 48.0,
                top: -8.0,
                bottom: 8.0,
            },
            ..Default::default()
        };
        assert_eq!(screen_to_world(&vp, [512.0, 384.0]), [0.0; 3]);
        assert_eq!(screen_to_world(&vp, [256.0, 128.0]), [-16.0, 0.0, 16.0]);
        assert_eq!(screen_to_world(&vp, [1024.0, 768.0]), [32.0, 0.0, -24.0]);
    }

    #[test]
    fn the_media_lists_hold_the_cpp_constants_in_order() {
        assert_eq!(FOUNDATION_MEDIA, [0x136, 0x132, 0x133, 0x168, 0x2cd, 0x20, 0x1e0]);
        let mut a = LOAD_EFFECTS.to_vec();
        let mut b = UNLOAD_EFFECTS.to_vec();
        a.sort();
        b.sort();
        assert_eq!(a, b, "the same eight effects, in two orders");
        assert_eq!(PROGRESS.len(), 29 - 16 + 1);
        assert_eq!(PROGRESS[0], 0.53333336);
        assert_eq!(PROGRESS[13], 0.96666664);
        assert!(PROGRESS.windows(2).all(|p| p[0] < p[1]));
    }

    #[test]
    fn the_time_of_day_math_matches_the_noon_case() {
        // noon (0.5): the sun's direction before the tilt is the down vector turned half a circle
        let mut t = GeTransformation::IDENTITY;
        t.set_orientation(RotationOrder::Ypr, 0.0, 0.0, 0.5 * 6.2831855);
        let sun = t.apply_vector(GeVector::new(-1.0, 0.0, 0.0));
        assert!((sun.x - 1.0).abs() < 1e-3, "{sun:?}");
    }
}

/// The Rust bodies the world calls directly (were Empire Earth.cpp's one-call cases). The tests run none of them (as
/// the host's cases: a call there is a bug of the test).
/// cbindgen:ignore
pub(crate) mod direct {
    pub fn prepare_and_apply_pending(
        owner: &crate::sim_world::WorldCell,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    ) {
        #[cfg(not(test))]
        crate::gamecpp::scenario_host::prepare_and_apply_pending(
            owner,
            shared,
            !crate::ui_runtime::ui_objects::in_scenario_editor(),
            sim_world,
        );
        #[cfg(test)]
        {
            let _ = shared;
            panic!("no scenario manager in the tests")
        }
    }
    pub fn end_cinematic(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
        #[cfg(not(test))]
        {
            let header = sim_world.published().expect("live scenario world");
            ee_sim::scenario::entry::end_current_cinematic(owner, header, sim_world);
        }
        #[cfg(test)]
        {
            let _ = owner;
            panic!("no scenario manager in the tests")
        }
    }
}

/// `EEWorld::SetCalamityHelper` (0x13c1ad): the old chunk deleted unless it is the new one.
fn set_calamity_helper(_owner: &crate::sim_world::WorldCell, helper: P, sim_world: &mut ee_sim::World) {
    if helper != crate::gamecpp::records::world_fields(&sim_world.shared).mCalamityHelper as P {
        super::persist_parts::delete_calamities(
            crate::gamecpp::records::world_fields(&sim_world.shared).mCalamityHelper as P,
        );
        let contagions = if helper == 0 {
            Default::default()
        } else {
            super::persist_parts::with_pch(helper, |c| c.take_contagions())
        };
        ({
            let world = &mut *sim_world;
            world.contagions = contagions
        });
        crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mCalamityHelper = helper);
    }
}
