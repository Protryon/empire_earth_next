//! What the player changes: the options, the rows, the ready boxes, the start and the way out.

use super::*;
use ee_sim::ai::seat::ComputerEngine;

fn game_option(choice: Choice) -> Option<LobbyOption> {
    Some(match choice {
        Choice::MapSize => LobbyOption::MapSize,
        Choice::Resources => LobbyOption::Resources,
        Choice::EpochStart => LobbyOption::EpochStart,
        Choice::EpochEnd => LobbyOption::EpochEnd,
        Choice::UnitLimit => LobbyOption::UnitLimit,
        Choice::Wonders => LobbyOption::Wonders,
        Choice::Variant => LobbyOption::Variant,
        Choice::Difficulty => LobbyOption::Difficulty,
        Choice::Speed => LobbyOption::Speed,
        _ => return None,
    })
}

fn option_edit(
    h: &mut (impl SetupValues + ?Sized),
    option: LobbyOption,
    selection: u32,
    epoch_count: i32,
    sim_world: &ee_sim::World,
) -> options::EeScreensLobbyOptionChange {
    let state = EeScreensLobbyOptionState {
        current: h.options(LobbySource::Lobby, sim_world),
        epoch_count,
        unit_limits: unit_limits(h),
    };
    let selectable = if option == LobbyOption::Variant { selectable_variants(h) } else { Vec::new() };
    options::option_change(option, selection, &state, &selectable)
}

/// The worker has no network or open menu to notify. Apply the same
/// ordered option messages directly to its private game.
#[cfg(not(test))]
pub(crate) fn apply_rules(selection: &crate::iced_ui::random_map::selection::Selection, world: &mut ee_sim::World) {
    use crate::iced_ui::random_map::{OPTION_CHECKS, OPTION_COMBOS};
    let h = &mut crate::lobby::lobby_form_ffi::LobbyFormHost;
    let count = h.epoch_titles(world).count;
    let name = h.generator_name(selection.option(Choice::MapType));
    world.lobby_options.map_type.assign_bytes(&name);
    let combos = OPTION_COMBOS.iter().filter_map(|c| Some((game_option(c.choice)?, selection.option(c.choice))));
    let checks = OPTION_CHECKS.iter().map(|c| (c.flag.option(), u32::from(selection.checked(c.flag))));
    for (option, line) in combos.chain(checks) {
        let edit = option_edit(h, option, line, count, world);
        for message in edit.messages {
            crate::lobby::lobby_form_ffi::set_option(message.option, i64::from(message.value), world);
            if edit.set_difficulty {
                h.call(LobbyCall::DifficultyLevels(message.value as u32), world);
            }
        }
    }
}

/// An option event's change: each message sent and its value stored.
fn change_option<H: LobbyHost + ?Sized>(h: &mut H, option: LobbyOption, selection: u32, sim_world: &mut ee_sim::World) {
    let titles = h.epoch_titles(sim_world);
    let change = option_edit(h, option, selection, titles.count, sim_world);
    for (i, m) in change.messages.iter().enumerate() {
        if i == 0 && change.update_epoch_end {
            update_epoch_end(h, &titles);
        }
        if change.set_difficulty {
            h.call(LobbyCall::DifficultyLevels(m.value as u32), sim_world);
        }
        send_option(h, m.option, m.value as u32, sim_world);
    }
}

/// A check box option's event: its state.
pub(super) fn change_flag<H: LobbyHost + ?Sized>(
    h: &mut H,
    option: LobbyOption,
    control: Control,
    sim_world: &mut ee_sim::World,
) {
    let checked = h.checked(control);
    change_option(h, option, checked.into(), sim_world);
}

/// A combo box option's event: its selection (none: nothing).
pub(super) fn change_selection<H: LobbyHost + ?Sized>(
    h: &mut H,
    option: LobbyOption,
    control: Control,
    sim_world: &mut ee_sim::World,
) {
    if let Some(line) = h.selection(control) {
        change_option(h, option, line, sim_world);
    }
}

/// Step the player colour up or down, wrapping in 16, and send it.
pub(super) fn change_colour<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    seat: LobbySeat,
    up: bool,
    sim_world: &mut ee_sim::World,
) {
    let mut p = lobby_player(h, seat, sim_world);
    p.r.color = {
        let colour = &mut s.borrow_mut().colours[seat.index()];
        *colour = crate::lobby::setup::next_colour(*colour, !up);
        *colour
    };
    player_info(h, SlotField::Colour, p.r.slot, p.r.color, sim_world);
    h.put_player(&p, sim_world);
}

/// `EEUIELEChangePlayerType`: the host asks before booting a human from a slot, other changes apply and are sent at
/// once; a client can only switch its own slot between player and observer.
pub(super) fn change_player_type<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    seat: LobbySeat,
    sim_world: &mut ee_sim::World,
) {
    let mut p = lobby_player(h, seat, sim_world);
    let Some(mut line) = h.selection(Control::PlayerType(seat)) else { return };
    let mut ask = false;
    if h.is_server() && !p.r.is_local {
        let mut menu = s.borrow().menus[p.r.slot as usize];
        // (a line past the menu's: no known kind)
        let kind_of =
            |menu: Option<TypeMenu>, line| menu.and_then(|menu| menu.kind_of(line)).unwrap_or(PlayerKind::Unknown);
        if kind_of(menu, line) == p.r.kind {
            return;
        }
        if p.r.kind.is_person() {
            ask = true;
            // a joined human's box lists its name first: skip that entry and map the rest through
            // the same menu without the name; picking the name changes nothing
            if let Some(without) = menu.and_then(TypeMenu::without_name) {
                if line == 0 {
                    return;
                }
                line -= 1;
                menu = Some(without);
            }
        }
        p.r.kind = kind_of(menu, line);
    } else {
        let changed = match p.r.kind {
            PlayerKind::Human => line != 0,
            PlayerKind::Observer => line != 1,
            _ => false,
        };
        if !changed {
            return;
        }
        match line {
            0 => p.r.kind = PlayerKind::Human,
            1 => p.r.kind = PlayerKind::Observer,
            _ => {}
        }
    }
    if ask {
        let question = h.string(string_ids::IDS_BOOT_THIS_PLAYER);
        h.ask_to_boot(&question, p);
    } else {
        h.put_player(&p, sim_world);
        show_player(h, s, &p, Some(SlotField::Kind), sim_world);
        player_info(h, SlotField::Kind, p.r.slot, p.r.kind as u32, sim_world);
    }
}

/// `EEUIELEChangeReady`: the local player ready or not (the host also its computer slots), refused on a taken colour;
/// sent, the rows shown again.
pub(super) fn change_ready<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    seat: LobbySeat,
    sim_world: &mut ee_sim::World,
) {
    let mut p = lobby_player(h, seat, sim_world);
    let control = Control::Ready(seat);
    let ready = h.checked(control);
    if ready == p.r.is_ready {
        return;
    }
    let set_ready = |h: &mut H, p: &mut LobbyPlayer, sim_world: &mut ee_sim::World| {
        p.r.is_ready = ready;
        h.put_player(p, sim_world);
        player_info(h, SlotField::Ready, p.r.slot, ready.into(), sim_world);
    };
    if ready && !is_color_unique(h, p.r.color, sim_world) {
        message_string(h, string_ids::IDS_PLAYER_COLOR_ALREADY_SELECTED);
        h.change(ControlChange::SetChecked(control, false));
    } else if h.is_server() {
        for seat in LobbySeat::all() {
            p = lobby_player(h, seat, sim_world);
            if p.r.is_local || p.r.kind == PlayerKind::Computer {
                set_ready(h, &mut p, sim_world);
            }
        }
    } else {
        set_ready(h, &mut p, sim_world);
    }
    if h.is_server() {
        let ready = h.checked(control);
        for seat in LobbySeat::all().skip(1) {
            let mut other = lobby_player(h, seat, sim_world);
            if other.r.kind == PlayerKind::Computer {
                other.r.is_ready = ready;
            }
            show_player(h, s, &other, None, sim_world);
        }
        p = lobby_player(h, LobbySeat::HOST, sim_world);
        p.r.is_ready = ready;
        show_player(h, s, &p, None, sim_world);
        show_game_options(h, LobbySource::Lobby, sim_world);
    } else {
        show_player(h, s, &p, None, sim_world);
    }
}

/// The boot question answered yes: the slot's client booted, the slot reset (not ready, default citizens, no name or
/// team, the classic engine) to the chosen type.
pub(super) fn boot_yes<H: LobbyHost + ?Sized>(h: &mut H, mut p: LobbyPlayer, sim_world: &mut ee_sim::World) {
    p.r.is_ready = false;
    p.r.citizens = h.rule(LobbyRule::StartingCitizens);
    p.name.clear();
    p.r.ping = 0.0;
    p.r.team = 0;
    p.r.engine = ComputerEngine::Classic;
    h.refuse(&p);
    h.put_player(&p, sim_world);
}

/// `EEUIELEStart`: the game started when the checks pass: the server closed to new players, start loading sent with
/// a random seed, the options saved as the last game's.
pub(super) fn start<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    if check_start(h, sim_world) {
        let humans = LobbySeat::all().filter(|&seat| lobby_player(h, seat, sim_world).r.kind.is_person()).count();
        h.call(LobbyCall::StartServer, sim_world);
        let seed = h.random_seed();
        h.call(LobbyCall::StartLoading { humans: humans as u32, seed }, sim_world);
        h.call(LobbyCall::SaveLastOptions, sim_world);
    }
}

/// A load screen's open event: the file list on the folder (the last name preselected), Cancel and Load hooked up
/// (and the scenario's title).
pub(super) fn open_load<H: LobbyHost + ?Sized>(h: &mut H, kind: FileKind) {
    let extension = h.extension(kind);
    let directory = ["data\\", kind.directory()].concat();
    let name = h.last_name(kind);
    let (load, title) = match kind {
        FileKind::Scenario => (LobbyEvent::LoadScenario, Some(h.string(string_ids::IDS_PLAY_SCENARIO))),
        FileKind::SavedGame => (LobbyEvent::LoadSavedGame, None),
    };
    h.fill_load_screen(LoadScreen {
        directory: directory.as_bytes(),
        extension: &extension,
        name: &name,
        load,
        title: title.as_deref(),
    });
}

/// Apply an iced command once the model has accepted its value. Host calls
/// can refresh other controls, so no mailbox lock may span this call.
pub(crate) fn apply_setup<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    command: Command,
    sim_world: &mut ee_sim::World,
) {
    match command {
        Command::Start => start(h, sim_world),
        Command::Cancel => cancel(h, sim_world),
        Command::CycleColor { seat, back } => change_colour(h, s, seat.into(), !back, sim_world),
        Command::Set { flag, checked } => {
            change_option(h, flag.option(), u32::from(checked), sim_world);
        }
        Command::Select { choice, line } => {
            let option = match choice {
                Choice::PlayerType(seat) => return change_player_type(h, s, seat.into(), sim_world),
                Choice::Citizens(seat) => return change_citizens(h, seat.into(), sim_world),
                Choice::Engine(seat) => return change_engine(h, seat.into(), sim_world),
                Choice::Team(seat) => return change_team(h, seat.into(), sim_world),
                Choice::MapType => return change_map_type(h, line, sim_world),
                option => game_option(option).expect("game option"),
            };
            change_option(h, option, line, sim_world);
        }
    }
}

pub(super) fn change_citizens<H: LobbyHost + ?Sized>(h: &mut H, seat: LobbySeat, sim_world: &mut ee_sim::World) {
    let Some(line) = h.selection(Control::Citizens(seat)) else { return };
    let mut p = lobby_player(h, seat, sim_world);
    if p.r.citizens != line + 1 {
        p.r.citizens = line + 1;
        player_info(h, SlotField::Citizens, p.r.slot, p.r.citizens, sim_world);
        h.put_player(&p, sim_world);
    }
}

pub(super) fn change_engine<H: LobbyHost + ?Sized>(h: &mut H, seat: LobbySeat, sim_world: &mut ee_sim::World) {
    if !h.is_server() {
        return;
    }
    let Some(line) = h.selection(Control::Engine(seat)) else { return };
    let Some(&choice) = h.engine_choices().get(line as usize) else { return };
    let mut p = lobby_player(h, seat, sim_world);
    if p.r.kind == PlayerKind::Computer && p.r.engine != choice {
        p.r.engine = choice;
        player_info(h, SlotField::Engine, p.r.slot, p.r.engine.number(), sim_world);
        h.put_player(&p, sim_world);
    }
}

pub(super) fn change_team<H: LobbyHost + ?Sized>(h: &mut H, seat: LobbySeat, sim_world: &mut ee_sim::World) {
    let Some(line) = h.selection(Control::Team(seat)) else { return };
    let mut p = lobby_player(h, seat, sim_world);
    p.r.team = line;
    player_info(h, SlotField::Team, p.r.slot, p.r.team, sim_world);
    h.put_player(&p, sim_world);
}

pub(super) fn cancel<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let leave = if h.is_client() { LobbyCall::Disconnect } else { LobbyCall::RemoveHost };
    h.call(leave, sim_world);
    h.close_form();
}

pub(super) fn change_map_type<H: LobbyHost + ?Sized>(h: &mut H, line: u32, sim_world: &mut ee_sim::World) {
    let name = h.generator_name(line);
    if options::map_type_changed(&name, &h.map_type(sim_world)) {
        h.send_map_type(line, &name);
        h.set_map_type(&name, sim_world);
    }
}
