//! Isolated game startup shared by the desktop match process and the
//! browser simulation worker. Each process owns exactly one game.
use super::{create_game_objects, load_database, update_data_paths, DbText, Shutdown};
use crate::{
    gamecpp::{app_direct_ops, options, preferences, session_objs, state, world},
    iced_ui::random_map::selection::{Defaults, NewGame},
    lobby::{lobby_calls, lobby_form},
    menu::single_player::RANDOM_MAP_SLOTS,
    sim_world::WorldCell,
    ui_host::{game_cpp::Ffi, screen_actions},
    ui_runtime::uit_direct,
};
use ee_base::{plat_core::sim, string_ids};
use ee_data::player::PlayerKind;
use ee_match::{Civilizations, Game};
use ee_sim::{ids::LobbySeat, World};
use std::path::Path;

mod terrain;

/// Initialize the same host slots as the desktop server, without requiring
/// a socket or a connection request just to open a random map.
fn single_player(world: &mut World) {
    let text = |id: u32| crate::gamecpp::wstr::resource_text(id.into()).unwrap_or_default();
    let human = text(string_ids::IDS_GAME_UNKNOWN);
    let computer = text(string_ids::IDS_COMPUTER);
    screen_actions::options_from_last_game(world);
    lobby_calls::fill(&mut Ffi, &RANDOM_MAP_SLOTS, &human, &computer, world);
    let citizens = session_objs::citizens_default();
    for (seat, slot) in LobbySeat::all().zip(&mut world.lobby_options.players) {
        let color = crate::app::game_options::DEFAULT_PLAYER_COLORS[seat.index()] as u32;
        ee_sim::netmsg::session::reset_slot(&mut slot.fields, seat, color, citizens, false);
    }
    let host = &mut world.lobby_options.players[0].fields;
    host.set_kind(PlayerKind::Human);
    host.is_local = true;
    host.is_ready = true;
}

fn configure(world: &mut World, start: &NewGame) -> Result<(), String> {
    single_player(world);
    let settings = &start.selection;
    let setup = Defaults::read(world);
    let guests = &start.guests;
    let view = if guests.is_empty() { setup.apply(settings) } else { setup.apply_network(settings) }
        .ok_or("Invalid game settings")?;
    let levels = &start.computer_difficulties;
    let ai_colors = &start.computer_colors;
    if guests.len() >= view.slots.len()
        || settings.color as usize >= setup.colors.len()
        || !levels.is_empty() && (guests.is_empty() || levels.len() != view.slots.len())
        || !ai_colors.is_empty() && (guests.is_empty() || ai_colors.len() != view.slots.len())
    {
        return Err("Invalid network setup".into());
    }
    // Each occupied guest row is promoted before any computer is initialized.
    // Closed rows never consume a peer, and everyone uses the host's perspective
    // for generating the map. Only the presentation follows the local peer.
    let mut colors = vec![settings.color];
    for (guest, row) in guests.iter().zip(&view.slots[1..]) {
        if guest.name.is_empty()
            || guest.name.len() > 128
            || guest.name.contains(char::is_control)
            || guest.color as usize >= setup.colors.len()
            || colors.contains(&guest.color)
            || row.kind != PlayerKind::Computer
        {
            return Err("Invalid network seats".into());
        }
        colors.push(guest.color);
    }
    view.check_start().map_err(|e| format!("Invalid player setup: {e:?}"))?;
    lobby_form::apply_rules(settings, world);
    let engines = crate::cp_engine::EngineMenu::new(crate::cp_engine::ais());
    for (i, (p, slot)) in view.slots.iter().zip(&mut world.lobby_options.players).enumerate() {
        let opponent = i.checked_sub(1).and_then(|index| guests.get(index));
        let kind = if opponent.is_some() { PlayerKind::Human } else { p.kind };
        slot.fields.set_kind(kind);
        slot.fields.is_ready = matches!(kind, PlayerKind::Human | PlayerKind::Computer);
        slot.fields.team = p.team as u32;
        slot.fields.starting_citizens = p.citizens as u32 + 1;
        if i == 0 {
            slot.fields.color = settings.color;
        }
        if let Some(other) = opponent {
            slot.fields.color = other.color;
        }
        if let Some(color) = ai_colors.get(i).copied().flatten().map(u32::from) {
            if kind != PlayerKind::Computer || color as usize >= setup.colors.len() || colors.contains(&color) {
                return Err("Invalid computer color".into());
            }
            slot.fields.color = color;
            colors.push(color);
        }
        if let Some(level) = levels.get(i).copied().flatten() {
            if kind != PlayerKind::Computer || level > 3 {
                return Err("Invalid computer difficulty".into());
            }
            slot.fields.computer_difficulty = Some(level);
        }
        if kind == PlayerKind::Computer {
            slot.fields.engine = *engines.choices.get(p.engine).ok_or("Unavailable AI")?;
        }
        slot.name.assign_bytes(opponent.map_or(p.name.as_bytes(), |other| other.name.as_bytes()));
    }
    Ok(())
}

// The desktop HUD reads the live media, strings, and form tables even
// when the simulation is restored directly from a checkpoint. Set these
// up once for both paths, before choosing whether to generate a map.
fn initialize(session: &ee_sim::world::game_hooks::GameSession, cell: &'static WorldCell, w: &mut World) {
    let mut shutdown = Shutdown::default();
    let shared = w.shared.clone();
    preferences::load_g_prefs(cell, &shared.graphic_effects, w);
    update_data_paths(w);
    let mut text = DbText::new();
    load_database(cell, &shared, &mut text, &mut shutdown, w);
    let generators = create_game_objects(cell, session, &mut text, &mut shutdown, w);
    app_direct_ops::new_user_interface(cell, generators, &shared);
}
fn generate(cell: &'static WorldCell, start: &NewGame, w: &mut World) -> Result<World, String> {
    let shared = w.shared.clone();
    let physics = crate::physics::new_physics(cell, w);
    cell.install_physics(&physics);
    w.publish_clock();

    configure(w, start)?;
    // StartLoading seeds both streams. Entering the game screen enables
    // placement of towns and herds during registration of the new units.
    world::set_ui_seed(start.seed as i32);
    if !crate::rts::physics::install_gameplay_seed(cell, &shared, start.seed, w) {
        return Err("Simulation owner changed during startup".into());
    }
    uit_direct::uim_screen_active(w);
    let epochs = w.tech().epoch_count();
    let mut options = options::constructed(epochs);
    options::assign(&mut options, &w.lobby_options, epochs);
    let launch = state::create(cell, &mut options, w).map_err(|e| String::from_utf8_lossy(&e).into_owned())?;
    world::start_game(cell, launch, w);
    state::reset(w);
    // The server's prepare_start takes one draw after initializing the world.
    w.advance_start_draw(&shared);
    cell.detach_physics(&physics);
    let generated = std::mem::take(w);
    // The startup cell is empty now. Retire its published roster mask
    // under the same lock, leaving the transferred players untouched.
    cell.edit_roster(|roster| roster.clear(), w);
    Ok(generated)
}

// The offline scheduler chooses the civilization on each computer's first
// turn. Resolve the same files as desktop while the game data path is live.
fn match_civilizations(world: &World) -> Civilizations {
    use ee_sim::{cp::events::named_civilization, tech::capture_rec::CivilizationFiles};

    let files = CivilizationFiles::from_world(world);
    files
        .tables()
        .premade_civilizations()
        .iter()
        .filter_map(|entry| {
            let name = ee_sim::tech::civ::c_bytes(&entry.file_name);
            let key = named_civilization(std::str::from_utf8(&name).ok()?, files.mods())?;
            let choice = crate::civilization::civ_load::resolve(&mut Ffi, &files, &key).ok()?;
            Some((key.into_owned(), choice))
        })
        .collect()
}

/// Archive the terminal turn with the desktop score calculator and Iced
/// view model. The worker may have restored a save without a setup screen.
fn score_report(start: Option<&NewGame>) -> ee_match::ScoreReport {
    let mut teams = [0; 16];
    if let Some(game) = start {
        for (team, slot) in teams.iter_mut().zip(&game.selection.players) {
            *team = slot.team;
        }
    }
    Box::new(move |session, viewer, result| {
        use ee_sim::app::statistics::{ScoreSettings, StatsHistory};
        use ee_sim::units::player_stats::{EeUnitsStatsHistoryTail, RecordContext};
        let (data, options, tile_count, time) = session.inspect(|world| {
            (
                world.data().clone(),
                world.standalone_options.unwrap_or(world.game_options.fields),
                world.map().map_or(0, |m| m.tile_array_len() as i32),
                world.saved_physics().game_time,
            )
        });
        let levels = data.starting_resources(options.resources as usize).map_or([0; 5], |row| row.amounts);
        let computer = crate::gamecpp::wstr::text(string_ids::IDS_COMPUTER);
        let scores = session.finish_scoring(
            ScoreSettings {
                current: viewer.index() as i32,
                is_scenario: options.is_scenario_game,
                starting_resources: levels,
                default_name: Some(&computer),
                recording: RecordContext { shutdown: false, loading: false, editor: false, game_screen_active: true },
            },
            teams,
        );
        let difficulty = |index: u8| {
            let row = data.rules.game_options.difficulties.get(usize::from(index))?;
            Some(crate::gamecpp::wstr::text(row.name_id as u32))
        };
        let records =
            scores.records.into_iter().map(|p| crate::gamecpp::world_stats::record_of(p, difficulty)).collect();
        let archive = StatsHistory {
            records,
            campaign_name: Vec::new(),
            tail: EeUnitsStatsHistoryTail {
                end_time: time,
                current_record_index: scores.current_index.map_or(-1, |i| i as i32),
                tile_count,
                victory_enabled: options.victory,
                teams_locked: options.lock_teams,
                is_scenario: scores.is_scenario,
                ..Default::default()
            },
        };
        let mut texts = crate::menu::post_game_ffi::summary(archive, levels.map(|n| n as u32));
        // Relay peers can finish on the first decisive tick before the winning
        // player's victory flag is published on the following tick.
        texts.victory = result == "Victory";
        serde_json::to_value(texts).map_err(|e| e.to_string())
    })
}

pub fn open(
    root: &Path,
    start: Option<&NewGame>,
    seat: Option<u8>,
    checkpoint: Option<&[u8]>,
    language: Option<&str>,
) -> Result<Game, String> {
    if (start.is_none() && checkpoint.is_none())
        || seat.is_some() != start.is_some_and(|s| !s.guests.is_empty())
        || seat.is_some_and(|i| start.is_none_or(|s| usize::from(i) > s.guests.len()) || checkpoint.is_some())
    {
        return Err("Invalid seat or saved game".into());
    }
    sim::start_match_worker(root.to_str().ok_or("Non-UTF-8 data path")?);
    ee_base::util::strings::initialize_language_for(language).map_err(|e| e.to_string())?;
    let (volume, directory) = ee_base::fs::spec::current_startup_paths();
    ee_base::ustring::set_startup_paths(volume, directory);
    let (cell, session) = crate::init_with_owner(|line| eprintln!("{line}"));
    cell.command(|w| initialize(&session, cell, w));
    Game::start(
        &root.join("Data"),
        start.map_or(0, |s| s.seed),
        checkpoint,
        seat,
        score_report(start),
        || {
            let start = start.ok_or("This older save does not contain a compatible world.")?;
            cell.command(|w| generate(cell, start, w))
        },
        ee_match::Host {
            engines: crate::cp_engine::ais(),
            interface: crate::iced_ui::worker::interface(cell, seat.is_some()),
            terrain: terrain::snapshot,
            tables: crate::gamecpp::database::data,
            civilizations: match_civilizations,
            diplomacy: crate::iced_ui::worker::diplomacy,
        },
    )
}
