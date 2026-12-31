//! The game state's own bodies (was EEGameState.cpp, 0x1304e4..0x131b7c): `Create` (a saved game, a scenario or a
//! campaign scenario loaded, or the players, teams, managers and random map of a new game made from the options),
//! `Init`, `Clear`, `Reset`, `RepairRestorables` and the two manager setters.
//!
//! The state is the World's [`StagedGame`](ee_sim::world::state::StagedGame).

// Preserve the order of the original loops and comparisons.
#![allow(clippy::needless_range_loop, clippy::bool_comparison)]

use ee_base::fs::spec::TempSpec;
use ee_base::math::types::Ge3DPoint;
use ee_base::string_ids;
use ee_data::world_constants::EEWorldConstant::kWorldCivilizationBuilderPoints;
use ee_sim::app::options::GameOptions;
use ee_sim::app::options_fields::PlayerKind;
use ee_sim::ids::NetSlot;
use ee_sim::ids::{CalamityHelperHandle, EnvironmentHandle};
use ee_sim::ids::{LobbySeat, PlayerHandle, PlayerId};
use ee_sim::tech::calamity_helper::CalamityHelper;
use ee_sim::units::player_body::StartingResources;
use ee_sim::units::player_lists::has_human_ally;
use ee_sim::wide_text::WideText;

use super::global_objects as gobj;
use super::wstr;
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

/// The message that `file` could not be opened.
fn couldnt_open(file: &[u8]) -> Vec<u8> {
    [&wstr::text(string_ids::IDS_FILE_COULDNT_BE_OPENED)[..], b"\n\"", file, b"\""].concat()
}

/// The spec's file named as the game's options name it. False for a name that is not a plain file name (the options can
/// come from another player's machine): the spec is left without one.
fn set_file_name(file: &mut DataFile, name: &[u8]) -> bool {
    let plain = ee_base::fs::is_plain_file_name(name);
    file.set_name(if plain { name } else { b"" });
    plain
}

/// The file of the campaign the options name.
fn campaign_file(options: &GameOptions) -> Vec<u8> {
    [b"Campaigns\\", options.campaign_name.bytes(), gobj::CAMPAIGN_EXTENSION].concat()
}

/// The campaign loaded and its archive found, or the message when either fails.
fn campaign_archive(file: &[u8]) -> Result<DataFile, Vec<u8>> {
    let archive = super::campaign_loads(file).then(|| DataFile::find(file).ok()).flatten();
    archive.ok_or_else(|| couldnt_open(file))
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
    staged.effect_manager = None;
    staged.calamity_helper = None;
    staged.local_player = 0;
    staged.random_seed = 0;
    staged.set_save_version(ee_sim::save_versions::SaveVersion::default());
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
    staged.effect_manager = None;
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
    if let Some(manager) = sim_world.staged_game.fields.effect_manager.take() {
        super::fx_world::delete_manager(owner, manager, sim_world);
    }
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
            ee_sim::units::player_rest::forget_loaded_units(sim_world, player);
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
                if let Some(manager) = super::fx_world::manager(owner, m) {
                    let _ = manager.repair(&ee_sim::world::WorldRead::for_outputs(sim_world), sim_world);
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

/// The saved game, scenario or campaign scenario of the options loaded (`inOptions.load_type` 1, 2, 4), or the
/// message for the player.
fn create_loaded(
    owner: &'static crate::sim_world::WorldCell,
    options: &GameOptions,
    sim_world: &mut ee_sim::World,
) -> Result<Launch, Vec<u8>> {
    crate::ui_runtime::ui_objects::ui_set_load_progress(0.1);
    crate::ui_runtime::ui_objects::ui_set_loading_text(string_ids::IDS_LOADING_GAME);
    let map_type = options.map_type.bytes();
    let in_folder = |folder: &[u8]| {
        let mut file = DataFile(TempSpec::startup_file(folder, b""));
        set_file_name(&mut file, map_type).then_some(file)
    };
    let file = match options.fields.load_type {
        2 => in_folder(b"data\\Saved Games\\"),
        4 => match DataFile::find(map_type) {
            Ok(file) => Some(file),
            Err(_) => {
                // a campaign that does not load is told as a file that does not open
                let archive = campaign_archive(&campaign_file(options));
                archive.ok().and_then(|archive| {
                    add_archive(&archive);
                    DataFile::find(map_type).ok().or_else(|| find_archived_scenario(map_type))
                })
            }
        },
        _ => in_folder(b"data\\Scenarios\\"),
    };
    let opened = file.and_then(|mut file| {
        file.file().as_file_mut().open(ee_base::lle_enums::FileAccess::Read).is_ok().then_some(file)
    });
    let Some(mut file) = opened else {
        return Err(wstr::text(string_ids::IDS_FILE_COULDNT_BE_OPENED));
    };
    super::persist_save::validate(file.file(), sim_world)?;
    let Some(launch) = super::persist_save::load_state(file.file(), sim_world, owner) else {
        let missing = super::persist_save::tell_missing_mods(file.file(), sim_world);
        return Err(missing.unwrap_or_else(|| wstr::text(string_ids::IDS_SAVE_GAME_ISNT_VALID)));
    };
    if options.fields.load_type == 2 {
        if sim_world.staged_game.options.is_campaign() {
            let file = campaign_file(&sim_world.staged_game.options);
            add_archive(&campaign_archive(&file)?);
        }
    } else if options.fields.load_type == 4 {
        let mine = &mut sim_world.staged_game.options;
        mine.fields.campaign_checksum = options.fields.campaign_checksum;
        mine.campaign_name.assign(&options.campaign_name);
        mine.scenario_name.assign(&options.scenario_name);
        mine.map_name.assign_bytes(options.campaign_map().map_or(&[], WideText::bytes));
        mine.fields.is_scenario_game = true;
        mine.fields.difficulty = options.fields.difficulty;
    } else {
        sim_world.staged_game.options.fields.is_scenario_game = true;
        // the launch's humans and observers, each on one of the scenario's open players
        let people: Vec<LobbySeat> =
            LobbySeat::all().filter(|&seat| options.seat(seat).fields.kind().is_person()).collect();
        let seats = scenario_seats(
            people.len(),
            |seat| sim_world.staged_game.options.seat(seat).fields.b36,
            |id| player(id.index(), sim_world).is_some(),
        );
        // Not in the original: more people than the scenario has open players read a null player past them (two
        // people on an Art of Conquest scenario crashed both ends); refused with the lobby's message instead.
        let seats = seats.map_err(|count| crate::lobby::game_files::too_many_players_text(count).into_bytes())?;
        for (&seat, id) in people.iter().zip(&seats) {
            let person = options.seat(seat);
            if let Some(player) = player(id.index(), sim_world) {
                ee_sim::units::player_body::RosterRepair::claim_slot(sim_world, player, person.name.bytes());
            }
            let mine = sim_world.staged_game.options.seat_mut(seat);
            mine.fields.kind = person.fields.kind;
            mine.name.assign(&person.name);
        }
    }
    Ok(launch)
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

/// Human colours take precedence. LAN, Internet and the isolated crossplay
/// worker also carry the host's chosen computer colours. Solo computers
/// and observers take the remaining colours in ascending order.
fn player_colors(options: &GameOptions) -> [u32; LobbySeat::COUNT] {
    let mut used = [false; LobbySeat::COUNT];
    let mut assigned = [None; LobbySeat::COUNT];
    let network = options.fields.is_multiplayer
        || options.players.iter().filter(|p| p.fields.kind() == PlayerKind::Human).count() > 1;
    for kind in [PlayerKind::Human, PlayerKind::Computer] {
        if kind == PlayerKind::Computer && !network {
            break;
        }
        for (slot, choice) in options.players.iter().zip(&mut assigned) {
            let color = slot.fields.color;
            if slot.fields.kind() == kind && used.get(color as usize) == Some(&false) {
                used[color as usize] = true;
                *choice = Some(color);
            }
        }
    }
    let mut free = (0..LobbySeat::COUNT).filter(|&i| !used[i]).map(|i| i as u32);
    std::array::from_fn(|index| match options.players[index].fields.kind() {
        PlayerKind::Human | PlayerKind::Computer | PlayerKind::Observer => {
            assigned[index].unwrap_or_else(|| free.next().expect("one colour per occupied seat"))
        }
        _ => 0,
    })
}

/// A new game's players, teams, managers and (for a random map) map made from the options (`load_type` 0, 3).
fn create_new(owner: &'static crate::sim_world::WorldCell, options: &GameOptions, sim_world: &mut ee_sim::World) {
    crate::ui_runtime::ui_objects::ui_set_load_progress(0.1);
    crate::ui_runtime::ui_objects::ui_set_loading_text(string_ids::IDS_CREATING_WORLD);
    let colors = player_colors(options);
    sim_world.staged_game.players.resize(1, None);
    sim_world.staged_game.fields.num_players_made = 1;
    player_set(
        0,
        super::player_alloc::new(
            owner,
            super::player_alloc::NewKind::Human,
            Some((b"World", PlayerId::GAIA)),
            sim_world,
        ),
        None,
        sim_world,
    );
    let mut engines = [None; LobbySeat::COUNT];
    // (a changed colour or team is this copy's only)
    let occupied = LobbySeat::all().zip(&options.players).filter(|(_, slot)| {
        matches!(slot.fields.kind(), PlayerKind::Human | PlayerKind::Computer | PlayerKind::Observer)
    });
    // Closed and empty seats don't consume a player number.
    for ((place, slot), player_id) in occupied.zip(LobbySeat::all().map(LobbySeat::player)) {
        let mut slot = slot.clone();
        slot.fields.color = colors[place.index()];
        let kind = slot.fields.kind();
        let pl;
        let local_engine = if kind == PlayerKind::Human && slot.fields.is_local {
            crate::sim_driver::driver::driver().and_then(|driver| driver.local_engine())
        } else {
            None
        };
        if kind == PlayerKind::Computer || local_engine.is_some() {
            // EE-SIM may run the local seat with an AI. Its name, color,
            // map-generation slot and local player index stay the same.
            let name = if local_engine.is_some() {
                sim_world.staged_game.fields.local_player = player_id.raw().into();
                slot.name.bytes_vec()
            } else {
                wstr::resource_text(string_ids::IDS_COMPUTER.into()).unwrap_or_default()
            };
            let computer = super::player_alloc::new(
                owner,
                super::player_alloc::NewKind::Computer,
                Some((&name, player_id)),
                sim_world,
            );
            let seed = super::records::user_interface().seed() as i64;
            // (the C++'s `unsigned long` arguments and result)
            let seat = slot.fields;
            let engine = local_engine.unwrap_or(seat.engine);
            let [seed, slot] = [seed, place.raw().into()].map(|v| v as u32 as u64);
            let choice = crate::cp_engine::cp_engine_resolve(&sim_world.shared.log, engine, seed, slot, player_id);
            let cp = ee_sim::ai::CpHandle::resolve(sim_world, computer).expect("new computer player");
            // (a scenario's names are its author's, "Computer" too)
            let default_name = local_engine.is_none() && !crate::ui_runtime::ui_objects::in_scenario_editor();
            super::records::with_player_mut(
                computer,
                |p| p.computer_mut().expect("new computer player").objects.default_name = default_name,
                sim_world,
            );
            crate::ai_host::engine_set(owner, cp, choice, sim_world);
            engines[place.index()] = Some(choice);
            if let Some(difficulty) = seat.computer_difficulty {
                // port: the seat's own difficulty in place of the game's (the record is made; the AI starts later)
                ({
                    let world = &mut *sim_world;
                    ee_sim::cp::difficulty::set_in(world, cp.player_handle(), Some(difficulty));
                });
            }
            pl = computer;
        } else {
            pl = super::player_alloc::new(
                owner,
                super::player_alloc::NewKind::Human,
                Some((slot.name.bytes(), player_id)),
                sim_world,
            );
            if slot.fields.is_local {
                sim_world.staged_game.fields.local_player = player_id.raw().into();
            }
            if kind == PlayerKind::Observer {
                super::records::with_player_mut(pl, |p| p.rts.observer_mode = true, sim_world);
                super::records::with_player_mut(pl, |p| p.rts.sees_all = true, sim_world);
            }
        }
        super::set_player_color(pl, slot.fields.color as usize, sim_world);
        let civ_points = (options.fields.load_type == 0 && !super::records::player_rts(pl, sim_world).observer_mode)
            .then(|| crate::gamecpp::database::data().entry(kWorldCivilizationBuilderPoints as u32).long_value as u32);
        let level = options.fields.resources as i64 as i32 as usize;
        let initial = StartingResources {
            citizens: slot.fields.starting_citizens as i32,
            civ_points,
            caps: std::array::from_fn(|index| super::app_direct::resource_level_amount(level, index) as i32),
        };
        sim_world.staged_game.players.resize(player_id.index() + 1, None);
        sim_world.staged_game.fields.num_players_made = player_id.index() as i32 + 1;
        player_set(player_id.index(), pl, Some(initial), sim_world);
    }
    // the players' seats, by player id
    let seats: Vec<_> = options
        .players
        .iter()
        .map(|slot| slot.fields)
        .filter(|seat| seat.kind().is_person() || seat.kind() == PlayerKind::Computer)
        .collect();
    let plays = |kind: PlayerKind| kind != PlayerKind::Observer;
    for (id, seat) in (1..).zip(&seats) {
        if seat.team == 0 || !plays(seat.kind()) {
            continue;
        }
        for (other_id, other) in (1..).zip(&seats) {
            if plays(other.kind())
                && other_id != id
                && other.team == seat.team
                && player(id, sim_world) != player(other_id, sim_world)
            {
                super::app_direct::set_stance(
                    owner,
                    player(id, sim_world).expect("live player"),
                    player(other_id, sim_world),
                    0,
                    false,
                    sim_world,
                );
            }
        }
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
    sim_world.staged_game.fields.game_speed = super::options::speed_factor(options.fields.game_speed);
    let (width, height) = super::options::map_dimensions(options.fields.map_size);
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
    sim_world.staged_game.fields.effect_manager = Some(super::fx_world::new_manager(owner, &session));
    sim_world.staged_game.fields.calamity_helper = Some(sim_world.calamity_helpers.insert(CalamityHelper::new(None)));
    sim_world.staged_game.fields.environment_manager = Some(super::weather::new_manager(environment, sim_world));
    let mut i: u32 = 0;
    while (i as usize) < sim_world.staged_game.players.len() {
        let pl = player(i as usize, sim_world);
        if i == 0 {
            super::records::with_player_mut(pl, |p| p.rts.slot = NetSlot::to_wire(None), sim_world);
        }
        if i == 1 {
            super::records::with_player_mut(pl, |p| p.rts.slot = NetSlot::Host.raw(), sim_world);
        }
        i += 1;
    }
    if options.fields.load_type == 0 {
        let mut rmap_players = Vec::new();
        let mut local_player = None;
        let mut i: u32 = 0;
        while (i as usize) < sim_world.staged_game.players.len() {
            let pl = player(i as usize, sim_world);
            if !super::records::player_rts(pl, sim_world).observer_mode {
                rmap_players.push(pl);
                if i as i32 == sim_world.staged_game.fields.local_player {
                    local_player = PlayerId::from_index(rmap_players.len() - 1);
                }
            }
            i += 1;
        }
        let interface = super::records::user_interface();
        sim_world.staged_game.fields.random_seed = interface.seed() as i64 as i32;
        let seed = sim_world.staged_game.fields.random_seed;
        let catalog = interface.generators.clone();
        let [x, y, z] = super::rmap_host::create_random_map(
            owner,
            options.fields.epoch_start,
            &rmap_players,
            local_player,
            catalog.script(options.map_type.bytes()),
            (seed as u32, map),
            sim_world,
        )
        .unwrap_or_default();
        sim_world.staged_game.fields.map_center = Ge3DPoint { x, y, z };
    }
    if options.fields.load_type == 3 {
        sim_world.staged_game.fields.num_players_made = 3;
    }
    let epochs = sim_world.tech().epoch_count();
    let mine = &mut sim_world.staged_game.options;
    super::options::assign(mine, options, epochs);
    for (slot, engine) in mine.players.iter_mut().zip(engines) {
        // the game's options hold the engines played (a saved game shows them)
        if let Some(engine) = engine {
            slot.fields.engine = engine;
        }
    }
    if options.fields.epoch_start == epochs {
        // random
        // a URandomIntegers (its constructor's constants) seeded with the interface's seed (its low 32 bits)
        let mut random = ee_base::random::LcgRandom {
            seed: super::records::user_interface().seed() as i64 as u32,
            multiplier: 0x343fd,
            modulus: 0x8000_0000,
            increment: 0x269ec3,
        };
        mine.fields.epoch_start = super::urandom_int(&mut random, 0, options.fields.epoch_end);
    }
    if options.fields.reveal_map {
        sim_world.staged_game.fields.reveal_map = true;
    }
}

/// The lobby's options name the map editor's default scenario.
pub(crate) fn set_default_scenario(sim_world: &mut ee_sim::World) {
    let name = [&b"ScenDefault"[..], gobj::SCENARIO_EXTENSION].concat();
    sim_world.lobby_options.select_default_scenario(true, &name);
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

/// EEGameState::Create: a saved game, scenario or campaign scenario loaded (or the message for the player), or
/// the players, teams, managers and random map of a new game made. Keep the source on success.
pub(crate) fn create(
    owner: &'static crate::sim_world::WorldCell,
    options: &mut GameOptions,
    sim_world: &mut ee_sim::World,
) -> Result<Launch, Vec<u8>> {
    initialize(sim_world);
    if owner.try_physics().is_some() {
        ({
            let world = &mut *sim_world;
            world.units_mut().set_pool_size(500, 40)
        });
    }
    if options.fields.load_type == 5 {
        options.fields.load_type = 3;
    }
    if options.fields.load_type != 0 && options.fields.load_type != 3 {
        create_loaded(owner, options, sim_world)
    } else {
        if crate::sim_driver::driver::driver().is_some_and(|driver| driver.two_humans()) {
            // A headless duel must have two human players from the very first tick.
            // A computer's initial orders, free technologies and AI state cannot be undone later.
            let first = options.players[0].fields;
            let second = &mut options.players[1];
            if first.kind() != PlayerKind::Human || second.fields.kind() != PlayerKind::Computer {
                return Err(b"Expected the two starting slots of a duel".to_vec());
            }
            second.fields.set_kind(PlayerKind::Human);
            second.fields.is_ready = true;
            second.fields.is_local = false;
            second.fields.color = u32::from(first.color == 0);
            second.fields.slot = u32::from(ee_sim::ids::NetSlot::Client(0).raw());
            second.name.assign_bytes(b"Player 2");
        }
        create_new(owner, options, sim_world);
        Ok(Launch { start: Start::New, teams: Vec::new(), pending_replants: Vec::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn network_colors_follow_the_full_roster_and_solo_computers_stay_automatic() {
        let mut options = GameOptions::default();
        for (i, slot) in options.players.iter_mut().enumerate() {
            slot.fields.set_kind(if i == 0 { PlayerKind::Human } else { PlayerKind::Computer });
            slot.fields.color = 15 - i as u32;
        }
        let colors = std::array::from_fn(|i| 15 - i as u32);
        assert_eq!(player_colors(&options), [15, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]);
        options.fields.is_multiplayer = true;
        assert_eq!(player_colors(&options), colors);
        options.fields.is_multiplayer = false;
        options.players[15].fields.set_kind(PlayerKind::Human);
        assert_eq!(player_colors(&options), colors);
        options.players[8].fields.color = 0;
        options.players[12].fields.set_kind(PlayerKind::Observer);
        let mut assigned = player_colors(&options);
        assert_eq!(assigned[15], 0);
        assigned.sort_unstable();
        assert_eq!(assigned, std::array::from_fn(|i| i as u32));
    }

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
