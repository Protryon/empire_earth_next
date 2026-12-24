//! The game state's own bodies (was EEGameState.cpp, 0x1304e4..0x131b7c): `Create` (a saved game, a scenario or a
//! campaign scenario loaded, or the players, teams, managers and random map of a new game made from the options),
//! `Init`, `Clear`, `Reset`, `RepairRestorables` and the two manager setters. Each C++ call or member is a case of
//! EEGameState.cpp's `EEGameStateOp`; EEGameState's methods forward here.
//!
//! The state is the World's [`StagedGame`](ee_sim::world::state::StagedGame).

// the C++'s own casts and loops, kept as written
#![allow(clippy::unnecessary_cast, clippy::needless_range_loop, clippy::bool_comparison)]

use ee_base::fs::spec::TempSpec;
use ee_base::math::types::Ge3DPoint;
use ee_base::string_ids;
use ee_data::world_constants::EEWorldConstant::kWorldCivilizationBuilderPoints;
use ee_net::net::msgmgr::{SLOT_NONE, SLOT_SERVER};
use ee_sim::ids::{CalamityHelperHandle, EnvironmentHandle};
use ee_sim::ids::{LobbySeat, PlayerHandle, PlayerId};
use ee_sim::tech::calamity_helper::CalamityHelper;
use ee_sim::units::player_body::StartingResources;
use ee_sim::units::player_lists::has_human_ally;

use super::global_objects as gobj;
use super::wstr;
use super::P;
use crate::ui_host::data_file::DataFile;

use ee_sim::world::restore::Restorable;

/// The staged player in slot `i`, if any.
pub fn player(i: usize, sim_world: &ee_sim::World) -> Option<PlayerHandle> {
    sim_world.staged_game.players.get(i).copied().flatten()
}

/// Puts a player in a slot of the staged game.
pub fn player_set(i: usize, handle: PlayerHandle, initial: Option<StartingResources>, sim_world: &mut ee_sim::World) {
    sim_world.staged_game.players[i] = Some(handle);
    ee_sim::units::player_body::StagePlayer { index: i, handle, initial }.stage(sim_world);
}

/// The options' slot `i` (an `EEGameOptionsPlayer*`).
fn opt_slot(opt: P, seat: LobbySeat) -> P {
    super::global_objects::opt_slot(opt, seat)
}

/// `theSlot = inOptions.players[i]` (the whole slot, its name too).
fn copy_slot(dst: P, src: P) {
    super::opt_player_assign(dst, src);
}

/// `gResource->GetString(keeCouldntOpenFile, outError)` then `"%s\n\"%s\""` of it and the file.
fn couldnt_open(err: P, file: P) {
    wstr::resource(err, string_ids::IDS_FILE_COULDNT_BE_OPENED);
    let mut out = wstr::bytes(err);
    out.extend_from_slice(b"\n\"");
    out.extend_from_slice(&wstr::bytes(file));
    out.push(b'"');
    wstr::assign(err, &out);
}

fn res_string_verify(dst: P, id_line: (u32, u32)) {
    if !wstr::resource(dst, id_line.0) {
        ee_base::error::verify("Empire Earth.cpp", id_line.1, "GetString == keseOK");
    }
}

/// The spec's file named as the game's options name it. False for a name that is not a plain file name (the options can
/// come from another player's machine): the spec is left without one.
fn set_file_name(file: &mut DataFile, name: &[u8]) -> bool {
    let plain = ee_base::fs::is_plain_file_name(name);
    file.set_name(if plain { name } else { b"" });
    plain
}

fn campaign_file_name(dst: P, opt: P) {
    let mut full = b"Campaigns\\".to_vec();
    full.extend_from_slice(&wstr::bytes(opt + gobj::OPT_CAMPAIGN_NAME));
    full.extend_from_slice(gobj::gCampaignExtension);
    wstr::assign(dst, &full);
}

fn campaign_load(l: &Locals, err: P, sim_world: &mut ee_sim::World) -> bool {
    super::campaign_loads(l.campaign_file.0, err, sim_world)
}

/// The campaign's archive added to the data path.
fn add_archive(file: &DataFile) {
    file.add_to_data_path();
    super::startup::set_data_paths();
}

/// EEGameState::Init: the settings' defaults (normal speed and zoom, no map, managers, teams or loaded players, a
/// fresh checksum).
pub(crate) fn initialize(sim_world: &mut ee_sim::World) {
    let staged = &mut sim_world.staged_game.fields;
    staged.game_speed = 1.0;
    staged.map = None;
    staged.zoom = 1.0;
    staged.scenario_manager = None;
    staged.environment_manager = None;
    staged.effect_manager = 0;
    staged.calamity_helper = None;
    staged.local_player = 0;
    staged.random_seed = 0;
    staged.major_version = 0;
    staged.minor_version = 0;
    staged.time_of_day = 0.35;
    staged.num_players_made = 3;
    staged.c4fa = 0;
    staged.b4fb = false;
    staged.is_loaded_game = false;
    staged.in_scenario_editor = false;
    staged.teams_locked = true;
    staged.unit_improvements_allowed = true;
    staged.using_carbon = false;
    staged.reveal_map = false;
    staged.b501 = false;
    staged.town_id_counter = 0;
    staged.herd_id_counter = 0;
    sim_world.staged_game.closed.clear();
    sim_world.staged_game.checksum.clear();
    sim_world.staged_game.checksum.verbose = false;
}

/// EEGameState::Reset: the map, the managers and the player list forgotten (not deleted).
pub(crate) fn reset(sim_world: &mut ee_sim::World) {
    let staged = &mut sim_world.staged_game.fields;
    staged.map = None;
    staged.scenario_manager = None;
    staged.environment_manager = None;
    staged.effect_manager = 0;
    staged.calamity_helper = None;
    sim_world.staged_game.players.clear();
}

/// EEGameState::Clear: the map, the scenario, effect, calamity and weather managers and every player deleted, then
/// the state's defaults (Init) and Reset.
pub(crate) fn clear(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    if let Some(map) = sim_world.staged_game.fields.map {
        super::app_direct_ops::st_delete_map(owner, map, sim_world);
    }
    sim_world.staged_game.fields.map = None;
    if let Some(manager) = sim_world.staged_game.fields.scenario_manager.take() {
        super::delete_scenario(manager, sim_world);
    }
    super::app_direct_ops::st_delete_effects(sim_world.staged_game.fields.effect_manager as P, sim_world);
    sim_world.staged_game.fields.effect_manager = 0;
    if let Some(helper) = sim_world.staged_game.fields.calamity_helper.take() {
        sim_world.calamity_helpers.remove(helper);
    }
    if let Some(manager) = sim_world.staged_game.fields.environment_manager.take() {
        super::delete_environment(owner, manager, sim_world);
    }
    // Clear abandons the loaded state. Reset alone hands it to the world
    // and must retain the work scheduled for the first physics tick.
    ee_sim::World::abandon_load(sim_world);
    let mut i: u32 = 0;
    while (i as usize) < sim_world.staged_game.players.len() {
        if let Some(player) = player(i as usize, sim_world) {
            super::player_alloc::delete(owner, player, sim_world);
        }
        i += 1;
    }
    sim_world.staged_game.players.clear();
    initialize(sim_world);
    reset(sim_world);
}

/// EEGameState::RepairRestorables: every restorable repairs its pointers with the loaded save's versions.
pub fn state_repair_restorables(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    // Read one entry per iteration. Repairs can append to this same queue
    // and must be able to borrow the receiving World before returning.
    let mut repairs = ee_sim::units::dop_calls::RepairWalk::default();
    while let Some(r) = {
        let world = &mut *sim_world;
        repairs.advance(world)
    } {
        match r {
            Restorable::Effects(m) => {
                // a loaded EEEffectManager: its one member, rust, at offset 0 (no vtable)
                if let Some(rust) = super::fx_world::manager_in(m as usize) {
                    let _ = rust.repair(&ee_sim::world::WorldRead::for_outputs(sim_world), sim_world);
                }
            }
            Restorable::Environment(m) => {
                super::weather::env_repair(owner, m, sim_world);
            }
            Restorable::Calamities(helper) => {
                super::persist_parts::pch_repair(owner, helper, sim_world);
            }
            Restorable::Doppelganger(r) => {
                if let Some(repair) = r.deliver(owner, sim_world) {
                    let handle = repair.handle();
                    let graphics = sim_world.graphics();
                    let frames =
                        graphics.lookup(handle).map(|_| graphics.models().frame(graphics.main(handle), 0).count);
                    repairs.model_loaded(repair, frames);
                }
            }
        }
    }
}

/// EEGameState::SetCalamityHelper: the old helper reset and deleted (unless it is the new one).
pub(crate) fn set_calamity_helper(helper: CalamityHelperHandle, sim_world: &mut ee_sim::World) {
    let old = sim_world.staged_game.fields.calamity_helper.replace(helper);
    if let Some(old) = old.filter(|&old| old != helper) {
        sim_world.calamity_helpers.remove(old);
    }
}

/// EEGameState::SetEnvironmentManager: the old manager deleted.
pub(crate) fn set_environment(
    owner: &crate::sim_world::WorldCell,
    manager: EnvironmentHandle,
    sim_world: &mut ee_sim::World,
) {
    if let Some(old) = sim_world.staged_game.fields.environment_manager.replace(manager) {
        super::delete_environment(owner, old, sim_world);
    }
}

/// Not in the original (PR #4): the campaign archive keeps its scenarios under
/// `Scenarios\<prefix><name>`, and the map type is the file name the scenario intro form found; a scenario that is
/// also extracted on disk loses that directory, so the archive's lookup by the bare map type misses. Retried with
/// `Scenarios\` in front.
fn find_archived_scenario(map: &[u8]) -> Option<DataFile> {
    DataFile::find(&[b"Scenarios\\", map].concat()).ok()
}

/// The saved game, scenario or campaign scenario of the options loaded (`inOptions.load_type` 1, 2, 4).
fn create_loaded(
    owner: &'static crate::sim_world::WorldCell,
    opt: P,
    err: P,
    l: &Locals,
    sim_world: &mut ee_sim::World,
) -> Option<Launch> {
    crate::ui_runtime::ui_objects::ui_set_load_progress(0.1);
    crate::ui_runtime::ui_objects::ui_set_loading_text(string_ids::IDS_LOADING_GAME as i32);
    let map_type = wstr::bytes(opt + gobj::OPT_MAP_TYPE);
    let in_folder = |folder: &[u8]| {
        let mut file = DataFile(TempSpec::startup_file(folder, b""));
        set_file_name(&mut file, &map_type).then_some(file)
    };
    let file = match crate::gamecpp::records::options(opt).load_type {
        2 => in_folder(b"data\\Saved Games\\"),
        4 => DataFile::find(&map_type).ok().or_else(|| {
            campaign_file_name(l.campaign_file.0, opt);
            if !campaign_load(l, err, sim_world) {
                couldnt_open(err, l.campaign_file.0);
                return None;
            }
            let Ok(archive) = DataFile::find(&wstr::bytes(l.campaign_file.0)) else {
                couldnt_open(err, l.campaign_file.0);
                return None;
            };
            add_archive(&archive);
            DataFile::find(&map_type).ok().or_else(|| find_archived_scenario(&map_type))
        }),
        _ => in_folder(b"data\\Scenarios\\"),
    };
    let opened = file.and_then(|mut file| {
        file.file().as_file_mut().open(ee_base::lle_enums::FileAccess::Read).is_ok().then_some(file)
    });
    let Some(mut file) = opened else {
        res_string_verify(err, (string_ids::IDS_FILE_COULDNT_BE_OPENED, 765));
        return None;
    };
    if !super::persist_save::validate(file.file(), err, sim_world) {
        return None;
    }
    let launch = super::persist_save::load_state(file.file(), sim_world, owner);
    if launch.is_none() && !super::persist_save::tell_missing_mods(file.file(), err, sim_world) {
        res_string_verify(err, (string_ids::IDS_SAVE_GAME_ISNT_VALID, 759));
    }
    let launch = launch?;
    let mine = crate::gamecpp::records::state_options_ptr();
    if crate::gamecpp::records::options(opt).load_type == 2 {
        if wstr::len(mine + gobj::OPT_CAMPAIGN_NAME) > 0 && crate::gamecpp::records::options(mine).campaign_checksum > 0
        {
            campaign_file_name(l.campaign_file.0, mine);
            if campaign_load(l, err, sim_world) {
                if let Ok(archive) = DataFile::find(&wstr::bytes(l.campaign_file.0)) {
                    add_archive(&archive);
                } else {
                    couldnt_open(err, l.campaign_file.0);
                    return None;
                }
            } else {
                couldnt_open(err, l.campaign_file.0);
                return None;
            }
        }
    } else if crate::gamecpp::records::options(opt).load_type == 4 {
        if !super::options::campaign_map_name(opt, l.map_name.0) {
            wstr::assign(l.map_name.0, b"");
        }
        {
            let value = crate::gamecpp::records::options(opt).campaign_checksum;
            crate::gamecpp::records::edit_options(mine, |r| r.campaign_checksum = value)
        };
        wstr::assign_from(mine + gobj::OPT_CAMPAIGN_NAME, opt + gobj::OPT_CAMPAIGN_NAME);
        wstr::assign_from(mine + gobj::OPT_SCENARIO_NAME, opt + gobj::OPT_SCENARIO_NAME);
        wstr::assign_from(mine + gobj::OPT_MAP_NAME, l.map_name.0);
        crate::gamecpp::records::edit_options(mine, |r| r.is_scenario_game = true);
        {
            let value = crate::gamecpp::records::options(opt).difficulty;
            crate::gamecpp::records::edit_options(mine, |r| r.difficulty = value)
        };
    } else {
        crate::gamecpp::records::edit_options(mine, |r| r.is_scenario_game = true);
        // the launch's humans and observers, each on one of the scenario's open players
        let people: Vec<LobbySeat> = LobbySeat::all()
            .filter(|&seat| {
                copy_slot(l.slot.0, opt_slot(opt, seat));
                let kind = crate::gamecpp::records::options_player(l.slot.0).kind;
                kind == 1 || kind == 2
            })
            .collect();
        let seats = scenario_seats(
            people.len(),
            |k| crate::gamecpp::records::options_player(opt_slot(mine, k)).b36,
            |id| player(id.index(), sim_world).is_some(),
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
        for (&seat, &id) in people.iter().zip(&seats) {
            copy_slot(l.slot.0, opt_slot(opt, seat));
            let pl = player(id.index(), sim_world);
            let name_off = gobj::opt_slot_name(0, seat) - gobj::opt_slot(0, seat);
            let name = wstr::bytes(l.slot.0 + name_off);
            if let Some(player) = pl {
                ee_sim::units::player_body::RosterRepair::claim_slot(sim_world, player, &name);
            }
            copy_slot(l.other.0, opt_slot(mine, seat));
            {
                let value = crate::gamecpp::records::options_player(l.slot.0).kind;
                crate::gamecpp::records::edit_options_player(l.other.0, |r| r.kind = value)
            };
            super::server_direct::player_name_copy(l.other.0, l.slot.0);
            copy_slot(opt_slot(mine, seat), l.other.0);
        }
    }
    Some(launch)
}

/// The game players (by index) of a scenario's `people` humans and observers, in slot order, as `EEGameState::Create`
/// walks them: from player 1 on, a player whose seat in the options (never the first) is `kept` for the computer
/// (`b36`) is skipped. `Err` with the count seated when a person would get no player (`present` false: past the
/// game's players, or a NULL one).
fn scenario_seats(
    people: usize,
    kept: impl Fn(LobbySeat) -> bool,
    present: impl Fn(PlayerId) -> bool,
) -> Result<Vec<PlayerId>, usize> {
    let mut open = LobbySeat::all().filter(|&seat| seat == LobbySeat::HOST || !kept(seat)).map(LobbySeat::player);
    let mut seats = Vec::with_capacity(people);
    for _ in 0..people {
        match open.next() {
            Some(player) if present(player) => seats.push(player),
            _ => return Err(seats.len()),
        }
    }
    Ok(seats)
}

/// A new game's players, teams, managers and (for a random map) map made from the options (`load_type` 0, 3).
fn create_new(owner: &'static crate::sim_world::WorldCell, opt: P, l: &Locals, sim_world: &mut ee_sim::World) {
    crate::ui_runtime::ui_objects::ui_set_load_progress(0.1);
    crate::ui_runtime::ui_objects::ui_set_loading_text(string_ids::IDS_CREATING_WORLD as i32);
    let mut used = [false; 16];
    for seat in LobbySeat::all() {
        copy_slot(l.slot.0, opt_slot(opt, seat));
        if crate::gamecpp::records::options_player(l.slot.0).kind == 1 {
            if let Some(u) = used.get_mut(crate::gamecpp::records::options_player(l.slot.0).color as usize) {
                *u = true;
            }
        }
    }
    sim_world.staged_game.players.resize(1, None);
    sim_world.staged_game.fields.num_players_made = 1;
    player_set(
        0,
        super::player_alloc::new(
            owner,
            super::player_alloc::NewKind::Human,
            wstr::WStr::from_text(b"World").0,
            0,
            sim_world,
        ),
        None,
        sim_world,
    );
    let mut player_id: u32 = 1;
    let mut color: u32 = 0;
    let mut engines = [-1 as i32; 16];
    for place in LobbySeat::all() {
        copy_slot(l.slot.0, opt_slot(opt, place));
        let kind = crate::gamecpp::records::options_player(l.slot.0).kind;
        if kind != 1 && kind != 0 && kind != 2 {
            continue;
        }
        let pl;
        let local_engine = if kind == 1 && super::records::options_player(l.slot.0).is_local {
            crate::sim_driver::driver::driver().and_then(|driver| driver.local_engine())
        } else {
            None
        };
        if kind == 0 || local_engine.is_some() {
            // EE-SIM may run the local seat with an AI. Its name, color,
            // map-generation slot and local player index stay the same.
            let name = if local_engine.is_some() {
                sim_world.staged_game.fields.local_player = player_id as i32;
                super::global_objects::opt_player_name(l.slot.0)
            } else {
                while used.get(color as usize).copied().unwrap_or(false) {
                    color += 1;
                }
                super::records::edit_options_player(l.slot.0, |r| r.color = color);
                color += 1;
                super::wstr::resource(l.computer_name.0, string_ids::IDS_COMPUTER);
                l.computer_name.0
            };
            let computer =
                super::player_alloc::new(owner, super::player_alloc::NewKind::Computer, name, player_id, sim_world);
            let seed = super::records::user_interface().seed() as i64;
            // (the C++'s `unsigned long` arguments and result)
            let seat = crate::gamecpp::records::options_player(l.slot.0);
            let [engine, seed, slot, id] =
                [local_engine.map_or(seat.engine as i64, i64::from), seed, place.raw().into(), player_id as i64]
                    .map(|v| v as u32 as u64);
            let choice =
                crate::cp_engine::cp_engine_resolve(&sim_world.shared.log, engine, seed, slot, id) as u32 as i64;
            let cp = ee_sim::ai::CpHandle::resolve(sim_world, computer).expect("new computer player");
            crate::ai_host::engine_set(owner, cp, choice as u64, sim_world);
            engines[place.index()] = choice as u32 as i32;
            if let Some(difficulty) = seat.computer_difficulty {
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
                crate::gamecpp::records::edit_options_player(l.slot.0, |r| r.color = color);
                color += 1;
            }
            pl = super::player_alloc::new(
                owner,
                super::player_alloc::NewKind::Human,
                super::global_objects::opt_player_name(l.slot.0),
                player_id as u32,
                sim_world,
            );
            if crate::gamecpp::records::options_player(l.slot.0).is_local {
                sim_world.staged_game.fields.local_player = player_id as i32;
            }
            if kind == 2 {
                super::records::with_player_mut(pl, |p| p.rts.observer_mode = true, sim_world);
                super::records::with_player_mut(pl, |p| p.rts.sees_all = true, sim_world);
                crate::gamecpp::records::edit_options_player(l.slot.0, |r| r.team = 0);
            }
        }
        super::set_player_color(pl, crate::gamecpp::records::options_player(l.slot.0).color as usize, sim_world);
        let civ_points = (crate::gamecpp::records::options(opt).load_type == 0
            && !super::records::player_rts(pl, sim_world).observer_mode)
            .then(|| crate::gamecpp::database::data().entry(kWorldCivilizationBuilderPoints as u32).long_value as u32);
        let level = crate::gamecpp::records::options(opt).resources as i64 as i32 as usize;
        let initial = StartingResources {
            citizens: crate::gamecpp::records::options_player(l.slot.0).starting_citizens as i32,
            civ_points,
            caps: std::array::from_fn(|index| super::app_direct::resource_level_amount(level, index) as i32),
        };
        sim_world.staged_game.players.resize(player_id as usize + 1, None);
        sim_world.staged_game.fields.num_players_made = (player_id + 1) as i32;
        player_set(player_id as usize, pl, Some(initial), sim_world);
        player_id += 1;
    }
    let mut player_id: u32 = 1;
    for place in LobbySeat::all() {
        copy_slot(l.slot.0, opt_slot(opt, place));
        let kind = crate::gamecpp::records::options_player(l.slot.0).kind;
        if kind != 1 && kind != 0 && kind != 2 {
            continue;
        }
        if crate::gamecpp::records::options_player(l.slot.0).team > 0 && kind != 2 {
            let mut other_id: u32 = 1;
            for other in LobbySeat::all() {
                copy_slot(l.other.0, opt_slot(opt, other));
                let other_kind = crate::gamecpp::records::options_player(l.other.0).kind;
                if other_kind != 1 && other_kind != 0 && other_kind != 2 {
                    continue;
                }
                if other_kind != 2
                    && other != place
                    && crate::gamecpp::records::options_player(l.other.0).team
                        == crate::gamecpp::records::options_player(l.slot.0).team
                    && player(player_id as usize, sim_world) != player(other_id as usize, sim_world)
                {
                    super::app_direct::set_stance(
                        owner,
                        player(player_id as usize, sim_world).expect("live player"),
                        player(other_id as usize, sim_world),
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
    let chat: Vec<_> = sim_world
        .staged_game
        .players
        .iter()
        .flatten()
        .map(|&player| (player, has_human_ally(sim_world, player)))
        .collect();
    for (player, has_ally) in chat {
        super::records::with_player_mut(player, |p| p.saved.chat_type = u32::from(has_ally), sim_world);
    }
    // the speed option's factor (gameoptions.yaml speeds; an unknown option: the default speed's)
    let rules = super::options::option_rules();
    let speeds = rules.speeds.len() as u32;
    let speed = if crate::gamecpp::records::options(opt).game_speed < speeds {
        crate::gamecpp::records::options(opt).game_speed
    } else {
        rules.speed_default as u32
    };
    sim_world.staged_game.fields.game_speed = {
        let n = crate::gamecpp::database::data().rules.game_options.speeds[speed as usize].factor;
        if n.world_row < 0 {
            n.float
        } else {
            let e = crate::gamecpp::database::data().entry(n.world_row as u32);
            if n.world_value == 0 {
                e.float_value
            } else {
                e.float_value2
            }
        }
    };
    let (width, height) = super::options::map_dimensions_of(opt);
    let terrain = super::db_media::default_terrain();
    let (map, session) = super::map_more::map_new(
        owner,
        ee_sim::units::map_save::GridHeader { width, height, players: sim_world.staged_game.players.len() as u32 },
        terrain,
        sim_world,
    );
    sim_world.staged_game.fields.map = Some(map);
    let middle = 0.5f32 + ((width + height) as u32) as f32 * 0.5f32;
    sim_world.staged_game.fields.map_center = Ge3DPoint::new(middle, middle, 0.0);
    sim_world.staged_game.fields.scenario_manager = Some(ee_sim::scenario::entry::create_manager(sim_world));
    let environment = session.environment.clone();
    sim_world.staged_game.fields.effect_manager = super::persistent::new_effect_manager(owner, &session);
    sim_world.staged_game.fields.calamity_helper = Some(sim_world.calamity_helpers.insert(CalamityHelper::new(None)));
    sim_world.staged_game.fields.environment_manager = Some(super::weather::new_manager(environment, sim_world));
    let mut i: u32 = 0;
    while (i as usize) < sim_world.staged_game.players.len() {
        let pl = player(i as usize, sim_world);
        if i == 0 {
            super::records::with_player_mut(pl, |p| p.rts.slot = SLOT_NONE, sim_world);
        }
        if i == 1 {
            super::records::with_player_mut(pl, |p| p.rts.slot = SLOT_SERVER, sim_world);
        }
        i += 1;
    }
    if crate::gamecpp::records::options(opt).load_type == 0 {
        let mut rmap_players = Vec::new();
        let mut local_index: u32 = 0;
        let mut i: u32 = 0;
        while (i as usize) < sim_world.staged_game.players.len() {
            let pl = player(i as usize, sim_world);
            if !super::records::player_rts(pl, sim_world).observer_mode {
                rmap_players.push(pl);
                if i as i32 == sim_world.staged_game.fields.local_player {
                    local_index = (rmap_players.len() - 1) as u32;
                }
            }
            i += 1;
        }
        let interface = super::records::user_interface();
        sim_world.staged_game.fields.random_seed = interface.seed() as i64 as i32;
        let mut place = [0.0f32; 3];
        let seed = sim_world.staged_game.fields.random_seed;
        let generator = super::wstr::c_string(opt + super::global_objects::OPT_MAP_TYPE);
        let catalog = interface.generators.clone();
        drop(interface);
        super::rmap_host::create_random_map(
            owner,
            crate::gamecpp::records::options(opt).epoch_start,
            &rmap_players,
            local_index as u32,
            catalog.script(generator.as_ref().map_or(&[][..], |name| name.as_bytes())),
            (seed as u32, map),
            &mut place,
            sim_world,
        );
        sim_world.staged_game.fields.map_center = Ge3DPoint { x: place[0], y: place[1], z: place[2] };
    }
    if crate::gamecpp::records::options(opt).load_type == 3 {
        sim_world.staged_game.fields.num_players_made = 3;
    }
    let mine = crate::gamecpp::records::state_options_ptr();
    super::options::assign(owner, mine, opt, sim_world);
    for seat in LobbySeat::all() {
        // the game's options hold the engines played (a saved game shows them)
        if let Ok(engine) = u32::try_from(engines[seat.index()]) {
            crate::gamecpp::records::edit_options_player(opt_slot(mine, seat), |r| r.engine = engine);
        }
    }
    if crate::gamecpp::records::options(opt).epoch_start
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
            let value = super::urandom_int(&mut random, 0, crate::gamecpp::records::options(opt).epoch_end as i32);
            crate::gamecpp::records::edit_options(mine, |r| r.epoch_start = value)
        };
    }
    if crate::gamecpp::records::options(opt).reveal_map {
        sim_world.staged_game.fields.reveal_map = true;
    }
}

/// The lobby's options name the map editor's default scenario, in one edit of the World.
pub(crate) fn set_default_scenario(sim_world: &ee_sim::World) {
    let name = [&b"ScenDefault"[..], gobj::gScenarioExtension].concat();
    gobj::with_lobby_options(&sim_world.shared, |options| options.select_default_scenario(true, &name));
}

/// Create's C++ locals (made before the first call, as the C++'s were).
struct Locals {
    slot: super::OwnedPtr,
    other: super::OwnedPtr,
    campaign_file: super::OwnedPtr,
    map_name: super::OwnedPtr,
    computer_name: super::OwnedPtr,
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
    opt: P,
    err: P,
    sim_world: &mut ee_sim::World,
) -> Option<Launch> {
    let l = Locals {
        slot: super::OwnedPtr::new(super::options_player_new(), super::options_player_delete),
        other: super::OwnedPtr::new(super::options_player_new(), super::options_player_delete),
        campaign_file: super::OwnedPtr::new(super::str_new(), super::str_free),
        map_name: super::OwnedPtr::new(super::str_new(), super::str_free),
        computer_name: super::OwnedPtr::new(super::str_new(), super::str_free),
    };
    initialize(sim_world);
    if owner.try_physics().is_some() {
        ({
            let world = &mut *sim_world;
            world.units_mut().set_pool_size(500, 40)
        });
    }
    if crate::gamecpp::records::options(opt).load_type == 5 {
        crate::gamecpp::records::edit_options(opt, |r| r.load_type = 3);
    }
    let load_type = crate::gamecpp::records::options(opt).load_type;
    let result = if load_type != 0 && load_type != 3 && load_type != 5 {
        create_loaded(owner, opt, err, &l, sim_world)
    } else {
        create_new(owner, opt, &l, sim_world);
        Some(Launch { start: Start::New, teams: Vec::new(), pending_replants: Vec::new() })
    };
    drop(l);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn the_game_s_file_is_named_by_a_plain_name_only() {
        let mut file = DataFile(TempSpec::startup());
        let named = [&b"Island Wars.scn"[..], b"..\\Island Wars.scn", b"C:x.ees", b""].map(|name| {
            let plain = set_file_name(&mut file, name);
            (plain, file.name().to_vec())
        });
        let none = || (false, Vec::new());
        assert_eq!(named, [(true, b"Island Wars.scn".to_vec()), none(), none(), none()]);
    }

    #[test]
    fn the_tail_is_the_classes_order() {
        // the original's order from +0x4c0 to +0x502; the links stand before it
        let l = std::mem::size_of::<i32>();
        let first = offset_of!(ee_sim::records::EeGameStateFields, zoom);
        assert!(offset_of!(ee_sim::records::EeGameStateFields, scenario_manager) < first);
        assert_eq!(offset_of!(ee_sim::records::EeGameStateFields, local_player), first + 12);
        assert_eq!(offset_of!(ee_sim::records::EeGameStateFields, herd_id_counter), first + 12 + 6 * l);
        assert_eq!(offset_of!(ee_sim::records::EeGameStateFields, reveal_map), first + 12 + 6 * l + 10);
    }

    #[test]
    fn a_staged_game_is_its_worlds_and_ends_with_a_reset() {
        let (mut first, mut second) = (ee_sim::World::new(), ee_sim::World::new());
        for world in [&mut first, &mut second] {
            initialize(world);
            world.staged_game.fields.map = ee_sim::ids::MapHandle::from_raw(5);
            world.staged_game.fields.game_speed = 2.0;
            world.staged_game.checksum.push(b"one", 7);
        }
        // The start takes the objects over. What it read of the numbers stays until the next game.
        reset(&mut first);
        assert_eq!((first.staged_game.fields.map, first.staged_game.fields.game_speed), (None, 2.0));
        initialize(&mut first);
        assert_eq!((first.staged_game.fields.game_speed, first.staged_game.checksum.total()), (1.0, 0));
        assert_eq!(
            (second.staged_game.fields.map, second.staged_game.checksum.total()),
            (ee_sim::ids::MapHandle::from_raw(5), 7)
        );
    }

    #[test]
    fn a_scenarios_people_take_its_open_players_in_order() {
        // World, then four players; the second options slot (player 2) is kept for the computer
        let present = |id: PlayerId| (1..5).contains(&id.raw());
        let kept = |seat: LobbySeat| seat.index() == 1;
        let players = |ids: &[u8]| ids.iter().map(|&id| PlayerId::new(id).unwrap()).collect();
        assert_eq!(scenario_seats(0, kept, present), Ok(vec![]));
        assert_eq!(scenario_seats(3, kept, present), Ok(players(&[1, 3, 4])));
        // the first options slot is never skipped
        assert_eq!(scenario_seats(1, |_| true, present), Ok(players(&[1])));
    }

    #[test]
    fn more_people_than_a_scenarios_players_are_refused() {
        // an Art of Conquest scenario: World and one open player, the rest kept for the computer
        let present = |id: PlayerId| (1..4).contains(&id.raw());
        let kept = |seat: LobbySeat| seat != LobbySeat::HOST;
        assert_eq!(scenario_seats(1, kept, present), Ok(vec![LobbySeat::HOST.player()]));
        assert_eq!(scenario_seats(2, kept, present), Err(1));
        // past the game's players, or a NULL player between
        assert_eq!(scenario_seats(4, |_| false, present), Err(3));
        assert_eq!(scenario_seats(2, |_| false, |id| id.raw() == 1), Err(1));
    }
}
