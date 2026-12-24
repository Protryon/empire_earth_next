//! A player's row: the boxes of its type, team, colour, citizens and AI.

use super::*;

/// `LobbyShowPlayer`: a slot's row, or the part of it that shows one value (the kind: the type box and the engine;
/// the ping has no control).
pub fn show_player<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    p: &LobbyPlayer,
    part: Option<SlotField>,
    sim_world: &mut ee_sim::World,
) {
    if !h.visible() {
        return;
    }
    let Some(seat) = LobbySeat::from_index(p.r.slot as usize) else { return };
    let shows = |field: SlotField| part.is_none_or(|part| part == field);
    if shows(SlotField::Kind) {
        show_row(h, s, seat, p, sim_world);
    }
    if shows(SlotField::Ready) {
        h.change(ControlChange::SetChecked(Control::Ready(seat), p.r.is_ready));
    }
    if shows(SlotField::Colour) && h.has_trigger(Control::Colour(seat), Fire::RightUp) {
        s.borrow_mut().colours[seat.index()] = p.r.color;
    }
    if shows(SlotField::Team) {
        let team = lobby_player(h, seat, sim_world).r.team;
        if h.selection(Control::Team(seat)) != Some(team) {
            select(h, Control::Team(seat), team);
        }
    }
    if shows(SlotField::Citizens) {
        select(h, Control::Citizens(seat), p.r.citizens.wrapping_sub(1));
    }
    if shows(SlotField::Engine) || part == Some(SlotField::Kind) {
        show_engine(h, seat, p);
    }
}

/// `LobbyShowHostRow` or `LobbyShowClientRow`: the type box, filled again when its menu changes, and whether the
/// team box takes a change.
fn show_row<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    seat: LobbySeat,
    p: &LobbyPlayer,
    sim_world: &mut ee_sim::World,
) {
    let load_type = h.options(LobbySource::Lobby, sim_world).load_type;
    let row = if h.is_server() { players::host_row(&p.r, load_type) } else { players::client_row(&p.r, load_type) };
    if s.borrow_mut().menus[seat.index()].replace(row.menu) != Some(row.menu) {
        fill_player_types(h, row.menu, seat, p);
    }
    trigger(h, Control::Team(seat), Fire::Selection, row.edits_team.then_some(LobbyEvent::Team));
}

/// `LobbyFillPlayerTypes`: the type box's lines of a menu, then the slot's type selected.
fn fill_player_types<H: LobbyHost + ?Sized>(h: &mut H, menu: TypeMenu, seat: LobbySeat, p: &LobbyPlayer) {
    let control = Control::PlayerType(seat);
    h.change(ControlChange::Clear(control));
    for &(line, _) in menu.lines() {
        let id = match line {
            SlotText::Name => {
                append(h, control, &p.name);
                continue;
            }
            SlotText::Open => string_ids::IDS_OPEN,
            SlotText::Computer => string_ids::IDS_COMPUTER,
            SlotText::Closed => string_ids::IDS_CLOSED,
            SlotText::Observe => string_ids::IDS_OBSERVE,
        };
        append_string(h, control, id);
    }
    // LobbySelectPlayerType: the line without firing the box's change event
    h.change(ControlChange::Select(control, menu.line_of(p.r.kind)));
}

/// `LobbyFillEngineBox`: the engines past the box's lines appended.
pub(super) fn fill_engine_box<H: LobbyHost + ?Sized>(h: &mut H, seat: LobbySeat) {
    let lines = h.lines(Control::Engine(seat));
    for &choice in h.engine_choices().iter().skip(lines) {
        let text = h.engine_name(choice);
        append(h, Control::Engine(seat), &text);
    }
}

/// `LobbyShowEngine`: a row's engine.
fn show_engine<H: LobbyHost + ?Sized>(h: &mut H, seat: LobbySeat, p: &LobbyPlayer) {
    let line = players::engine_line(p.r.engine, h.engine_choices());
    fill_engine_box(h, seat);
    if h.selection(Control::Engine(seat)) != Some(line) {
        select(h, Control::Engine(seat), line);
    }
}

/// `LobbyUpdatePlayer`: one slot's row, or the part of it that shows one value, from the lobby options.
pub fn update_player<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    seat: LobbySeat,
    part: Option<SlotField>,
    sim_world: &mut ee_sim::World,
) {
    let p = lobby_player(h, seat, sim_world);
    show_player(h, s, &p, part, sim_world);
}
