//! A player's row: the type, name, team, colour and AI, and which of them this player may change.

use super::*;

// ---- the rows

/// `LobbyShowPlayer`: a slot's row, or the part of it that shows one value (the kind: the type box, the name and the
/// engine; the ping has no control).
pub fn show_player<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    p: &LobbyPlayer,
    host: &LobbyPlayer,
    part: Option<SlotField>,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    if h.call(F, LobbyCall::FormVisible(F), sim_world) == 0 {
        return;
    }
    let c = context_view(h, host, sim_world);
    let plan = players::player_plan(&slot_view(p), &c);
    let slot = p.r.slot;
    let shows = |field: SlotField| part.is_none_or(|part| part == field);
    if shows(SlotField::Kind) {
        if is_server(h, sim_world) {
            show_row(h, s, true, p, host, sim_world);
        } else {
            show_row(h, s, false, p, host, sim_world);
        }
        show_name(h, p, host, sim_world);
    }
    if shows(SlotField::Ready) {
        show_either(h, slot.wrapping_add(LE_READY), slot.wrapping_add(LE_READY_BITMAP), plan.ready, sim_world);
        h.call(F, LobbyCall::SetCheckbox { control: slot.wrapping_add(LE_READY), checked: p.r.is_ready }, sim_world);
    }
    if shows(SlotField::Colour) {
        show_either(h, slot.wrapping_add(LE_COLOUR), slot.wrapping_add(LE_COLOUR_LABEL), plan.colour, sim_world);
        if h.call(F, LobbyCall::HasTrigger { control: slot.wrapping_add(LE_COLOUR), trigger: Fire::RightUp }, sim_world)
            != 0
        {
            if let Some(c) = s.borrow_mut().colours.get_mut(slot as usize) {
                *c = p.r.color;
            }
        }
    }
    if shows(SlotField::Team) {
        show_either(h, slot.wrapping_add(LE_TEAM), slot.wrapping_add(LE_TEAM_LABEL), plan.team, sim_world);
        let text = if p.r.team == 0 { b"-".to_vec() } else { number_u(p.r.team) };
        let team = lobby_player(h, p.r.slot, sim_world).r.team;
        let (ok, selection) = h.selection(F, slot.wrapping_add(LE_TEAM));
        if !ok || selection != team {
            select(h, F, slot.wrapping_add(LE_TEAM), team, sim_world);
        }
        label(h, F, slot.wrapping_add(LE_TEAM_LABEL), &text, sim_world);
    }
    if shows(SlotField::Citizens) {
        show_either(h, slot.wrapping_add(LE_CITIZENS), slot.wrapping_add(LE_CITIZENS_LABEL), plan.citizens, sim_world);
        select(h, F, slot.wrapping_add(LE_CITIZENS), p.r.citizens.wrapping_sub(1), sim_world);
        label(h, F, slot.wrapping_add(LE_CITIZENS_LABEL), &number_u(p.r.citizens), sim_world);
    }
    if shows(SlotField::Engine) || part == Some(SlotField::Kind) {
        show_engine(h, p, host, sim_world);
    }
}

/// `LobbyShowHostRow` (`host_view`) or `LobbyShowClientRow`: the type box (refilled when its menu changes), the name
/// label's text, which controls are editable.
fn show_row<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    host_view: bool,
    p: &LobbyPlayer,
    host: &LobbyPlayer,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    let c = context_view(h, host, sim_world);
    let v = slot_view(p);
    let row = if host_view { players::host_row(&v, &c) } else { players::client_row(&v, &c) };
    let slot = p.r.slot as usize;
    let menu = s.borrow_mut().menus[slot];
    if menu != Some(row.menu) {
        fill_player_types(h, row.menu, p, (slot as u32).wrapping_add(LE_TYPE), sim_world);
        s.borrow_mut().menus[slot] = Some(row.menu);
    }
    let name = (slot as u32).wrapping_add(LE_NAME);
    let text = slot_text(h, row.text, p);
    label(h, F, name, &text, sim_world);
    show_row_controls(h, p.r.slot as u32, row.controls, sim_world);
}

fn slot_text<H: LobbyHost + ?Sized>(h: &mut H, text: SlotText, p: &LobbyPlayer) -> Vec<u8> {
    let id = match text {
        SlotText::Name => return p.name.clone(),
        SlotText::Open => LE_IDS_OPEN,
        SlotText::Computer => LE_IDS_COMPUTER,
        SlotText::Closed => LE_IDS_CLOSED,
        SlotText::Observe => LE_IDS_OBSERVE,
    };
    h.string(id)
}

/// `LobbyFillPlayerTypes`: the type box's lines of a menu, then the slot's type selected.
fn fill_player_types<H: LobbyHost + ?Sized>(
    h: &mut H,
    menu: TypeMenu,
    p: &LobbyPlayer,
    control: u32,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    h.call(F, LobbyCall::ComboClear(control), sim_world);
    for &(line, _) in menu.lines() {
        let text = slot_text(h, line, p);
        append(h, F, control, &text, sim_world);
    }
    // LobbySelectPlayerType: the line without firing the box's change event
    h.call(F, LobbyCall::TypeSelect { control, line: menu.line_of(p.r.kind) }, sim_world);
}

/// `LobbyShowRowControls`: the ready, team, colour and bonus pairs (label, control); an editable team box gets its
/// change event.
fn show_row_controls<H: LobbyHost + ?Sized>(
    h: &mut H,
    slot: u32,
    controls: [RowControl; 4],
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    let pairs = [
        (LE_READY_BITMAP, LE_READY),
        (LE_TEAM_LABEL, LE_TEAM),
        (LE_COLOUR_LABEL, LE_COLOUR),
        (LE_CITIZENS_LABEL, LE_CITIZENS),
    ];
    for (k, (first, second)) in pairs.into_iter().enumerate() {
        show(h, F, slot.wrapping_add(first), controls[k] == RowControl::Label, sim_world);
        show(h, F, slot.wrapping_add(second), controls[k] == RowControl::Edit, sim_world);
        if k == 1 {
            let event = if controls[1] == RowControl::Edit { Some(LobbyEvent::Team) } else { None };
            trigger(h, F, slot.wrapping_add(LE_TEAM), Fire::Selection, event, sim_world);
        }
    }
}

/// `LobbyShowName`: select the type box or the name label.
fn show_name<H: LobbyHost + ?Sized>(h: &mut H, p: &LobbyPlayer, host: &LobbyPlayer, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    let c = context_view(h, host, sim_world);
    let plan = players::name_plan(&slot_view(p), &c);
    let slot = p.r.slot as u32;
    show(h, F, slot.wrapping_add(LE_TYPE), plan.box_shown, sim_world);
    show(h, F, slot.wrapping_add(LE_NAME), plan.label_shown, sim_world);
}

/// `LobbyFillEngineBox`: the engines past the box's lines appended.
pub(super) fn fill_engine_box<H: LobbyHost + ?Sized>(h: &mut H, control: u32, sim_world: &mut ee_sim::World) {
    let lines = h.call(LE_FORM_LOBBY, LobbyCall::ComboLines(control), sim_world);
    for &choice in h.engine_choices().iter().skip(lines as usize) {
        let text = h.text(LE_FORM_LOBBY, LobbyText::Engine(choice), sim_world);
        append(h, LE_FORM_LOBBY, control, &text, sim_world);
    }
}

/// `LobbyShowEngine`: a computer row's engine, the host's box or the label.
fn show_engine<H: LobbyHost + ?Sized>(h: &mut H, p: &LobbyPlayer, host: &LobbyPlayer, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    if p.r.slot >= 16 {
        return;
    }
    let slot = p.r.slot as u32;
    let choices = h.engine_choices();
    let line = players::engine_line(p.r.engine, choices);
    fill_engine_box(h, slot + LE_ENGINE, sim_world);
    let c = context_view(h, host, sim_world);
    let plan = players::player_plan(&slot_view(p), &c);
    show_either(h, slot + LE_ENGINE, slot + LE_ENGINE_LABEL, plan.engine, sim_world);
    let (ok, selection) = h.selection(F, slot + LE_ENGINE);
    if !ok || selection != line {
        select(h, F, slot + LE_ENGINE, line, sim_world);
    }
    let text = h.text(F, LobbyText::Engine(choices[line as usize]), sim_world);
    label(h, F, slot + LE_ENGINE_LABEL, &text, sim_world);
}

/// `LobbyUpdatePlayer`: one slot's row, or the part of it that shows one value, from the lobby options.
pub fn update_player<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    slot: i32,
    part: Option<SlotField>,
    sim_world: &mut ee_sim::World,
) {
    let p = lobby_player(h, slot as u32, sim_world);
    let host = lobby_player(h, 0, sim_world);
    show_player(h, s, &p, &host, part, sim_world);
}
