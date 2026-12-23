//! The game state's own bodies (was EEGameState.cpp, 0x1304e4..0x131b7c): `Create` (a saved game, a scenario or a
//! campaign scenario loaded, or the players, teams, managers and random map of a new game made from the options),
//! `Init`, `Clear`, `Reset`, `RepairRestorables` and the two manager setters. Each C++ call or member is a case of
//! EEGameState.cpp's `EEGameStateOp`; EEGameState's methods forward here.
//!
//! The state's pointers and scalars from `mMap` to `mRevealMap` are read as copies and written through
//! `records::edit_state` ([`ee_sim::records::EeGameStateFields`]).

#![allow(non_snake_case)]
// the C++'s own casts and loops, kept as written
#![allow(clippy::unnecessary_cast, clippy::needless_range_loop, clippy::bool_comparison)]

use ee_base::fs::FileHandle;
use ee_base::math::types::Ge3DPoint;
use ee_sim::units::player_body::StartingResources;
use ee_sim::units::player_lists::has_human_ally;

use super::global_objects as gobj;
use super::wstr;
use super::P;

use ee_sim::world::restore::Restorable;

/// Game state player slots and overflow from a loaded save.
#[derive(Default)]
struct Lists {
    /// the players by id (Create, the loaded game's; NULL slots between)
    players: Vec<P>,
    /// a loaded game's players past the slots (deleted by StartGame)
    loaded: Vec<P>,
}
static LISTS: std::sync::Mutex<Lists> = std::sync::Mutex::new(Lists { players: Vec::new(), loaded: Vec::new() });

fn lists<R>(f: impl FnOnce(&mut Lists) -> R) -> R {
    f(&mut LISTS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// `mPlayers.size()` (`GetNumPlayers`).
pub fn players_len() -> usize {
    lists(|l| l.players.len())
}

/// `mPlayers[i]` (NULL past the end).
pub fn player(i: usize) -> P {
    lists(|l| l.players.get(i).copied().unwrap_or(0))
}

/// `mPlayers.resize(n)` (new slots NULL).
pub fn players_resize(n: usize) {
    lists(|l| l.players.resize(n, 0));
}

/// `mPlayers[i] = pl`.
pub fn player_set(i: usize, pl: P, sim_world: &mut ee_sim::World) {
    store_player(i, pl, None, sim_world);
}

fn store_player(i: usize, pl: P, initial: Option<StartingResources>, sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    ({
        let world = &mut *sim_world;
        lists(|l| {
            l.players[i] = pl;
            if let Some(handle) = ee_sim::ids::PlayerHandle::from_raw(pl) {
                ee_sim::units::player_body::StagePlayer { index: i, handle, initial }.stage(world);
            }
        });
    });
    #[cfg(test)]
    {
        let _ = (sim_world, initial);
        lists(|l| l.players[i] = pl);
    }
}

/// `mLoadedPlayers.push_back(pl)`.
pub fn loaded_push(pl: P) {
    lists(|l| l.loaded.push(pl));
}

/// `mLoadedPlayers.size()`.
pub fn loaded_len() -> usize {
    lists(|l| l.loaded.len())
}

/// `mLoadedPlayers[i]` (NULL past the end).
pub fn loaded(i: usize) -> P {
    lists(|l| l.loaded.get(i).copied().unwrap_or(0))
}

/// `kSlotNone`, `kSlotServer`.
const ST_SLOT_NONE: u8 = 0xff;
const ST_SLOT_SERVER: u8 = 0xfe;
/// `IDS_LOADING_GAME`, `IDS_CREATING_WORLD`, `IDS_COMPUTER`, `keeCouldntOpenFile`, `keeslSaveGameInvalid`.
const IDS_LOADING_GAME: i64 = 30292;
const IDS_CREATING_WORLD: i64 = 30293;
const IDS_COMPUTER: i64 = 30241;
const KEE_COULDNT_OPEN_FILE: i64 = 0x1bf0;
const KEESL_SAVE_GAME_INVALID: i64 = 0x1bf1;
/// `kWorldCivilizationBuilderPoints`.
const WORLD_CIVILIZATION_BUILDER_POINTS: i64 = 76;

/// The options' slot `i` (an `EEGameOptionsPlayer*`).
fn opt_slot(opt: P, i: u32) -> P {
    super::global_objects::opt_slot(opt, i as u32)
}

/// `theSlot = inOptions.mPlayers[i]` (the whole slot, its name too).
fn copy_slot(dst: P, src: P) {
    super::opt_player_assign(dst, src);
}

fn player_at(_st: P, i: u32) -> P {
    player(i as usize)
}

fn player_count(_st: P) -> u32 {
    players_len() as u32
}

/// `gResource->GetString(keeCouldntOpenFile, outError)` then `"%s\n\"%s\""` of it and the file.
fn couldnt_open(err: P, file: P) {
    wstr::resource(err, KEE_COULDNT_OPEN_FILE);
    let mut out = wstr::bytes(err);
    out.extend_from_slice(b"\n\"");
    out.extend_from_slice(&wstr::bytes(file));
    out.push(b'"');
    wstr::assign(err, &out);
}

fn res_string_verify(dst: P, id_line: (i64, u32)) {
    if wstr::resource(dst, id_line.0) != 0 {
        ee_base::error::verify("Empire Earth.cpp", id_line.1, "GetString == keseOK");
    }
}

fn spec_set_file_w(spec: FileHandle, name: P) {
    spec.with(|f| f.spec_mut().file.assign_bytes(&wstr::bytes(name)));
}

fn campaign_file_name(dst: P, opt: P) {
    let mut full = b"Campaigns\\".to_vec();
    full.extend_from_slice(&wstr::bytes(opt + gobj::OPT_CAMPAIGN_NAME));
    full.extend_from_slice(gobj::gCampaignExtension);
    wstr::assign(dst, &full);
}

fn campaign_load(l: &Locals, err: P, sim_world: &mut ee_sim::World) -> bool {
    super::campaign_load_file(l.campaign.0, l.campaign_file.0, err, sim_world)
}

/// The campaign's archive added to the data path (`theArchive.SetArchive(file)`, `AddArchive`, `EESetDataPaths`).
fn add_archive(archive: crate::menu::file_archive::ArchiveKey, file: FileHandle, sim_world: &mut ee_sim::World) {
    super::archive_set(archive, file);
    #[cfg(not(test))]
    crate::ui_host::fs_direct::data_add_archive(archive, sim_world);
    super::startup::set_data_paths();
}

/// The staging record shared by game creation, file restoration and world startup.
/// Access remains serialized by the world and game-state locks.
#[derive(Clone, Copy)]
pub(crate) struct StagedGame(P);

impl StagedGame {
    pub(crate) fn current() -> Self {
        Self(super::global_objects::state())
    }

    pub(super) fn address(self) -> P {
        self.0
    }
}

/// EEGameState::Init: the settings' defaults (normal speed and zoom, no map, managers, teams or loaded players, a
/// fresh checksum).
pub(crate) fn initialize(state: StagedGame) {
    let st = state.address();
    crate::gamecpp::records::edit_state(st, |t| {
        if t.mLock == 0 {
            // the state's read-write lock, made once (TSLockable's constructor until LLE/UI round 13)
            t.mLock = super::new_lock() as _;
        }
        t.mGameSpeed = 1.0;
        t.mMap = 0;
        t.mZoom = 1.0;
        t.mScenarioManager = 0;
        t.mEnvironmentManager = 0;
        t.mEffectManager = 0;
        t.mCalamityHelper = 0;
        t.mLocalPlayer = 0;
        t.mRandomSeed = 0;
        t.mMajorVersion = 0;
        t.mMinorVersion = 0;
        t.mTimeOfDay = 0.35;
        t.mNumPlayersMade = 3;
        t.mC4FA = 0;
        t.mB4FB = false;
        t.mIsLoadedGame = false;
        t.mInScenarioEditor = false;
        t.mTeamsLocked = true;
        t.mUnitImprovementsAllowed = true;
        t.mUsingCarbon = false;
        t.mRevealMap = false;
        t.mB501 = false;
        t.mTownIDCounter = 0;
        t.mHerdIDCounter = 0;
    });
    lists(|l| l.loaded.clear());
    super::records::edit_state_checksum(st, |c| {
        c.clear();
        c.verbose = false;
    });
}

/// EEGameState::Reset: the map, the managers and the player list forgotten (not deleted).
pub(crate) fn reset(state: StagedGame) {
    let st = state.address();
    crate::gamecpp::records::edit_state(st, |t| {
        t.mMap = 0;
        t.mScenarioManager = 0;
        t.mEnvironmentManager = 0;
        t.mEffectManager = 0;
    });
    lists(|l| l.players.clear());
    crate::gamecpp::records::edit_state(st, |r| r.mCalamityHelper = 0);
}

/// EEGameState::Clear: the map, the scenario, effect, calamity and weather managers and every player deleted, then
/// the state's defaults (Init) and Reset.
pub(crate) fn clear(owner: &crate::sim_world::WorldCell, state: StagedGame, sim_world: &mut ee_sim::World) {
    let st = state.address();
    super::app_direct_ops::st_delete_map(owner, crate::gamecpp::records::state_record(st).mMap as P, sim_world);
    {
        let value = 0;
        crate::gamecpp::records::edit_state(st, |r| r.mMap = value)
    };
    super::app_direct_ops::st_delete_scenario(
        owner,
        crate::gamecpp::records::state_record(st).mScenarioManager as P,
        sim_world,
    );
    {
        let value = 0;
        crate::gamecpp::records::edit_state(st, |r| r.mScenarioManager = value)
    };
    super::app_direct_ops::st_delete_effects(crate::gamecpp::records::state_record(st).mEffectManager as P, sim_world);
    {
        let value = 0;
        crate::gamecpp::records::edit_state(st, |r| r.mEffectManager = value)
    };
    super::persist_parts::delete_calamities(crate::gamecpp::records::state_record(st).mCalamityHelper as P);
    {
        let value = 0;
        crate::gamecpp::records::edit_state(st, |r| r.mCalamityHelper = value)
    };
    super::delete_environment(owner, crate::gamecpp::records::state_record(st).mEnvironmentManager as P, sim_world);
    {
        let value = 0;
        crate::gamecpp::records::edit_state(st, |r| r.mEnvironmentManager = value)
    };
    // Clear abandons the loaded state. Reset alone hands it to the world
    // and must retain the work scheduled for the first physics tick.
    ee_sim::World::abandon_load(sim_world);
    let mut i: u32 = 0;
    while i < player_count(st) {
        super::player_alloc::delete(owner, player_at(st, i), sim_world);
        i += 1;
    }
    lists(|l| l.players.clear());
    initialize(state);
    reset(state);
}

/// EEGameState::RepairRestorables: every restorable repairs its pointers with the loaded save's versions.
pub fn ee_gamecpp_state_repair_restorables(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let shared = owner.shared();
    // Read one entry per iteration. Repairs can append to this same queue
    // and must be able to borrow the receiving World before returning.
    let mut repairs = ee_sim::units::dop_calls::RepairWalk::default();
    while let Some(r) = {
        let world = &mut *sim_world;
        repairs.advance(world)
    } {
        match r {
            Restorable::Effects(m) => {
                // a loaded EEEffectManager: its one member, mRust, at offset 0 (no vtable)
                if let Some(rust) = super::fx_world::manager_in(m as usize) {
                    rust.repair(&ee_sim::world::WorldRead::for_outputs(sim_world), sim_world);
                }
            }
            Restorable::Environment(m) => {
                super::weather::ee_gamecpp_env_repair(owner, m as P, sim_world);
            }
            Restorable::Calamities(helper) => {
                super::persist_parts::pch_repair(owner, helper, sim_world);
            }
            Restorable::Doppelganger(r) => {
                if let Some(repair) = r.deliver(owner, sim_world) {
                    let handle = repair.handle();
                    let frames = sim_world.graphics().lookup(handle).and_then(|row| {
                        let status = crate::preload_media::graphic_request(&shared.graphics, row.clone(), true);
                        let graphics = sim_world.graphics();
                        (status == 0).then(|| graphics.models().frame(graphics.main(handle as u64), 0).count)
                    });
                    repairs.model_loaded(repair, frames);
                }
            }
        }
    }
}

/// EEGameState::SetCalamityHelper: the old helper reset and deleted (unless it is the new one).
pub(crate) fn set_calamity_helper(state: StagedGame, helper: P) {
    let st = state.address();
    let old = crate::gamecpp::records::state_record(st).mCalamityHelper as P;
    if helper == old {
        return;
    }
    super::persist_parts::delete_calamities(old);
    crate::gamecpp::records::edit_state(st, |r| r.mCalamityHelper = helper);
}

/// EEGameState::SetEnvironmentManager: the old manager deleted.
pub(crate) fn set_environment(
    owner: &crate::sim_world::WorldCell,
    state: StagedGame,
    manager: P,
    sim_world: &mut ee_sim::World,
) {
    let st = state.address();
    super::delete_environment(owner, crate::gamecpp::records::state_record(st).mEnvironmentManager as P, sim_world);
    crate::gamecpp::records::edit_state(st, |r| r.mEnvironmentManager = manager);
}

/// Not in the original (PR #4): the campaign archive keeps its scenarios under
/// `Scenarios\<prefix><name>`, and the map type is the file name the scenario intro form found; a scenario that is
/// also extracted on disk loses that directory, so the archive's lookup by the bare map type misses. Retried with
/// `Scenarios\` in front.
fn find_archived_scenario(opt: P, file: &mut FileHandle, sim_world: &mut ee_sim::World) {
    let path = super::OwnedPtr::new(super::str_new(), super::str_free);
    let map = wstr::bytes(opt + gobj::OPT_MAP_TYPE);
    wstr::assign(path.0, &[b"Scenarios\\".as_slice(), &map].concat());
    super::app_direct_ops::data_path_find_file(path.0, file, sim_world);
}

/// The saved game, scenario or campaign scenario of the options loaded (`inOptions.mLoadType` 1, 2, 4).
fn create_loaded(
    owner: &'static crate::sim_world::WorldCell,
    state: StagedGame,
    opt: P,
    err: P,
    file: &mut FileHandle,
    l: &Locals,
    sim_world: &mut ee_sim::World,
) -> Option<Launch> {
    let st = state.address();
    crate::ui_runtime::ui_objects::ui_set_load_progress(0.1);
    crate::ui_runtime::ui_objects::ui_set_loading_text(IDS_LOADING_GAME as i32);
    super::set_volume_startup(*file);
    let map_type = opt + gobj::OPT_MAP_TYPE;
    if crate::gamecpp::records::options(opt).mLoadType == 2 {
        super::set_directory_startup(*file, b"data\\Saved Games\\");
        spec_set_file_w(*file, map_type);
    } else if crate::gamecpp::records::options(opt).mLoadType == 4 {
        super::file_spec_delete(*file);
        *file = FileHandle::NULL;
        let error = super::app_direct_ops::data_path_find_file(map_type, file, sim_world);
        if error != 0 {
            campaign_file_name(l.campaign_file.0, opt);
            if campaign_load(l, err, sim_world) {
                let mut archive_file = FileHandle::NULL;
                let error = super::app_direct_ops::data_path_find_file(l.campaign_file.0, &mut archive_file, sim_world);
                if error == 0 {
                    add_archive(l.archive.0, archive_file, sim_world);
                    super::file_spec_delete(archive_file);
                    super::file_spec_delete(*file);
                    *file = FileHandle::NULL;
                    super::app_direct_ops::data_path_find_file(map_type, file, sim_world);
                    if file.is_null() {
                        find_archived_scenario(opt, file, sim_world);
                    }
                } else {
                    couldnt_open(err, l.campaign_file.0);
                }
            } else {
                couldnt_open(err, l.campaign_file.0);
            }
        }
    } else {
        super::set_directory_startup(*file, b"data\\Scenarios\\");
        spec_set_file_w(*file, map_type);
    }
    let mut launch = None;
    if !file.is_null() && super::db_text::file_open_read(*file).is_ok() {
        if super::persist_save::validate(*file, err, sim_world) {
            launch = super::persist_save::load_state(state, *file, sim_world, owner);
            if launch.is_none() {
                res_string_verify(err, (KEESL_SAVE_GAME_INVALID, 759));
            }
        }
    } else {
        res_string_verify(err, (KEE_COULDNT_OPEN_FILE, 765));
    }
    let launch = launch?;
    let mine = crate::gamecpp::records::state_options_ptr(st);
    if crate::gamecpp::records::options(opt).mLoadType == 2 {
        if wstr::len(mine + gobj::OPT_CAMPAIGN_NAME) > 0 && crate::gamecpp::records::options(mine).mCampaignChecksum > 0
        {
            campaign_file_name(l.campaign_file.0, mine);
            if campaign_load(l, err, sim_world) {
                super::file_spec_delete(*file);
                *file = FileHandle::NULL;
                if super::app_direct_ops::data_path_find_file(l.campaign_file.0, file, sim_world) == 0 {
                    add_archive(l.archive.0, *file, sim_world);
                } else {
                    couldnt_open(err, l.campaign_file.0);
                    return None;
                }
            } else {
                couldnt_open(err, l.campaign_file.0);
                return None;
            }
        }
    } else if crate::gamecpp::records::options(opt).mLoadType == 4 {
        if !super::options::campaign_map_name(opt, l.map_name.0) {
            wstr::assign(l.map_name.0, b"");
        }
        {
            let value = crate::gamecpp::records::options(opt).mCampaignChecksum;
            crate::gamecpp::records::edit_options(mine, |r| r.mCampaignChecksum = value)
        };
        wstr::assign_from(mine + gobj::OPT_CAMPAIGN_NAME, opt + gobj::OPT_CAMPAIGN_NAME);
        wstr::assign_from(mine + gobj::OPT_SCENARIO_NAME, opt + gobj::OPT_SCENARIO_NAME);
        wstr::assign_from(mine + gobj::OPT_MAP_NAME, l.map_name.0);
        crate::gamecpp::records::edit_options(mine, |r| r.mIsScenarioGame = true);
        {
            let value = crate::gamecpp::records::options(opt).mDifficulty;
            crate::gamecpp::records::edit_options(mine, |r| r.mDifficulty = value)
        };
    } else {
        crate::gamecpp::records::edit_options(mine, |r| r.mIsScenarioGame = true);
        // the launch's humans and observers, each on one of the scenario's open players
        let people: Vec<u32> = (0..16 as u32)
            .filter(|&i| {
                copy_slot(l.slot.0, opt_slot(opt, i));
                let kind = crate::gamecpp::records::options_player(l.slot.0).mType;
                kind == 1 || kind == 2
            })
            .collect();
        let seats = scenario_seats(
            people.len(),
            |k| crate::gamecpp::records::options_player(opt_slot(mine, k)).mB36,
            |index| player_at(st, index) != 0,
        );
        // Not in the original: more people than the scenario has open players read a null player past them (two
        // people on an Art of Conquest scenario crashed both ends); refused with the lobby's message instead.
        let seats = match seats {
            Ok(seats) => seats,
            Err(count) => {
                wstr::assign(err, crate::lobby::game_files::too_many_players_text(count).as_bytes());
                return None;
            }
        };
        for (&i, &player_index) in people.iter().zip(&seats) {
            copy_slot(l.slot.0, opt_slot(opt, i));
            let pl = player_at(st, player_index);
            let name_off = gobj::opt_slot_name(0, 0) - gobj::opt_slot(0, 0);
            let name = wstr::bytes(l.slot.0 + name_off);
            if let Some(player) = ee_sim::ids::PlayerHandle::from_raw(pl) {
                ee_sim::units::player_body::RosterRepair::claim_slot(sim_world, player, &name);
            }
            copy_slot(l.other.0, opt_slot(mine, i));
            {
                let value = crate::gamecpp::records::options_player(l.slot.0).mType;
                crate::gamecpp::records::edit_options_player(l.other.0, |r| r.mType = value)
            };
            super::server_direct::player_name_copy(l.other.0, l.slot.0);
            copy_slot(opt_slot(mine, i), l.other.0);
        }
    }
    Some(launch)
}

/// The game players (by index) of a scenario's `people` humans and observers, in slot order, as `EEGameState::Create`
/// walks them: from player 1 on, a player whose options slot (`index - 1`, never the first) is `kept` for the computer
/// (`mB36`) is skipped. `Err` with the count seated when a person would get no player (`present` false: past the
/// game's players, or a NULL one).
fn scenario_seats(people: usize, kept: impl Fn(u32) -> bool, present: impl Fn(u32) -> bool) -> Result<Vec<u32>, usize> {
    let mut seats = Vec::with_capacity(people);
    let mut player_index: u32 = 1;
    for _ in 0..people {
        let mut k = player_index - 1;
        while k < 16 && k != 0 && kept(k) {
            k += 1;
        }
        player_index = k + 1;
        if !present(player_index) {
            return Err(seats.len());
        }
        seats.push(player_index);
        player_index += 1;
    }
    Ok(seats)
}

/// A new game's players, teams, managers and (for a random map) map made from the options (`mLoadType` 0, 3).
fn create_new(owner: &'static crate::sim_world::WorldCell, st: P, opt: P, l: &Locals, sim_world: &mut ee_sim::World) {
    crate::ui_runtime::ui_objects::ui_set_load_progress(0.1);
    crate::ui_runtime::ui_objects::ui_set_loading_text(IDS_CREATING_WORLD as i32);
    let mut used = [false; 16];
    for i in 0..16 as u32 {
        copy_slot(l.slot.0, opt_slot(opt, i));
        if crate::gamecpp::records::options_player(l.slot.0).mType == 1 {
            if let Some(u) = used.get_mut(crate::gamecpp::records::options_player(l.slot.0).mColor as usize) {
                *u = true;
            }
        }
    }
    players_resize(1);
    crate::gamecpp::records::edit_state(st, |r| r.mNumPlayersMade = 1);
    player_set(
        0,
        super::player_alloc::new(
            owner,
            super::player_alloc::NewKind::Human,
            wstr::WStr::from_text(b"World").0,
            0,
            sim_world,
        ),
        sim_world,
    );
    let mut player_id: u32 = 1;
    let mut color: u32 = 0;
    let mut engines = [-1 as i32; 16];
    for i in 0..16 as u32 {
        copy_slot(l.slot.0, opt_slot(opt, i));
        let kind = crate::gamecpp::records::options_player(l.slot.0).mType;
        if kind != 1 && kind != 0 && kind != 2 {
            continue;
        }
        let pl;
        let local_engine = if kind == 1 && super::records::options_player(l.slot.0).mIsLocal {
            crate::sim_driver::driver::driver().and_then(|driver| driver.local_engine())
        } else {
            None
        };
        if kind == 0 || local_engine.is_some() {
            // EE-SIM may run the local seat with an AI. Its name, color,
            // map-generation slot and local player index stay the same.
            let name = if local_engine.is_some() {
                super::records::edit_state(st, |r| r.mLocalPlayer = player_id as i32);
                super::global_objects::opt_player_name(l.slot.0)
            } else {
                while used.get(color as usize).copied().unwrap_or(false) {
                    color += 1;
                }
                super::records::edit_options_player(l.slot.0, |r| r.mColor = color);
                color += 1;
                super::wstr::resource(l.computer_name.0, IDS_COMPUTER as i32 as i64);
                l.computer_name.0
            };
            let computer =
                super::player_alloc::new(owner, super::player_alloc::NewKind::Computer, name, player_id, sim_world);
            let seed = super::records::user_interface().seed() as i64;
            // (the C++'s `unsigned long` arguments and result)
            let seat = crate::gamecpp::records::options_player(l.slot.0);
            let [engine, seed, slot, id] =
                [local_engine.map_or(seat.mEngine as i64, i64::from), seed, i as i64, player_id as i64]
                    .map(|v| v as u32 as u64);
            let choice =
                crate::cp_engine::ee_cp_engine_resolve(&sim_world.shared.log, engine, seed, slot, id) as u32 as i64;
            let cp = ee_sim::ai::CpHandle::resolve(sim_world, computer as u64).expect("new computer player");
            crate::ai_host::engine_set(owner, cp, choice as u64, sim_world);
            engines[i as usize] = choice as u32 as i32;
            if let Some(difficulty) = seat.mComputerDifficulty {
                // port: the seat's own difficulty in place of the game's (the record is made; the AI starts later)
                ({
                    let world = &mut *sim_world;
                    ee_sim::cp::difficulty::set_in(world, cp.player_handle(), Some(difficulty));
                });
            }
            pl = computer;
        } else {
            if kind == 2 {
                while used.get(color as usize).copied().unwrap_or(false) {
                    color += 1;
                }
                crate::gamecpp::records::edit_options_player(l.slot.0, |r| r.mColor = color);
                color += 1;
            }
            pl = super::player_alloc::new(
                owner,
                super::player_alloc::NewKind::Human,
                super::global_objects::opt_player_name(l.slot.0),
                player_id as u32,
                sim_world,
            );
            if crate::gamecpp::records::options_player(l.slot.0).mIsLocal {
                crate::gamecpp::records::edit_state(st, |r| r.mLocalPlayer = player_id as i32);
            }
            if kind == 2 {
                super::records::with_player_mut(pl, |p| p.rts.mObserverMode = true, sim_world);
                super::records::with_player_mut(pl, |p| p.rts.mSeesAll = true, sim_world);
                crate::gamecpp::records::edit_options_player(l.slot.0, |r| r.mTeam = 0);
            }
        }
        super::set_player_color(pl, crate::gamecpp::records::options_player(l.slot.0).mColor as usize, sim_world);
        let civ_points = (crate::gamecpp::records::options(opt).mLoadType == 0
            && !super::records::player_rts(pl, sim_world).mObserverMode)
            .then(|| {
                crate::gamecpp::database::data().entry(WORLD_CIVILIZATION_BUILDER_POINTS as u32).mLongValue as u32
            });
        let level = crate::gamecpp::records::options(opt).mResources as i64 as i32 as usize;
        let initial = StartingResources {
            citizens: crate::gamecpp::records::options_player(l.slot.0).mStartingCitizens as i32,
            civ_points,
            caps: std::array::from_fn(|index| super::app_direct::resource_level_amount(level, index) as i32),
        };
        players_resize(player_id as usize + 1);
        {
            let value = (player_id + 1) as i32;
            crate::gamecpp::records::edit_state(st, |r| r.mNumPlayersMade = value)
        };
        store_player(player_id as usize, pl, Some(initial), sim_world);
        player_id += 1;
    }
    let mut player_id: u32 = 1;
    for i in 0..16 as u32 {
        copy_slot(l.slot.0, opt_slot(opt, i));
        let kind = crate::gamecpp::records::options_player(l.slot.0).mType;
        if kind != 1 && kind != 0 && kind != 2 {
            continue;
        }
        if crate::gamecpp::records::options_player(l.slot.0).mTeam > 0 && kind != 2 {
            let mut other_id: u32 = 1;
            for j in 0..16 as u32 {
                copy_slot(l.other.0, opt_slot(opt, j));
                let other_kind = crate::gamecpp::records::options_player(l.other.0).mType;
                if other_kind != 1 && other_kind != 0 && other_kind != 2 {
                    continue;
                }
                if other_kind != 2
                    && j != i
                    && crate::gamecpp::records::options_player(l.other.0).mTeam
                        == crate::gamecpp::records::options_player(l.slot.0).mTeam
                    && player_at(st, player_id) != player_at(st, other_id)
                {
                    super::app_direct::set_stance(
                        owner,
                        player_at(st, player_id),
                        player_at(st, other_id),
                        0,
                        false,
                        sim_world,
                    );
                }
                other_id += 1;
            }
        }
        player_id += 1;
    }
    let players = lists(|lists| lists.players.clone());
    let chat = {
        let world = &*sim_world;
        players
            .into_iter()
            .map(|player| {
                (
                    player,
                    ee_sim::ids::PlayerHandle::from_raw(player).is_some_and(|player| has_human_ally(world, player)),
                )
            })
            .collect::<Vec<_>>()
    };
    for (player, has_ally) in chat {
        super::records::with_player_mut(player, |p| p.saved.mChatType = u32::from(has_ally), sim_world);
    }
    // the speed option's factor (gameoptions.yaml speeds; an unknown option: the default speed's)
    let rules = super::options::option_rules();
    let speeds = rules.speeds.len() as u32;
    let speed = if crate::gamecpp::records::options(opt).mGameSpeed < speeds {
        crate::gamecpp::records::options(opt).mGameSpeed
    } else {
        rules.speed_default as u32
    };
    {
        let value = {
            let n = crate::gamecpp::database::data().rules.game_options.speeds[speed as usize].factor;
            if n.world_row < 0 {
                n.float
            } else {
                let e = crate::gamecpp::database::data().entry(n.world_row as u32);
                if n.world_value == 0 {
                    e.mFloatValue
                } else {
                    e.mFloatValue2
                }
            }
        };
        crate::gamecpp::records::edit_state(st, |r| r.mGameSpeed = value)
    };
    let (width, height) = super::options::map_dimensions_of(opt);
    let terrain = super::db_media::default_terrain();
    let (map, session) = super::map_more::map_new(
        owner,
        ee_sim::units::map_save::GridHeader { width, height, players: player_count(st) },
        terrain,
        sim_world,
    );
    {
        let value = map;
        crate::gamecpp::records::edit_state(st, |r| r.mMap = value)
    };
    let middle = 0.5f32 + ((width + height) as u32) as f32 * 0.5f32;
    crate::gamecpp::records::edit_state(st, |r| r.mMapCenter = Ge3DPoint::new(middle, middle, 0.0));
    {
        let value = super::new_scenario_manager(owner, sim_world);
        crate::gamecpp::records::edit_state(st, |r| r.mScenarioManager = value)
    };
    let environment = session.environment.clone();
    {
        let value = super::persistent::new_effect_manager(owner, &session);
        crate::gamecpp::records::edit_state(st, |r| r.mEffectManager = value)
    };
    {
        let value = super::persist_parts::new_calamities();
        crate::gamecpp::records::edit_state(st, |r| r.mCalamityHelper = value)
    };
    {
        let value = super::weather::new_manager(environment);
        crate::gamecpp::records::edit_state(st, |r| r.mEnvironmentManager = value)
    };
    let mut i: u32 = 0;
    while i < player_count(st) {
        let pl = player_at(st, i);
        if i == 0 {
            super::records::with_player_mut(pl, |p| p.rts.mSlot = ST_SLOT_NONE, sim_world);
        }
        if i == 1 {
            super::records::with_player_mut(pl, |p| p.rts.mSlot = ST_SLOT_SERVER, sim_world);
        }
        i += 1;
    }
    if crate::gamecpp::records::options(opt).mLoadType == 0 {
        let mut rmap_players = Vec::new();
        let mut local_index: u32 = 0;
        let mut i: u32 = 0;
        while i < player_count(st) {
            let pl = player_at(st, i);
            if !super::records::player_rts(pl, sim_world).mObserverMode {
                rmap_players.push(ee_sim::ids::PlayerHandle::from_raw(pl));
                if i as i32 == crate::gamecpp::records::state_record(st).mLocalPlayer {
                    local_index = (rmap_players.len() - 1) as u32;
                }
            }
            i += 1;
        }
        let interface = super::records::user_interface();
        {
            let value = interface.seed() as i64 as i32;
            crate::gamecpp::records::edit_state(st, |r| r.mRandomSeed = value)
        };
        let mut place = [0.0f32; 3];
        let (seed, map) = (
            crate::gamecpp::records::state_record(st).mRandomSeed,
            crate::gamecpp::records::state_record(st).mMap as P,
        );
        let generator = super::wstr::c_string(opt + super::global_objects::OPT_MAP_TYPE);
        let catalog = interface.generators.clone();
        drop(interface);
        super::rmap_host::create_random_map(
            owner,
            crate::gamecpp::records::options(opt).mEpochStart,
            &rmap_players,
            local_index as u32,
            catalog.script(generator.as_ref().map_or(&[][..], |name| name.as_bytes())),
            (seed as u32, map),
            &mut place,
            sim_world,
        );
        crate::gamecpp::records::edit_state(st, |r| r.mMapCenter = Ge3DPoint { x: place[0], y: place[1], z: place[2] });
    }
    if crate::gamecpp::records::options(opt).mLoadType == 3 {
        crate::gamecpp::records::edit_state(st, |r| r.mNumPlayersMade = 3);
    }
    let mine = crate::gamecpp::records::state_options_ptr(st);
    super::options::assign(owner, mine, opt, sim_world);
    for i in 0..16 {
        // the game's options hold the engines played (a saved game shows them)
        if engines[i] >= 0 {
            {
                let value = engines[i] as u32;
                crate::gamecpp::records::edit_options_player(opt_slot(mine, i as u32), |r| r.mEngine = value)
            };
        }
    }
    if crate::gamecpp::records::options(opt).mEpochStart
        == ({
            let world = &*sim_world;
            world.tech().epoch_count()
        })
    {
        // random
        // a URandomIntegers (its constructor's constants) seeded with the interface's seed (its low 32 bits)
        let mut random = ee_base::random::LcgRandom {
            seed: super::records::user_interface().seed() as i64 as u32,
            multiplier: 0x343fd,
            modulus: 0x8000_0000,
            increment: 0x269ec3,
        };
        // SAFETY: our own generator
        {
            let value = super::urandom_int(&mut random, 0, crate::gamecpp::records::options(opt).mEpochEnd as i32);
            crate::gamecpp::records::edit_options(mine, |r| r.mEpochStart = value)
        };
    }
    if crate::gamecpp::records::options(opt).mRevealMap {
        crate::gamecpp::records::edit_state(st, |r| r.mRevealMap = true);
    }
}

/// The lobby has its own lock. Finish the world edit before acquiring it.
/// Dropping only the writer here used to let a UI command take the gate
/// while the loader still held the store, blocking both on reacquisition.
pub(crate) fn set_default_scenario(shared: &ee_sim::world::game_hooks::SharedWorld) {
    super::entry_options_write_lock(true, shared);
    // SAFETY: the lobby's options
    super::records::edit_lobby_options(shared, |lobby| lobby.mLoadType = 1);
    let mut full = b"ScenDefault".to_vec();
    full.extend_from_slice(gobj::gScenarioExtension);
    let map_type =
        super::records::world_handle(shared) + core::mem::offset_of!(gobj::WorldM, mLobbyOptions) + gobj::OPT_MAP_TYPE;
    wstr::assign(map_type, &full);
    super::entry_options_write_lock(false, shared);
}

/// Create's C++ locals (made before the first call, as the C++'s were).
struct Locals {
    slot: super::OwnedPtr,
    other: super::OwnedPtr,
    archive: super::OwnedPtr<crate::menu::file_archive::ArchiveKey>,
    campaign_file: super::OwnedPtr,
    map_name: super::OwnedPtr,
    computer_name: super::OwnedPtr,
    campaign: super::OwnedPtr<crate::campaign::CampaignKey>,
}

#[derive(Clone, Copy)]
pub(crate) enum Start {
    New,
    Loaded(ee_sim::save_versions::LoadSource),
}

/// State that must survive the interval between a successful load and the
/// receiving world's startup, including teardown of the previous game.
pub(crate) struct Launch {
    pub(crate) start: Start,
    pub(crate) teams: ee_sim::app::teams::Teams,
    pub(crate) pending_replants: Vec<u32>,
}

/// EEGameState::Create: a saved game, scenario or campaign scenario loaded (the error message set on failure), or
/// the players, teams, managers and random map of a new game made. Keep the source on success.
pub(crate) fn create(
    owner: &'static crate::sim_world::WorldCell,
    state: StagedGame,
    opt: P,
    err: P,
    sim_world: &mut ee_sim::World,
) -> Option<Launch> {
    let st = state.address();
    let l = Locals {
        slot: super::OwnedPtr::new(super::options_player_new(), super::options_player_delete),
        other: super::OwnedPtr::new(super::options_player_new(), super::options_player_delete),
        archive: super::OwnedPtr::new(crate::menu::file_archive::create(None), crate::menu::file_archive::delete),
        campaign_file: super::OwnedPtr::new(super::str_new(), super::str_free),
        map_name: super::OwnedPtr::new(super::str_new(), super::str_free),
        computer_name: super::OwnedPtr::new(super::str_new(), super::str_free),
        campaign: super::OwnedPtr::new(super::campaign_new(), super::campaign_delete),
    };
    let mut file = super::file_spec_new();
    initialize(state);
    if owner.try_physics().is_some() {
        ({
            let world = &mut *sim_world;
            world.units_mut().set_pool_size(500, 40)
        });
    }
    if crate::gamecpp::records::options(opt).mLoadType == 5 {
        crate::gamecpp::records::edit_options(opt, |r| r.mLoadType = 3);
    }
    let load_type = crate::gamecpp::records::options(opt).mLoadType;
    let result = if load_type != 0 && load_type != 3 && load_type != 5 {
        create_loaded(owner, state, opt, err, &mut file, &l, sim_world)
    } else {
        create_new(owner, st, opt, &l, sim_world);
        Some(Launch { start: Start::New, teams: Vec::new(), pending_replants: Vec::new() })
    };
    super::file_spec_delete(file);
    drop(l);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn the_tail_is_the_classes_order() {
        // +0x4c0..+0x502 of the 32-bit original; the pointers' and longs' widths are the platform's
        let p = std::mem::size_of::<usize>();
        let l = std::mem::size_of::<i32>();
        assert_eq!(offset_of!(ee_sim::records::EeGameStateFields, mZoom), 5 * p);
        assert_eq!(offset_of!(ee_sim::records::EeGameStateFields, mLocalPlayer), 5 * p + 12);
        assert_eq!(offset_of!(ee_sim::records::EeGameStateFields, mHerdIDCounter), 5 * p + 12 + 6 * l);
        assert_eq!(offset_of!(ee_sim::records::EeGameStateFields, mRevealMap), 5 * p + 12 + 6 * l + 10);
    }

    #[test]
    fn a_scenarios_people_take_its_open_players_in_order() {
        // World, then four players; the second options slot (player 2) is kept for the computer
        let present = |index: u32| (1..5).contains(&index);
        let kept = |k: u32| k == 1;
        assert_eq!(scenario_seats(0, kept, present), Ok(vec![]));
        assert_eq!(scenario_seats(3, kept, present), Ok(vec![1, 3, 4]));
        // the first options slot is never skipped
        assert_eq!(scenario_seats(1, |_| true, present), Ok(vec![1]));
    }

    #[test]
    fn more_people_than_a_scenarios_players_are_refused() {
        // an Art of Conquest scenario: World and one open player, the rest kept for the computer
        let present = |index: u32| (1..4).contains(&index);
        let kept = |k: u32| k >= 1;
        assert_eq!(scenario_seats(1, kept, present), Ok(vec![1]));
        assert_eq!(scenario_seats(2, kept, present), Err(1));
        // past the game's players, or a NULL player between
        assert_eq!(scenario_seats(4, |_| false, present), Err(3));
        assert_eq!(scenario_seats(2, |_| false, |index| index == 1), Err(1));
    }
}
