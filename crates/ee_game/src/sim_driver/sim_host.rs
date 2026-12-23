//! TEST ONLY: EE-SIM reads and drives screen models under the frame lock
//! (the visible screen, its name, a click, the lobby's combos,
//! the screens' lists, the control of a screen event), the physics' clock, the editor's presence, the idle human's
//! set-up, the save request, the platform switches, --flare and --volcano, the rules' overrides, the AI manifest's
//! ids, a unit class's value, and the simulation capture's sweeps (the five minutes' and the end's: the combat
//! formulas', the unit-list target search's, the missiles', EEMap's sight).
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::gamecpp as gc;

use ee_sim::unit_ids::{EEUnitCategory, EEUnitTypeID};

use crate::iced_ui::ScreenId;
use crate::menu::menu_event::MenuEvent;
use crate::ui_runtime::ui_ids::{EELoadGameControl, EESinglePlayerLoadGameControl};

use super::host::*;
use super::sim_ops::{h, hd, EeSimDriverSim as O, UiLock};

use crate::gamecpp::{stats_capture, tech_capture};
use ee_sim::app::capture as cap;

/// `kSightSnapshot` (ee/EESightCapture.h): the minute's whole-map sight record.
use ee_sim::app::sight_capture::Sight::Snapshot as SIGHT_SNAPSHOT;

/// `EESimCaptureRecord::Only(tag)` (0 clears it).
fn capture_only(recording: &cap::Recording, tag: i64) {
    let tag = tag as u32;
    if tag != 0 {
        recording.only(&[tag]);
    } else {
        recording.only(&[]);
    }
}

const FORM_LOBBY: u32 = 26;
const CAMPAIGN_SCENARIO_LIST: u32 = 2; // the campaign scenario select form's scenario list

/// The visible screen, including model-backed dialogs over the game or editor.
pub fn top_form() -> u32 {
    let _lock = UiLock::hold();
    crate::iced_ui::fixture_navigation().last().copied().unwrap_or_default()
}

/// The driver's timeout diagnostic identifies the same screen as top_form.
pub fn top_form_class() -> String {
    ScreenId::from_form(top_form()).map_or_else(|| "none".to_owned(), |id| format!("{id:?}"))
}

/// UI thread. The control's trigger fired: 0, 1 the form is not on top or has no such control, 2 the control has no trigger.
pub fn click(form: u32, index: u32, sim_world: &mut ee_sim::World) -> i32 {
    let _lock = UiLock::hold();
    // the model-backed lobby's button: released on its model, its event run
    #[cfg(not(test))]
    if form == FORM_LOBBY && crate::iced_ui::nav_top_form() == Some(FORM_LOBBY) {
        crate::lobby::lobby_form_ffi::act(index, crate::lobby::setup_model::LobbyAct::Click, sim_world);
        return 0;
    }
    match crate::iced_ui::nav_click(form, index, sim_world) {
        Some(true) => 0,
        Some(false) => 2,
        None => 1,
    }
}

/// The lobby combo's lines and selection; None when the control is not a combo on the lobby. The lobby's form is
/// model-backed (`lobby::setup_model`): its combos are the model's while its screen tops the screen stack.
pub fn combo_lines(index: i32) -> Option<(Vec<String>, i32)> {
    let _lock = UiLock::hold();
    if crate::iced_ui::nav_top_form() != Some(FORM_LOBBY) {
        return None;
    }
    let control = u32::try_from(index).ok()?;
    crate::iced_ui::with_lobby(|m| {
        let c = m.control(control);
        let lines = c.lines.iter().map(|l| String::from_utf8_lossy(l).into_owned()).collect();
        let (ok, selection) = c.current();
        Some((lines, if ok { selection as i32 } else { -1 }))
    })
}

/// The lobby on top has had its last update from the host's joining (`LobbyControls::updated`). The local server
/// drops the echoes of the host's own changes, so from here on only the picks change it, each at once.
pub fn lobby_ready() -> bool {
    let _lock = UiLock::hold();
    crate::iced_ui::nav_top_form() == Some(FORM_LOBBY) && crate::iced_ui::with_lobby(|m| m.updated)
}

/// Twice through the interface's queue: the second time takes what handling the first posted.
pub fn interface_idle() -> bool {
    use crate::ui_runtime::ui_objects::wait_for_queue;
    wait_for_queue(10_000) && wait_for_queue(10_000)
}

/// The server runs the game, the tick that started it is over, and the pre-loader and the interface have handled
/// what the loading posted to them. Before this, a late input of theirs would reach a tick that depends on the
/// threads' timing.
pub fn loading_settled(owner: &crate::sim_world::WorldCell) -> bool {
    use ee_net::net::{ffi_server::EeNetSvGet, server::STATE_RUNNING};
    let net = gc::net::global();
    if net.sv_get(EeNetSvGet::GameState) != u32::from(STATE_RUNNING) {
        return false;
    }
    let tick_over = net.server.as_ref().and_then(|s| s.with_communications_tick(|| ())).is_some();
    let world = &mut crate::sim_world::ReleasedWorld::new(owner);
    tick_over && crate::preload::ee_preload_wait_for_queue(&owner.preload, world) == 0 && interface_idle()
}

/// UI thread. Pick a line through the same model action as the rendered lobby.
pub fn combo_select(index: i32, line: u32, sim_world: &mut ee_sim::World) -> bool {
    let _lock = UiLock::hold();
    let Ok(control) = u32::try_from(index) else { return false };
    if crate::iced_ui::nav_top_form() != Some(FORM_LOBBY) {
        return false;
    }
    #[cfg(not(test))]
    crate::lobby::lobby_form_ffi::act(control, crate::lobby::setup_model::LobbyAct::Pick(line), sim_world);
    #[cfg(test)]
    let _ = (control, line);
    true
}

/// A screen's list's lines and selection (the campaign's list: the selection only when the list has one; the file
/// lists: as it is written); None when it is not on top.
pub fn list_lines(which: i32) -> Option<(Vec<String>, u32)> {
    let _lock = UiLock::hold();
    // (the screens are model-backed: their lists are their models', iced_ui::nav)
    let (screen, control) = screen_list(which)?;
    let (lines, selection) = crate::iced_ui::nav_list(screen, control)?;
    let lines = lines.iter().map(|l| String::from_utf8_lossy(l).into_owned()).collect();
    Some((lines, selection.unwrap_or(0xffff_ffff)))
}

/// The screen and the list of `which` (`EE_SIM_DRIVER_LIST_*`): the single player load screen's file list, the lobby's
/// play scenario screen's (the load screen, form 4), the campaign scenario select screen's scenarios.
fn screen_list(which: i32) -> Option<(ScreenId, u32)> {
    Some(match which {
        EE_SIM_DRIVER_LIST_LOAD => (ScreenId::LoadSave, EESinglePlayerLoadGameControl::kSPLoadGameFileListBox as u32),
        EE_SIM_DRIVER_LIST_SCENARIO => (ScreenId::InGameLoad, EELoadGameControl::kLoadGameLoadFileListBox as u32),
        EE_SIM_DRIVER_LIST_CAMPAIGN => (ScreenId::CampaignScenario, CAMPAIGN_SCENARIO_LIST),
        _ => return None,
    })
}

/// A screen's list's selection changed (as its keys do); false when it is not on top.
pub fn list_select(which: i32, line: u32) -> bool {
    let _lock = UiLock::hold();
    screen_list(which).is_some_and(|(screen, control)| crate::iced_ui::nav_list_select(screen, control, line))
}

/// The control of the form on top whose trigger is the screen event `code` (-1: none, or another form).
pub fn control_with_event(form: u32, event: MenuEvent, sim_world: &mut ee_sim::World) -> i32 {
    let _lock = UiLock::hold();
    crate::iced_ui::nav_event_control(form, event, sim_world).map_or(-1, |control| control as i32)
}

pub(super) fn physics(owner: &crate::sim_world::WorldCell, status: gc::records::PhysicsStatus) -> EeSimDriverPhysics {
    let Some(physics) = owner.try_physics() else { return Default::default() };
    let worker = physics.worker();
    EeSimDriverPhysics {
        present: true,
        timer_running: worker.rts.timer_running(),
        game_over: status.game_over,
        game_ms: status.game_ms,
        pt: status.ticks,
    }
}

/// The simulation, told to stop, is between two communications ticks within `limit`. Without one there is nothing to
/// wait for.
pub(super) fn wait_stopped(owner: &crate::sim_world::WorldCell, limit: std::time::Duration) -> bool {
    owner.try_physics().is_none_or(|physics| physics.worker().rts.parked.wait_timeout(limit.as_millis() as u32))
}

/// The scenario editor on top with a map.
pub fn editor_up(owner: &crate::sim_world::WorldCell) -> bool {
    let _lock = UiLock::hold();
    crate::iced_ui::fixture_navigation().last() == Some(&crate::iced_ui::FORM_SCENARIO_EDITOR)
        && owner.status.latest().has_map
}

/// Buy the same upgrades as a local player before the first AI turn.
pub fn prepare_local_ai(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    header: ee_sim::world::Header,
    options: &super::options::Options,
    world: &mut ee_sim::World,
) -> Result<String, String> {
    use ee_sim::tech::civ_file::{self, Civilization, RequestRules, UpgradeRequest};
    use ee_sim::tech::civ_session::GrantRules;
    let view = header.of(world);
    let id = ee_sim::ids::PlayerId::from_index(view.current_player_index() as usize).ok_or("invalid local seat")?;
    let player = view.current_player_key().ok_or("missing local seat")?;
    let seat = world.player_by_handle(player).ok_or("missing local player")?;
    if seat.computer().is_none() {
        return Err("local seat has no AI controller".into());
    }
    let mut description = format!("Local AI p{}", id.raw());
    let path = &options.local_civ;
    if !path.is_empty() {
        let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        if !civ_file::is_keyed(&bytes) {
            return Err("--local-civ needs a keyed civilization file".into());
        }
        let read = civ_file::read_file(world.tech().civ_tables(), &world.data().rules, &bytes, path.as_bytes());
        if let Some(text) = read.error {
            return Err(String::from_utf8_lossy(&text).into_owned());
        }
        if read.result != 0 || read.upgrades.is_empty() {
            return Err("invalid or empty local civilization".into());
        }
        let choice = Civilization { name: read.name.ok_or("missing civilization name")?, upgrades: read.upgrades };
        let custom = view.lobby_options().get().mAllowCustomCivs;
        let options = view.game_options();
        let options = options.get();
        let rules = RequestRules {
            game: Some(civ_file::RequestOptions {
                allow_custom: options.mAllowCustomCivs,
                scenario: options.mIsScenarioGame,
            }),
            editor: false,
            lobby_custom: custom,
        };
        UpgradeRequest { name: &choice.name, upgrades: &choice.upgrades }
            .validate(world, Some(player), Some(player), rules)
            .map_err(|_| {
                format!("local civilization refused with {} points available", seat.civilization.mAvailablePoints)
            })?;
        let grant = GrantRules { can_buy: true, allow_custom: custom, local: Some(id) };
        choice.accept(owner, id, grant, world).ok_or("local civilization already chosen")?.finish(world);
        let actual = &world.player_by_handle(player).ok_or("missing local player")?.civilization;
        // (a mod's handler may have refused one)
        let asked = world.hears(ee_data::mod_events::SimEvent::CanBuyCivAttribute);
        if !asked && actual.mPurchasedUpgrades.as_slice() != choice.upgrades {
            return Err("local civilization purchases did not match the requested upgrades".into());
        }
        description.push_str(&format!(
            " civ={} purchases={:?} remaining={}",
            String::from_utf8_lossy(&choice.name),
            actual.mPurchasedUpgrades.as_slice(),
            actual.mAvailablePoints
        ));
    }
    if !options.opponent_civ.is_empty() {
        let file = ee_sim::cp::events::named_civilization(&options.opponent_civ, &world.data().civilizations)
            .ok_or_else(|| format!("unknown premade opponent civilization '{}'", options.opponent_civ))?;
        let view = header.of(world);
        let opponent = (1..view.num_players() as usize)
            .filter(|&i| i != id.index())
            .find_map(|i| view.player_handle(i))
            .and_then(|handle| world.player_by_handle_mut(handle))
            .and_then(|p| p.computer_mut())
            .ok_or("missing computer opponent")?;
        opponent.starting_civilization = Some(file);
        description.push_str(&format!(" opponent={}", options.opponent_civ));
    }
    prepare_human(owner, header, false, world);
    world.defeat_guard.computer_match = true;
    Ok(description)
}

/// The save restores the controllers and their purchases. The simulator's
/// victory policy lives outside the archive. With an AI in the local seat,
/// both the no-human shortcut and the idle-human protection must stay off.
pub(super) fn restore_local_seat(local: u64, options: &mut super::options::Options, world: &mut ee_sim::World) {
    if world.player_by_handle(local).is_some_and(|p| p.is_computer()) {
        options.no_human_defeat = false;
        options.human_out = false;
        world.defeat_guard.configure(false);
        world.defeat_guard.computer_match = true;
    }
}

/// The idle human as the harness's civilization pre-empt leaves it (ai_game.py: the civilization builder opened and
/// cancelled): the civilization timer sends its messages but opens no form, and the computers' civilizations are not
/// locked at its expiry. With `human_out`, allied both ways with every computer from the start: the computers'
/// attack choice prefers a human, and the classic's early raids went to this seat, which never fights back (the
/// computers stay at war with each other; an observer seat, or its units removed, ends the single-player game at
/// once).
pub fn prepare_human(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    header: ee_sim::world::Header,
    human_out: bool,
    sim_world: &mut ee_sim::World,
) {
    let Some(human) = header.of(sim_world).current_player_handle().map(|handle| handle as usize) else { return };
    let prepared = (|world: &mut ee_sim::World| {
        let Some(player) = world.player_by_handle_mut(human as u64) else { return false };
        player.saved.mCivilizationChosen = true;
        player.saved.mCivilizationLocked = true;
        true
    })(sim_world);
    if !prepared || !human_out {
        return;
    }
    for i in 1..header.of(sim_world).num_players() as usize {
        let Some(other) = header.of(sim_world).player_handle(i).map(|handle| handle as usize) else { continue };
        if other == human {
            continue;
        }
        crate::test_fixture::ally(owner, human, other, sim_world);
        crate::test_fixture::ally(owner, other, human, sim_world);
    }
}

/// A --save-at request, as EEPhysics::AutoSave sends one (but quiet and not an autosave: no autosave is trimmed, the
/// preferences are not written). It runs at the start of the next communications tick that carries it (EEPhysics::
/// Tick: DrainInput executes it, ServeLoadSaveRequests saves), between two communications ticks.
pub fn request_save(name: &str, sim_world: &mut ee_sim::World) {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
    let tick = i64::from(crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::CtsProcessed));
    let time = i64::from(ee_base::time::current_time());
    // load, quiet, tick, time, auto-save, the wait id, the name
    let values = [
        V::integer(0),
        V::integer(1),
        V::integer(tick),
        V::integer(time),
        V::integer(0),
        V::integer(0),
        V::string(name.as_bytes()),
    ];
    let message = new_record(ee_sim::message_ids::EEMessageID::kMessageLoadOrSaveGame as u8, &values) as usize;
    h(O::SendToAllAndWait, message, &[], sim_world);
    h(O::DerefMessage, message, &[], sim_world);
}

/// The UI fixture overrides the startup policy. Only a new batch game
/// resets the number of prevented defeats.
pub(crate) fn configure_defeat_guard(
    _owner: &crate::sim_world::WorldCell,
    enabled: bool,
    new_game: Option<&ee_sim::units::player_rest::DefeatReport>,
    sim_world: &mut ee_sim::World,
) {
    ({
        let world = &mut *sim_world;
        if let Some(report) = new_game {
            world.defeat_guard.begin_report(report);
        }
        world.defeat_guard.configure(enabled);
    });
}

/// The platform switches (`SIM_MODE` on). No fixed ports by default: a pair checked free at start could be taken
/// by another process (another sim, a connection's ephemeral port) before the random-map screen's local server bound
/// it; that server then was not published and its first input crashed (NERecordPlayback::Process on its NULL
/// recorder).
pub fn set_switches(owner: &crate::sim_world::WorldCell, s: &EeSimDriverSwitches) {
    use ee_base::plat_core::sim as plat;
    plat::SIM_MODE.set(true);
    // a loaded game: the file's seed, as the game loads it
    owner.command(|sim_world| sim_world.start_seed = s.seed);
    owner.ui.dialogs_answered.store(s.scenario_dialogs, std::sync::atomic::Ordering::Release);
    // kPlatSimAnyPort (-1): every port the protocol binds 0
    plat::SIM_PORT_OFFSET.set(if s.port_offset >= 0 { s.port_offset } else { -1 });
}

// the world constants the sweeps read (include/ee/EEWorldConstants.h: kWorldConversionFaithCost, ...)
pub(super) const WORLD_CONVERSION_FAITH_COST: u32 = 46;
pub(super) const WORLD_WONDER_SIGHT_RADIUS: u32 = 74;
pub(super) const WORLD_TRADE_RATE_STONE_IRON: u32 = 91;
pub(super) const WORLD_TRADE_RATE_FOOD_WOOD: u32 = 92;

/// `gWorldTable`'s row `id`.
fn world(id: u32) -> ee_data::tables::EeDataWorldEntry {
    crate::gamecpp::database::data().entry(id)
}

/// The player's first living building (0: none).
fn first_building(player: u32, sim_world: &mut ee_sim::World) -> usize {
    let p = crate::tech_tree::objects::world_player(player as i64, sim_world);
    let mut u = if p != 0 {
        crate::gamecpp::records::with_player(p, |p| ee_sim::ids::UnitHandle::opt_raw(p.objects.mFirstUnit), sim_world)
    } else {
        0
    };
    while u != 0 {
        if crate::gamecpp::records::with_unit(u, |rec| rec.unit.mComplexUnit.is_some(), sim_world)
            && (crate::gamecpp::records::with_unit(u, |rec| rec.unit.mHitPoints, sim_world) as i64) as i32 > 0
            && h(O::UnitIsBuilding, u, &[], sim_world) != 0
        {
            return u;
        }
        u = crate::gamecpp::records::unit_next(u, sim_world);
    }
    0
}

/// --flare: the idle human's flare at the building, told to the human's allies as EEMSendFlare::Execute tells them
/// (EEPlayer::FlareReceived): the AIs' answer to an ally's flare, which no computer sends.
pub fn flare(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: u32,
    sim_world: &mut ee_sim::World,
) -> EeSimDriverSpot {
    let human = crate::gamecpp::map::local_player(sim_world);
    let spot = first_building(player, sim_world);
    let Some(human) = ee_sim::ids::PlayerHandle::from_raw(human).filter(|_| spot != 0) else {
        return EeSimDriverSpot::default();
    };
    owner.update_in(sim_world, |world| {
        let Some(unit) = world.units().get_by_handle(spot as u64) else {
            return EeSimDriverSpot::default();
        };
        let (x, y) = (unit.rts.mTileX as i32, unit.rts.mTileY as i32);
        let count = ee_sim::units::player_events::notify_flare(world, human, (x, y));
        EeSimDriverSpot { found: true, x, y, count: count as u32 }
    })
}

/// --volcano: a volcano (the calamity class 9, no caster) cast 6 tiles off the building for that player.
pub fn volcano(
    player: u32,
    sim_world: &mut ee_sim::World,
    world_cell: &dyn ee_sim::world::game_hooks::GameWorld,
) -> EeSimDriverSpot {
    let spot = first_building(player, sim_world);
    if spot == 0 {
        return EeSimDriverSpot::default();
    }
    use crate::gamecpp::records::{read_unit_in, UnitKey};
    use ee_sim::tech::calamity_record::{CastOrder, CastTarget};
    let owner = world_cell;
    let Some((x, y, order)) = read_unit_in(
        UnitKey::Handle(spot),
        |_, unit| {
            let x = unit.rts.mTileX + 6;
            let y = unit.rts.mTileY + 6;
            let order = CastOrder { class: 9, caster: u32::MAX, player, target: CastTarget::Location(x, y) };
            Some((x, y, order))
        },
        sim_world,
    ) else {
        return EeSimDriverSpot::default();
    };
    let admission = {
        let world = &mut *sim_world;
        order.issue(world)
    };
    let cast = admission.finish(owner, sim_world);
    EeSimDriverSpot { found: true, x, y, count: if cast { 1 } else { 0 } }
}

/// The volcano's boulders on the map (every player's volcano projectiles' ids).
pub fn volcano_boulders(sim_world: &mut ee_sim::World) -> Vec<u32> {
    let boulder = EEUnitTypeID::kUnitTypeVolcanoProjectile as i64;
    let mut out = Vec::new();
    for i in 0..h(O::NumPlayers, 0, &[], sim_world) {
        let p = crate::tech_tree::objects::world_player(i, sim_world);
        let mut u = if p != 0 {
            crate::gamecpp::records::with_player(
                p,
                |p| ee_sim::ids::UnitHandle::opt_raw(p.objects.mFirstUnit),
                sim_world,
            )
        } else {
            0
        };
        while u != 0 {
            if h(O::UnitType, u, &[], sim_world) == boulder {
                out.push(gc::unit_id(u, sim_world) as u32);
            }
            u = crate::gamecpp::records::unit_next(u, sim_world);
        }
    }
    out
}

/// A rules override (EE-SIM --set; was EERulesAddOverride): Ok, else the problem.
pub fn rules_add(text: &str) -> Result<(), String> {
    crate::gamecpp::database::add_override(text.as_bytes()).map_err(|e| e.to_string())
}

/// The overrides that changed nothing, each with the reason (was EERulesOverrideProblems).
pub fn rules_problems() -> Vec<String> {
    crate::gamecpp::database::overrides().problems().iter().map(|p| String::from_utf8_lossy(p).into_owned()).collect()
}

/// The world's map and lock-ready flag (`gWorld.mMap`, [`crate::sim_world::is_lock_ready`]; `0` and `false` before the
/// world is made, and in a unit test).
pub fn world_map_and_lock(sim_world: &ee_sim::World) -> (usize, bool) {
    #[cfg(not(test))]
    {
        (sim_world.rts_record.mMap as usize, crate::sim_world::is_lock_ready())
    }
    #[cfg(test)]
    (0, false)
}

/// The saved game's (0) or the scenario's (1) file extension (`gSavedGameExtension`, `gScenarioExtension`: constants
/// Empire Earth.cpp constructs).
pub fn extension(which: i32) -> &'static str {
    if which == 0 {
        ".ees"
    } else {
        ".scn"
    }
}

/// `gUserInterface->PostCancelGame()` (0x412).
pub fn cancel_game() {
    #[cfg(not(test))]
    crate::ui_runtime::ui_objects::UiSignal::CancelGame.post();
}

/// The AI manifest's ids.
pub fn engine_ids() -> Vec<String> {
    crate::cp_engine::engine_ids()
}

pub use crate::game_log::unit_value;

// ------------------------------------------------------------------------------------------------ the sweeps

fn tag(name: &[u8; 4]) -> i64 {
    u32::from_le_bytes(*name) as i64
}

fn capture_only_list(recording: &cap::Recording, tags: &[i64]) {
    let list: Vec<u32> = tags.iter().map(|&t| t as u32).collect();
    recording.only(&list);
}

/// The combat formulas' sweep of the simulation capture (combat_sweep.rs, over the world views).
fn combat_capture_sweep(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    view: ee_sim::world::WorldView<'_>,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &ee_sim::World,
) {
    let clock = sim_world.saved_physics();
    let sweep = super::combat_sweep::EeSimDriverCombatSweep {
        recording: &shared.recording,
        tick_ms: clock.mTickTimeMs as i32,
        tick_seconds: clock.mTickSeconds,
        regeneration_interval: crate::gamecpp::database::data().rules.combat.regeneration_interval,
        conversion_faith_cost: world(WORLD_CONVERSION_FAITH_COST).mLongValue,
    };
    super::combat_sweep::ee_sim_driver_combat_sweep(owner, &sweep, view, sim_world);
}

/// The list search keeps missiles and torpedoes but excludes priests.
fn armed_units(player: usize, sim_world: &mut ee_sim::World) -> Vec<usize> {
    let mut all = Vec::new();
    let mut u = if player != 0 {
        crate::gamecpp::records::with_player(
            player,
            |p| ee_sim::ids::UnitHandle::opt_raw(p.objects.mFirstUnit),
            sim_world,
        )
    } else {
        0
    };
    while u != 0 {
        let c = crate::gamecpp::records::complex_of(u, sim_world);
        if c != 0
            && (crate::gamecpp::records::with_unit(u, |rec| rec.unit.mHitPoints, sim_world) as i64) as i32 > 0
            && crate::gamecpp::records::with_unit(u, |rec| rec.unit.mStats.is_some(), sim_world)
            && h(O::ComplexOnMap, c, &[], sim_world) != 0
            && (crate::gamecpp::records::with_unit(c, |rec| rec.rts.mTileX, sim_world) as i64) as i32 != -10000
            && hd(O::ComplexAttack, c, &[], &[], sim_world) > 0.0
            && h(O::ComplexIsPriest, c, &[], sim_world) == 0
        {
            all.push(c);
        }
        u = crate::gamecpp::records::unit_next(u, sim_world);
    }
    all
}

/// The unit-list target search's sweep (CBSL). No game of the capture profiles reaches EESearchTargetAlongList
/// (only anti-air ammunition 0x3c does, through EEFindNearbyTarget), so with EE_SIM_CAPTURE on it runs once, when the
/// game ends, over each player's newest 64 armed units on the map (priests left out: a list unit without a complex
/// unit reaches CanAttackClass through NULL there, as in the original): at the unit's tile, and two tiles off with
/// half the range again. Only its CBSL records are written (not the CBAF, CBLB, CBDP, CBHD records of the tests it
/// calls), and each unit's ignored targets are put back after it (IgnoreTarget, the expired entries' erase): the game
/// is over and no other record follows it.
fn list_search_sweep(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    recording: &cap::Recording,
    sim_world: &mut ee_sim::World,
) {
    capture_only(recording, tag(b"CBSL"));
    for p in 1..h(O::NumPlayers, 0, &[], sim_world) {
        let player = crate::tech_tree::objects::world_player(p, sim_world);
        if player == 0 {
            continue;
        }
        let all = armed_units(player, sim_world);
        let first = all.len().saturating_sub(64);
        for &a in &all[first..] {
            let saved = crate::gamecpp::records::with_unit(a, |rec| rec.complex.mIgnoredTargets.clone(), sim_world);
            let (x, y) = (
                (crate::gamecpp::records::with_unit(a, |rec| rec.rts.mTileX, sim_world) as i64),
                (crate::gamecpp::records::with_unit(a, |rec| rec.rts.mTileY, sim_world) as i64),
            );
            ee_sim::units::uu_search::game::search_along_list_in(
                owner,
                ee_sim::ids::UnitHandle::from_u64(a as u64),
                [x as i32, y as i32],
                1.0,
                sim_world,
            );
            crate::gamecpp::records::with_unit_mut(a, |rec| rec.complex.mIgnoredTargets.clone_from(&saved), sim_world);
            let (x, y) = (
                (crate::gamecpp::records::with_unit(a, |rec| rec.rts.mTileX, sim_world) as i64),
                (crate::gamecpp::records::with_unit(a, |rec| rec.rts.mTileY, sim_world) as i64),
            );
            ee_sim::units::uu_search::game::search_along_list_in(
                owner,
                ee_sim::ids::UnitHandle::from_u64(a as u64),
                [(x + 2) as i32, (y - 2) as i32],
                1.5,
                sim_world,
            );
            crate::gamecpp::records::with_unit_mut(a, |rec| rec.complex.mIgnoredTargets = saved, sim_world);
        }
    }
    capture_only(recording, 0);
}

#[test]
fn missile_classes_keep_slot_order_and_the_first_launcher() {
    use ee_sim::{ids::ClassId, world::UnitClass};
    let mut world = ee_sim::World::new();
    let table = world.unit_classes_mut();
    let mut missile = UnitClass::new();
    missile.fields.mCategory = EEUnitCategory::kUnitCategoryMissile as _;
    let id = ClassId::new(7);
    let launched = table.insert(id, missile).raw();
    let mut torpedo = UnitClass::new();
    torpedo.fields.mCategory = EEUnitCategory::kUnitCategoryTorpedo as _;
    let unarmed = table.insert(ClassId::new(2), torpedo).raw();
    let mut launcher = |i| {
        let mut class = UnitClass::new();
        class.links.mProjectileClass = Some(id);
        table.insert(ClassId::new(i), class).raw()
    };
    launcher(9);
    let first = launcher(3);
    assert_eq!(missile_launchers(table), [(unarmed, 0), (launched, first)]);
}

/// Select the first launcher in slot order for each projectile. Only handles
/// survive the read since creation and impact callbacks can mutate the world.
fn missile_launchers(table: &ee_sim::world::unit_class::UnitClassTable) -> Vec<(usize, usize)> {
    let mut first = vec![0; table.len()];
    for (_, class) in table.iter() {
        if let Some(slot) = class.links.mProjectileClass.and_then(|id| first.get_mut(id.index())) {
            if *slot == 0 {
                *slot = class.as_handle().raw();
            }
        }
    }
    table
        .iter()
        .filter_map(|(id, class)| {
            let category = class.fields.mCategory as i64;
            (category == EEUnitCategory::kUnitCategoryMissile as i64
                || category == EEUnitCategory::kUnitCategoryTorpedo as i64)
                .then(|| (class.as_handle().raw(), first[id.index()]))
        })
        .collect()
}

/// The class catalog and the published player chains belong to one world.
/// Release the arena before firing the first shot, which can change both lists.
#[derive(Default)]
struct MissileRoster {
    missiles: Vec<(usize, usize)>,
    armed: Vec<Vec<usize>>,
}
impl ee_sim::world::view::PlayerUnitScan for MissileRoster {
    fn begin(&mut self, world: &ee_sim::World, _: Option<&ee_sim::world::WorldView<'_>>) -> bool {
        self.missiles = missile_launchers(world.unit_classes());
        true
    }
    fn player<'a>(
        &mut self,
        world: &'a ee_sim::World,
        _: usize,
        units: impl Iterator<Item = ee_sim::world::UnitView<'a>>,
    ) {
        let mut armed = Vec::new();
        for unit in units {
            let Some(c) = unit.complex_unit_in(world) else { continue };
            if unit.hit_points() <= 0
                || unit.unit_fields().mStats.is_none()
                || !c.has_tile_node()
                || c.tile_xy().0 == -10000
            {
                continue;
            }
            if !c.stats().is_some_and(|stats| stats.upgrade().fields.mAttack > 0.0) {
                continue;
            }
            let Some(class) = c.class_in(world) else { continue };
            if ![EEUnitCategory::kUnitCategoryMissile as u64, EEUnitCategory::kUnitCategoryTorpedo as u64]
                .contains(&class.category())
            {
                armed.push(c.handle() as usize);
            }
        }
        if !armed.is_empty() {
            self.armed.push(armed);
        }
    }
}

/// The missile sweep (CBMA, CBMH and the impact tests' records). No game of the capture profiles flies a missile
/// (EEPMMissile: the missile and torpedo classes), so with EE_SIM_CAPTURE and --missile-sweep (the capture's missile
/// profile: the oracle's game, its own golden digests of those tags), when the game ends (after the unit-list
/// search's sweep), each player's newest four armed units on the map launch one missile of every missile and torpedo
/// class at the newest armed unit of the next player: the missile is created on the unit's tile 1.5 above it, its
/// launcher class the first class that fires it (else the unit's), alternately at the unit (attack unit) and at its
/// position (attack ground), launched as LaunchShot launches it (LaunchProjectile; a class without a launch delay
/// gets 0.3 s of boost so both steps fly) and put on the map as FlushWorld puts it (the queued placements, the
/// pending units). Then up to 120 ticks of the missile's update without its effects and sound: the physics model's
/// step, the flight time's count down, the water and ground impact tests (the first true ends it). Only the flight
/// steps' and impact tests' records are written, and no other thread's while it runs; the game is over and nothing
/// simulates after it.
fn missile_sweep(
    arena: &dyn ee_sim::world::game_hooks::GameWorld,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let recording = &shared.recording;
    capture_only_list(recording, &[tag(b"CBMA"), tag(b"CBMH"), tag(b"CBGI"), tag(b"CBWI")]);
    recording.exclusive(true);
    let mut roster = MissileRoster::default();
    ee_sim::world::WorldRead::borrowed(sim_world).scan_player_units(
        ee_sim::world::view::PlayerSlots::Published,
        1,
        &mut roster,
    );
    let MissileRoster { missiles, armed } = roster;
    let mut p = 0;
    while armed.len() > 1 && p < armed.len() {
        let target = *armed[(p + 1) % armed.len()].last().unwrap();
        let units = &armed[p];
        let first = units.len().saturating_sub(4);
        for (i, &a) in units.iter().enumerate().skip(first) {
            for (k, &(class, launcher)) in missiles.iter().enumerate() {
                if (crate::gamecpp::records::with_unit(target, |rec| rec.unit.mHitPoints, sim_world) as i64) as i32 <= 0
                    || (crate::gamecpp::records::with_unit(target, |rec| rec.rts.mTileX, sim_world) as i64) as i32
                        == -10000
                {
                    break;
                }
                let owner = crate::gamecpp::records::unit_player(a, sim_world);
                let tile = crate::gamecpp::records::with_unit(a, |unit| [unit.rts.mTileX, unit.rts.mTileY], sim_world);
                let player = gc::player_id(owner, sim_world) as i32;
                let created = ee_sim::ids::UnitHandle::opt_raw(ee_sim::units::uck_dispatch::game::create_unit(
                    arena,
                    ee_sim::ids::UnitClassHandle::from_raw(class),
                    ee_sim::ids::UnitHandle::from_raw(a),
                    tile,
                    player,
                    false,
                    sim_world,
                ));
                let m = if created != 0 { crate::gamecpp::records::complex_of(created, sim_world) } else { 0 };
                if m == 0 {
                    continue;
                }
                let mut start = super::sim_ops::location(a, sim_world); // the unit's physical model's location
                start.m[2][3] += 1.5;
                crate::gamecpp::records::with_unit_mut(m, |unit| unit.physical_model.location = start, sim_world);
                crate::gamecpp::gameops_direct::cx_set_launcher_class(
                    m,
                    if launcher != 0 { launcher } else { crate::gamecpp::records::unit_class(a, sim_world) },
                    sim_world,
                );
                ee_sim::units::u12a_small::set_owner(
                    &mut ee_sim::units::cu_body::game::Game::for_owner(arena),
                    ee_sim::ids::UnitHandle::from_raw(m),
                    ee_sim::ids::UnitHandle::from_raw(a),
                    sim_world,
                );
                let point = crate::gamecpp::gameops_direct::unit_position(target, sim_world);
                let at = [point.x, point.y, point.z];
                let goal = if ((i + k) & 1) == 0 {
                    ee_sim::units::goal_calls::attack_in(
                        arena,
                        false,
                        ee_sim::ids::UnitHandle::from_raw(m),
                        ee_sim::ids::UnitHandle::from_raw(target),
                        false,
                        sim_world,
                    )
                } else {
                    ee_sim::units::goal_calls::attack_ground_in(arena, false, at, sim_world)
                };
                ee_sim::units::goals::unit_set_goal_in(
                    arena,
                    m as u64,
                    ee_sim::units::goals::QueueEntry { goal: Some(goal), index: 0 },
                    false,
                    sim_world,
                );
                crate::gamecpp::gameops_direct::cx_set_velocity(
                    m,
                    crate::gamecpp::records::with_unit(a, |rec| rec.complex.mVelocity, sim_world),
                    sim_world,
                );
                ee_sim::units::uck_dispatch::game::launch_projectile(
                    arena,
                    ee_sim::ids::UnitClassHandle::from_raw(class),
                    ee_sim::ids::UnitHandle::from_raw(m),
                    at,
                    sim_world,
                );
                if crate::gamecpp::records::with_unit(m, |rec| rec.complex.mFlightTime, sim_world) == 0 {
                    crate::gamecpp::records::with_unit_mut(m, |unit| unit.complex.mFlightTime = 300, sim_world);
                }
                // onto the map, as the next tick's EEPhysics::FlushWorld puts a launched shot
                ee_sim::units::placement::flush_in(arena, sim_world);
                if let Some(owner) = ee_sim::ids::PlayerHandle::from_raw(owner) {
                    ee_sim::units::player_units::add_pending_units(arena, owner, false, true, sim_world);
                }
                let mut t = 0;
                while t < 120
                    && (crate::gamecpp::records::with_unit(m, |rec| rec.rts.mTileX, sim_world) as i64) as i32 != -10000
                    && crate::gamecpp::records::with_unit(m, |rec| rec.complex.mGoalState.is_some(), sim_world)
                {
                    crate::test_fixture::class_step(arena, class, m, sim_world);
                    let tick = sim_world.saved_physics().mTickTimeMs;
                    let elapsed = if tick != 0 { tick } else { 1 };
                    let flight = crate::gamecpp::records::with_unit(m, |rec| rec.complex.mFlightTime, sim_world);
                    if flight != 0 {
                        crate::gamecpp::records::with_unit_mut(
                            m,
                            |unit| unit.complex.mFlightTime = if flight > elapsed { flight - elapsed } else { 0 },
                            sim_world,
                        );
                    }
                    if ee_sim::units::uck_dispatch::game::check_impact(
                        arena,
                        ee_sim::ids::UnitClassHandle::from_raw(class),
                        ee_sim::ids::UnitHandle::from_raw(m),
                        true,
                        sim_world,
                    ) || ee_sim::units::uck_dispatch::game::check_impact(
                        arena,
                        ee_sim::ids::UnitClassHandle::from_raw(class),
                        ee_sim::ids::UnitHandle::from_raw(m),
                        false,
                        sim_world,
                    ) {
                        break;
                    }
                    t += 1;
                }
            }
        }
        p += 1;
    }
    recording.exclusive(false);
    capture_only(recording, 0);
}

/// TSGT, MAPS, MAPK: the app profile's end sweep of EEMap's sight and out-of-synch checksum (ee/EESightCapture.h).
pub fn sight_capture_sweep(
    arena: &dyn ee_sim::world::game_hooks::GameWorld,
    recording: &cap::Recording,
    sim_world: &mut ee_sim::World,
) {
    if !recording.active() || crate::gamecpp::map::map_in(sim_world) == 0 {
        return;
    }
    let radius = world(WORLD_WONDER_SIGHT_RADIUS).mFloatValue;
    let map_size = (crate::gamecpp::records::world_map_rts(sim_world).mSize as i64) as i32;
    let size = map_size as f32;
    let points = [[size * 0.5, size * 0.5], [5.5, 7.5], [size - 3.25, size * 0.3]];
    let n = gc::map::num_players(sim_world) as u32;
    for p in 1..n {
        let player = crate::gamecpp::records::player_at(sim_world, p as usize);
        let player = ee_sim::ids::PlayerHandle::from_raw(player);
        if player.is_none() {
            continue;
        }
        use ee_sim::units::tile_sight_host::sight_near_in;
        let shared = |[x, y]: [f32; 2]| [x + 2.0, y - 1.0];
        for point in points {
            sight_near_in(arena, player, point, radius, false, true, sim_world);
            sight_near_in(arena, player, shared(point), radius * 0.5, true, true, sim_world);
            sight_near_in(arena, player, point, radius, false, false, sim_world);
        }
        sight_near_in(arena, player, shared(points[0]), radius * 0.5, true, false, sim_world);
    }
    if n > 1 {
        let last = ee_sim::ids::PlayerHandle::from_raw(crate::gamecpp::records::player_at(sim_world, (n - 1) as usize));
        if let Some(last) = last {
            ee_sim::units::tile_sight_host::explore_unseen_in(arena, last, sim_world);
        }
        ee_sim::units::tile_sight_host::fog_seen_in(arena, last, sim_world);
    }
    // two full cycles of the checksum's 64 x 64 windows
    let bands = (map_size + 63) / 64;
    arena.update_in(sim_world, |world| {
        for _ in 0..2 * bands * bands + 1 {
            ee_sim::app::map::compute_checksum(world);
        }
    });
}

pub(super) fn capture_five_minutes(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    token: &ee_sim::world::WorldRead,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    ee_sim::formations::units::capture_sweep(sim_world);
    if let Some(view) = token.view_in(sim_world) {
        combat_capture_sweep(owner, view, shared, sim_world);
    }
    tech_capture::capture_sweep(owner, token, sim_world); // the tech trees' sweep (ee/EETechCapture.h)
    let environment = token.view_in(sim_world).and_then(|_| crate::gamecpp::persist_parts::calamity_owner(sim_world));
    let sweep = {
        let world = &*sim_world;
        if environment.is_some() {
            ee_sim::tech::calamity_cast_world::capture_sweep(world);
        }
        ee_sim::netmsg::decisions::UnitSweep::read(world)
    };
    let Some(sweep) = sweep else { return };
    // Read trade rates in resource order for the decision sweep.
    let rates = [
        1.0f32,
        1.0,
        world(WORLD_TRADE_RATE_FOOD_WOOD).mFloatValue,
        world(WORLD_TRADE_RATE_FOOD_WOOD).mFloatValue2,
        world(WORLD_TRADE_RATE_STONE_IRON).mFloatValue,
        1.0,
        world(WORLD_TRADE_RATE_STONE_IRON).mFloatValue2,
    ];
    crate::sim_world::check_capture(&shared.recording, sweep.capture(owner, &rates, sim_world));
}

pub(super) fn capture_minute(
    owner: &crate::sim_world::WorldCell,
    map: &mut crate::rts::minimap::WorkingMap,
    sim_world: &mut ee_sim::World,
    shared: &ee_sim::world::game_hooks::SharedWorld,
) {
    let recording = shared.recording.as_ref();
    if recording.active() && sim_world.minimap.installed() {
        // The driver's own changes since the tick show as well.
        map.draw(&owner.minimap, sim_world);
        crate::app::world_capture::ee_app_capture_minimap_snapshot(recording, map.layers());
    }
    let token = ee_sim::world::WorldRead::for_outputs(sim_world);
    ee_sim::app::sight_capture::whole(&token, Some(recording), SIGHT_SNAPSHOT, None, sim_world, |_| {});
}

/// One automatic dismissal per communications tick, using the same ordered
/// acceptance as the HUD without needing a UI queue or timer.
pub(super) fn close_scenario_dialog(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    if !owner.ui.dialogs_answered.load(std::sync::atomic::Ordering::Acquire) {
        return;
    }
    crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
        let Some(view) = scope.view_in(sim_world) else { return };
        let Some(mid) = ee_sim::ids::ScenarioManagerId::from_raw(view.fields().get().mScenarioManager as usize as u64)
        else {
            return;
        };

        let id = {
            let world = &*sim_world;
            world.scenario().manager(mid).and_then(|m| m.fields.mShowingDialog)
        };
        if let Some(id) = id {
            crate::physics::show_dialog(owner, id, sim_world);
        }
    });
}

/// The end of a game; `arg` 0: nothing swept, only the flush.
pub(super) fn end_sweep(
    arena: &dyn ee_sim::world::game_hooks::GameWorld,
    arg: i32,
    token: &ee_sim::world::WorldRead,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let recording = &shared.recording;
    if arg & 2 != 0 {
        // the 3D effects' sweep alone (the game's own records held since its start)
        recording.hold(false);
        if let Some(manager) = crate::gamecpp::fx_world::current(sim_world) {
            ee_render::gfx::effect_sweep::sweep(&manager, token, sim_world);
        }
        recording.flush_combat();
        recording.close();
        return;
    }
    if arg & 4 != 0 {
        // the active groups' sweep alone (the game's own records held since its start)
        recording.hold(false);
        ee_sim::units::ag_sweep::ee_units_ag_sweep(arena, recording, sim_world);
        recording.flush_combat();
        recording.close();
        return;
    }
    if arg & 1 != 0 {
        list_search_sweep(arena, recording, sim_world);
    }
    if arg & 8 != 0 {
        // EEMap's sight and out-of-synch checksum (MAPS, MAPK; their TSGT): no game reaches them. The changed sight
        // would reach the other threads: nothing records after it
        recording.flush_combat();
        capture_only_list(recording, &[tag(b"MAPS"), tag(b"MAPK"), tag(b"TSGT")]);
        recording.exclusive(true);
        sight_capture_sweep(arena, recording, sim_world);
        // EEWorld::RecordStatistics (WSTA): only a game left runs it (EEWorld::Clear); its random draws and the
        // computers' topped-up totals reach nothing after it
        capture_only(recording, tag(b"WSTA"));
        stats_capture::capture_sweep(shared, sim_world);
        recording.exclusive(false);
        capture_only(recording, 0);
        recording.close();
    }
    if arg & 16 != 0 {
        missile_sweep(arena, shared, sim_world);
        // the missiles it made stay on the map (the AI and UI threads would see them): nothing records after it
        recording.flush_combat();
        recording.close();
    }
    recording.flush_combat();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reloaded_computer_seat_resumes_competitive_victory_rules() {
        use ee_sim::units::player_kind::EeUnitsPlayerKindTag::{Computer, Human};
        let mut world = ee_sim::World::new();
        let mut options = super::super::options::Options::default();
        let id = ee_sim::ids::PlayerId::new(1).unwrap();
        let mut player = ee_sim::world::Player::new();
        player.kind.mKind = Human;
        world.set_player(id, Box::new(player));
        let local = world.player_handle(id);
        world.defeat_guard.configure(true);
        restore_local_seat(local, &mut options, &mut world);
        assert!(options.no_human_defeat && options.human_out);
        assert!(!world.defeat_guard.computer_match);
        assert!(world.defeat_guard.prevent_local_defeat());

        let mut computer = ee_sim::world::Player::new_computer();
        computer.kind.mKind = Computer;
        world.set_player(id, Box::new(computer));
        restore_local_seat(world.player_handle(id), &mut options, &mut world);
        assert!(!options.no_human_defeat && !options.human_out);
        assert!(world.defeat_guard.computer_match);
        assert!(!world.defeat_guard.prevent_local_defeat());
    }

    #[test]
    fn only_a_new_game_resets_the_driver_defeat_count() {
        let owner = crate::sim_world::WorldCell::isolated();
        let report = ee_sim::units::player_rest::DefeatReport::default();
        let lose = || owner.update(std::panic::Location::caller(), |world| world.defeat_guard.prevent_local_defeat());
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| configure_defeat_guard(&owner, true, Some(&report), sim_world));
        assert!(lose());
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| configure_defeat_guard(&owner, false, None, sim_world));
        assert!(!lose());
        assert_eq!(report.hits(), 1);
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| configure_defeat_guard(&owner, true, Some(&report), sim_world));
        assert_eq!(report.hits(), 0);
        assert!(lose());
        assert_eq!(report.hits(), 1);
    }

    #[test]
    fn tags_are_the_cpp_packing() {
        // EE_COMBAT_TAG('C', 'B', 'S', 'L'): a | b << 8 | c << 16 | d << 24
        assert_eq!(tag(b"CBSL"), (b'C' as i64) | (b'B' as i64) << 8 | (b'S' as i64) << 16 | (b'L' as i64) << 24);
    }

    #[test]
    fn sight_snapshot_is_the_header_kind() {
        // kSightSnapshot was 19 in the deleted ee/EESightCapture.h
        assert_eq!(SIGHT_SNAPSHOT as u32, 19);
    }
}
