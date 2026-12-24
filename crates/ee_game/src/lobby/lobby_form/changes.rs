//! What the player changes: the options, the rows, the ready boxes, the start and the way out.

use super::*;

// ---- the option events

/// An option event's change (ee_screens lobby_options.rs option_change): each message sent and its value stored.
fn change_option<H: LobbyHost + ?Sized>(h: &mut H, option: LobbyOption, selection: u32, sim_world: &mut ee_sim::World) {
    let o = h.options(LobbySource::Lobby, sim_world);
    let titles = h.epoch_titles(sim_world);
    let state =
        EeScreensLobbyOptionState { current: o, epoch_count: titles.count, unit_limits: unit_limits(h, sim_world) };
    let selectable = if option == LobbyOption::Variant { selectable_variants(h, sim_world) } else { Vec::new() };
    let change = options::option_change(option, selection as u32, &state, &selectable);
    for (i, m) in change.messages.iter().enumerate() {
        if i == 0 && change.update_epoch_end {
            update_epoch_end(h, &titles, sim_world);
        }
        if change.set_difficulty {
            h.call(LE_FORM_LOBBY, LobbyCall::DifficultyLevels(m.value as u32), sim_world);
        }
        h.call(LE_FORM_LOBBY, LobbyCall::SendOption { option: m.option, value: m.value as u32 }, sim_world);
        h.call(LE_FORM_LOBBY, LobbyCall::SetOption { option: m.option, value: m.value as u32 }, sim_world);
    }
}

/// A check box option's event: its state.
pub(super) fn change_flag<H: LobbyHost + ?Sized>(
    h: &mut H,
    option: LobbyOption,
    control: u32,
    sim_world: &mut ee_sim::World,
) {
    let checked = h.call(LE_FORM_EVENT, LobbyCall::Checkbox(control), sim_world);
    change_option(h, option, checked, sim_world);
}

/// A combo box option's event: its selection (none: nothing).
pub(super) fn change_selection<H: LobbyHost + ?Sized>(
    h: &mut H,
    option: LobbyOption,
    control: u32,
    sim_world: &mut ee_sim::World,
) {
    let (ok, selection) = h.selection(LE_FORM_EVENT, control);
    if !ok {
        return;
    }
    change_option(h, option, selection, sim_world);
}

/// Step the player colour up or down, wrapping in 16, and send it.
pub(super) fn change_colour<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    control: u32,
    up: bool,
    sim_world: &mut ee_sim::World,
) {
    let mut p = lobby_player(h, control.wrapping_sub(LE_COLOUR) as u32, sim_world);
    let colour = {
        let mut st = s.borrow_mut();
        let c = &mut st.colours[control.wrapping_sub(LE_COLOUR) as usize];
        *c = if up {
            if c.wrapping_add(1) >= 16 {
                0
            } else {
                *c + 1
            }
        } else if *c == 0 {
            15
        } else {
            *c - 1
        };
        *c
    };
    p.r.color = colour;
    player_info(h, SlotField::Colour, p.r.slot, p.r.color as u32, sim_world);
    put_lobby_player(h, p.r.slot, &p, sim_world);
}

/// `EEUIELEChangePlayerType`: the host asks before booting a human from a slot, other changes apply and are sent at
/// once; a client can only switch its own slot between player and observer.
pub(super) fn change_player_type<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    control: u32,
    sim_world: &mut ee_sim::World,
) {
    let mut p = lobby_player(h, control.wrapping_sub(LE_TYPE) as u32, sim_world);
    let (ok, selection) = h.selection(LE_FORM_EVENT, control);
    if ok {
        let mut selection = selection as u32;
        let mut ask = false;
        let mut changed = false;
        if is_server(h, sim_world) && !p.r.is_local {
            let mut menu = s.borrow().menus[p.r.slot as usize];
            // (a line past the menu's: no known kind)
            let kind_of =
                |menu: Option<TypeMenu>, line| menu.and_then(|menu| menu.kind_of(line)).unwrap_or(PlayerKind::Unknown);
            changed = kind_of(menu, selection) != p.r.kind;
            if changed {
                if p.r.kind.is_person() {
                    ask = true;
                    // a joined human's box lists its name first: skip that entry and map the rest through
                    // the same menu without the name; picking the name changes nothing
                    if let Some(without) = menu.and_then(TypeMenu::without_name) {
                        if selection == 0 {
                            changed = false;
                        }
                        selection = selection.wrapping_sub(1);
                        menu = Some(without);
                    }
                }
                if changed {
                    p.r.kind = kind_of(menu, selection);
                }
            }
        } else {
            match p.r.kind {
                PlayerKind::Human => changed = selection != 0,
                PlayerKind::Observer => changed = selection != 1,
                _ => {}
            }
            if changed {
                match selection {
                    0 => p.r.kind = PlayerKind::Human,
                    1 => p.r.kind = PlayerKind::Observer,
                    _ => {}
                }
            }
        }
        if changed {
            if ask {
                h.put_player(LobbySource::Boot, 0, &p, sim_world);
                let text = h.string(LE_IDS_BOOT);
                h.put_text(LE_FORM_LOBBY, TextTarget::BootQuestion, &text, sim_world);
            } else {
                put_lobby_player(h, p.r.slot, &p, sim_world);
                let host = lobby_player(h, 0, sim_world);
                show_player(h, s, &p, &host, Some(SlotField::Kind), sim_world);
                player_info(h, SlotField::Kind, p.r.slot, p.r.kind as u32, sim_world);
            }
        }
    }
}

/// `EEUIELEChangeReady`: the local player ready or not (the host also its computer slots), refused on a taken colour;
/// sent, the rows redrawn, Cancel hidden while ready.
pub(super) fn change_ready<H: LobbyHost + ?Sized>(
    h: &mut H,
    control: u32,
    s: &RefCell<LobbyForm>,
    sim_world: &mut ee_sim::World,
) {
    let mut p = lobby_player(h, control.wrapping_sub(LE_READY) as u32, sim_world);
    let checked =
        |h: &mut H, sim_world: &mut ee_sim::World| h.call(LE_FORM_EVENT, LobbyCall::Checkbox(control), sim_world) != 0;
    if checked(h, sim_world) != p.r.is_ready {
        if checked(h, sim_world) && !is_color_unique(h, p.r.color, sim_world) {
            let text = h.string(LE_IDS_COLOR_TAKEN);
            message(h, &text, sim_world);
            let now = checked(h, sim_world);
            h.call(LE_FORM_EVENT, LobbyCall::SetCheckbox { control, checked: !now }, sim_world);
        } else if is_server(h, sim_world) {
            for i in 0..16 {
                p = lobby_player(h, i, sim_world);
                if !p.r.is_local && p.r.kind != PlayerKind::Computer {
                    continue;
                }
                p.r.is_ready = checked(h, sim_world);
                put_lobby_player(h, p.r.slot, &p, sim_world);
                player_info(h, SlotField::Ready, p.r.slot, p.r.is_ready as u32, sim_world);
            }
        } else {
            p.r.is_ready = checked(h, sim_world);
            put_lobby_player(h, p.r.slot, &p, sim_world);
            player_info(h, SlotField::Ready, p.r.slot, p.r.is_ready as u32, sim_world);
        }
        if is_server(h, sim_world) {
            p = lobby_player(h, 0, sim_world);
            p.r.is_ready = checked(h, sim_world);
            for i in 1..16 {
                let mut other = lobby_player(h, i, sim_world);
                if other.r.kind == PlayerKind::Computer {
                    other.r.is_ready = p.r.is_ready;
                }
                show_player(h, s, &other, &p, None, sim_world);
            }
            show_player(h, s, &p, &p, None, sim_world);
            show_game_options(h, LobbySource::Lobby, &p, sim_world);
        } else {
            let other = lobby_player(h, 0, sim_world);
            show_player(h, s, &p, &other, None, sim_world);
        }
        let ready = checked(h, sim_world);
        show(h, LE_FORM_EVENT, LE_CANCEL, !ready, sim_world);
    }
}

/// The boot question answered yes: the slot's client booted, the slot reset (not ready, default citizens, no name or
/// team, the classic engine) to the chosen type.
pub(super) fn boot_yes<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let mut p = h.player(LobbySource::Boot, 0, sim_world);
    p.r.is_ready = false;
    p.r.citizens = rule(h, LobbyRule::StartingCitizens, sim_world) as u32;
    p.name.clear();
    p.r.ping = 0.0;
    p.r.team = 0;
    p.r.engine = 0; // port: kEECPChoiceClassic
    h.put_player(LobbySource::Boot, 0, &p, sim_world);
    h.call(LE_FORM_LOBBY, LobbyCall::BootRefuse(p.r.kind), sim_world);
    put_lobby_player(h, p.r.slot, &p, sim_world);
    h.call(LE_FORM_LOBBY, LobbyCall::BootFree, sim_world);
}

/// The boot question answered no: the slot's type box back on its first line.
pub(super) fn boot_no<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let p = h.player(LobbySource::Boot, 0, sim_world);
    select(h, LE_FORM_LOBBY, (p.r.slot as u32).wrapping_add(LE_TYPE), 0, sim_world);
    h.call(LE_FORM_LOBBY, LobbyCall::BootFree, sim_world);
}

/// `EEUIELEStart`: the game started when the checks pass: the server closed to new players, start loading sent with
/// a random seed, the options saved as the last game's, Start hidden.
pub(super) fn start<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    if check_start(h, sim_world) {
        let mut humans = 0u8;
        for i in 0..16 {
            if lobby_player(h, i, sim_world).r.kind.is_person() {
                humans = humans.wrapping_add(1);
            }
        }
        h.call(LE_FORM_LOBBY, LobbyCall::StartServer, sim_world);
        h.call(LE_FORM_LOBBY, LobbyCall::SrandTime, sim_world);
        let seed = h.call(LE_FORM_LOBBY, LobbyCall::Rand, sim_world);
        h.call(LE_FORM_LOBBY, LobbyCall::StartLoading { humans: humans as u32, seed }, sim_world);
        h.call(LE_FORM_LOBBY, LobbyCall::SaveLastOptions, sim_world);
        show(h, LE_FORM_EVENT, LE_START, false, sim_world);
    }
}

/// A load screen's open event: the file list on the folder (the last name preselected), Cancel and Load hooked up
/// (and the scenario's title).
pub(super) fn open_load<H: LobbyHost + ?Sized>(h: &mut H, scenario: bool, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_EVENT;
    let (extension, directory, name, load) = if scenario {
        (
            h.text(F, LobbyText::ScenarioExtension, sim_world),
            &b"data\\Scenarios\\"[..],
            h.text(F, LobbyText::ScenarioName, sim_world),
            LobbyEvent::LoadScenario,
        )
    } else {
        (
            h.text(F, LobbyText::SavedExtension, sim_world),
            &b"data\\Saved Games\\"[..],
            h.text(F, LobbyText::SavedName, sim_world),
            LobbyEvent::LoadSavedGame,
        )
    };
    let parts = [&extension[..], b"\0", directory, b"\0", &name[..]].concat();
    h.put_text(F, TextTarget::FileList, &parts, sim_world);
    trigger(h, F, LE_LOAD_CANCEL, Fire::ButtonUp, LobbyEvent::CancelLoad, sim_world);
    trigger(h, F, LE_LOAD_LOAD, Fire::ButtonUp, load, sim_world);
    trigger(h, F, LE_LOAD_LIST, Fire::DoubleClick, load, sim_world);
    if scenario {
        let text = h.string(LE_IDS_PLAY_SCENARIO);
        label(h, F, LE_LOAD_TITLE, &text, sim_world);
    }
}

/// Resolve the controls only in the host model. Iced sends a seat or a named
/// setting and never supplies the event that should run for a selection.
impl Choice {
    pub(crate) fn control(self) -> u32 {
        match self {
            Self::PlayerType(seat) => LE_TYPE + seat.index(),
            Self::Team(seat) => LE_TEAM + seat.index(),
            Self::Citizens(seat) => LE_CITIZENS + seat.index(),
            Self::Engine(seat) => LE_ENGINE + seat.index(),
            Self::MapSize => LE_MAP_SIZE,
            Self::MapType => LE_MAP_TYPE,
            Self::Resources => LE_RESOURCES,
            Self::EpochStart => LE_EPOCH_START,
            Self::EpochEnd => LE_EPOCH_END,
            Self::UnitLimit => LE_UNIT_LIMIT,
            Self::Wonders => LE_WONDERS,
            Self::Variant => LE_VARIANT,
            Self::Difficulty => LE_DIFFICULTY,
            Self::Speed => LE_SPEED,
        }
    }
}

impl Flag {
    pub(crate) fn control(self) -> u32 {
        match self {
            Self::RevealMap => LE_CHECK_REVEAL,
            Self::CustomCivs => LE_CHECK_CUSTOM,
            Self::LockTeams => LE_CHECK_LOCK_TEAMS,
            Self::LockSpeed => LE_CHECK_LOCK_SPEED,
            Self::CheatCodes => LE_CHECK_CHEATS,
        }
    }

    fn option(self) -> LobbyOption {
        match self {
            Self::RevealMap => LobbyOption::RevealMap,
            Self::CustomCivs => LobbyOption::CustomCivs,
            Self::LockTeams => LobbyOption::LockTeams,
            Self::LockSpeed => LobbyOption::LockSpeed,
            Self::CheatCodes => LobbyOption::CheatCodes,
        }
    }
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
        Command::CycleColor { seat, back } => change_colour(h, s, LE_COLOUR + seat.index(), !back, sim_world),
        Command::Set { flag, checked } => {
            change_option(h, flag.option(), u32::from(checked), sim_world);
        }
        Command::Select { choice, line } => {
            let control = choice.control();
            let option = match choice {
                Choice::PlayerType(_) => return change_player_type(h, s, control, sim_world),
                Choice::Citizens(_) => return change_citizens(h, |_, _| control, sim_world),
                Choice::Engine(_) => return change_engine(h, |_, _| control, sim_world),
                Choice::Team(_) => return change_team(h, |_, _| control, sim_world),
                Choice::MapType => return change_map_type(h, line, sim_world),
                Choice::MapSize => LobbyOption::MapSize,
                Choice::Resources => LobbyOption::Resources,
                Choice::EpochStart => LobbyOption::EpochStart,
                Choice::EpochEnd => LobbyOption::EpochEnd,
                Choice::UnitLimit => LobbyOption::UnitLimit,
                Choice::Wonders => LobbyOption::Wonders,
                Choice::Variant => LobbyOption::Variant,
                Choice::Difficulty => LobbyOption::Difficulty,
                Choice::Speed => LobbyOption::Speed,
            };
            change_option(h, option, line, sim_world);
        }
    }
}

pub(super) fn change_citizens<H: LobbyHost + ?Sized>(
    h: &mut H,
    entity: impl FnOnce(&mut H, &mut ee_sim::World) -> u32,
    sim_world: &mut ee_sim::World,
) {
    let control = entity(h, sim_world);
    let (ok, selection) = h.selection(LE_FORM_EVENT, control);
    if ok {
        let mut p = lobby_player(h, control.wrapping_sub(LE_CITIZENS) as u32, sim_world);
        if (p.r.citizens as u32).wrapping_sub(1) != selection {
            p.r.citizens = selection.wrapping_add(1) as u32;
            player_info(h, SlotField::Citizens, p.r.slot, p.r.citizens as u32, sim_world);
            put_lobby_player(h, p.r.slot, &p, sim_world);
        }
    }
}

pub(super) fn change_engine<H: LobbyHost + ?Sized>(
    h: &mut H,
    entity: impl FnOnce(&mut H, &mut ee_sim::World) -> u32,
    sim_world: &mut ee_sim::World,
) {
    let control = entity(h, sim_world);
    if is_server(h, sim_world) {
        let (ok, selection) = h.selection(LE_FORM_EVENT, control);
        if let Some(&choice) = h.engine_choices().get(selection as usize).filter(|_| ok) {
            let mut p = lobby_player(h, control.wrapping_sub(LE_ENGINE) as u32, sim_world);
            if p.r.kind == PlayerKind::Computer && p.r.engine != choice {
                p.r.engine = choice;
                player_info(h, SlotField::Engine, p.r.slot, p.r.engine as u32, sim_world);
                put_lobby_player(h, p.r.slot, &p, sim_world);
            }
        }
    }
}

pub(super) fn change_team<H: LobbyHost + ?Sized>(
    h: &mut H,
    entity: impl FnOnce(&mut H, &mut ee_sim::World) -> u32,
    sim_world: &mut ee_sim::World,
) {
    let control = entity(h, sim_world);
    let mut p = lobby_player(h, control.wrapping_sub(LE_TEAM) as u32, sim_world);
    let (ok, selection) = h.selection(LE_FORM_EVENT, control);
    if ok {
        p.r.team = selection as u32;
        player_info(h, SlotField::Team, p.r.slot, p.r.team as u32, sim_world);
        put_lobby_player(h, p.r.slot, &p, sim_world);
    }
}

pub(super) fn cancel<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let close = h.call(LE_FORM_LOBBY, LobbyCall::LobbyRejoin, sim_world) != 0;
    if h.call(LE_FORM_LOBBY, LobbyCall::IsClient, sim_world) != 0 {
        h.call(LE_FORM_LOBBY, LobbyCall::Disconnect, sim_world);
    } else {
        h.call(LE_FORM_LOBBY, LobbyCall::RemoveHost, sim_world);
    }
    if close {
        h.close_form();
    }
}

pub(super) fn change_map_type<H: LobbyHost + ?Sized>(h: &mut H, selection: u32, sim_world: &mut ee_sim::World) {
    let name = h.text(LE_FORM_LOBBY, LobbyText::GeneratorName(selection), sim_world);
    let current = h.text(LE_FORM_LOBBY, LobbyText::MapType, sim_world);
    if options::map_type_changed(&name, &current) {
        h.put_text(LE_FORM_LOBBY, TextTarget::SendMapType(selection), &name, sim_world);
        h.put_text(LE_FORM_LOBBY, TextTarget::MapType, &name, sim_world);
    }
}
