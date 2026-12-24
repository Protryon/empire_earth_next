//! The form opened, activated and drawn again.

use super::*;

/// `LobbyRefresh`: every slot and the options, then the form.
pub(super) fn refresh<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    let host = lobby_player(h, 0, sim_world);
    for i in 0..16 {
        let p = lobby_player(h, i, sim_world);
        show_player(h, s, &p, &host, None, sim_world);
    }
    show_game_options(h, LobbySource::Lobby, &host, sim_world);
    update_form(h, s, sim_world);
}

/// `LobbyUpdateEpochEnd`: the end epoch box trimmed or refilled to the epochs from the chosen start on.
pub(super) fn update_epoch_end<H: LobbyHost + ?Sized>(
    h: &mut H,
    titles: &ee_sim::tech::tech_ids::EpochTitles,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    let (ok, selection) = h.selection(F, LE_EPOCH_START);
    if !ok {
        return;
    }
    let epochs = titles.count;
    let first = if selection == epochs as u32 { 0 } else { selection as i32 }; // random: every epoch
    let limit = epochs.wrapping_sub(h.call(F, LobbyCall::ComboLines(LE_EPOCH_END), sim_world) as i32);
    if first > limit {
        for _ in limit..first {
            h.call(F, LobbyCall::RemoveFirstLine(LE_EPOCH_END), sim_world);
        }
    } else if first < limit {
        let mut i = limit - 1;
        while i >= first {
            let text = h.string(titles.title_id(i) as u32);
            h.put_text(F, TextTarget::Insert { control: LE_EPOCH_END, line: 0 }, &text, sim_world);
            i -= 1;
        }
    }
}

/// `LobbyUpdateForm`: the end epoch, the local slots' (and the host's option) events, the form enabled.
pub fn update_form<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    if h.call(F, LobbyCall::FormVisible(F), sim_world) == 0 {
        return;
    }
    let titles = h.epoch_titles(sim_world);
    update_epoch_end(h, &titles, sim_world);
    let o = h.options(LobbySource::Lobby, sim_world);
    let mut end = o.epoch_end;
    if o.epoch_start != titles.count {
        end = end.wrapping_sub(o.epoch_start);
    }
    select(h, F, LE_EPOCH_END, end as u32, sim_world);
    for i in 0..16 {
        if lobby_player(h, i, sim_world).r.is_local {
            set_player_events(h, s, i as u32, sim_world);
        }
    }
    if is_server(h, sim_world) {
        set_game_option_events(h, sim_world);
        set_host_events(h, sim_world);
    }
}

/// `LobbySetPlayerEvents`: a slot's type, colour (both clicks: the slot's default colour), team and ready events.
fn set_player_events<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    slot: u32,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    trigger(h, F, slot + LE_TYPE, Fire::Selection, LobbyEvent::PlayerType, sim_world);
    let colour = rule(h, LobbyRule::DefaultColour(slot), sim_world);
    s.borrow_mut().colours[slot as usize] = colour as u32;
    trigger(h, F, slot + LE_COLOUR, Fire::ButtonUp, LobbyEvent::ColourUp, sim_world);
    trigger(h, F, slot + LE_COLOUR, Fire::RightUp, LobbyEvent::ColourDown, sim_world);
    trigger(h, F, slot + LE_TEAM, Fire::Selection, LobbyEvent::Team, sim_world);
    trigger(h, F, slot + LE_READY, Fire::ButtonUp, LobbyEvent::Ready, sim_world);
}

/// `LobbySetHostEvents`: the type boxes of slots 1 to 15, every slot's citizens box and engine box (filled).
fn set_host_events<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    for i in 31..46 {
        trigger(h, F, i, Fire::Selection, LobbyEvent::PlayerType, sim_world);
    }
    for i in LE_CITIZENS..LE_CITIZENS + 16 {
        trigger(h, F, i, Fire::Selection, LobbyEvent::Citizens, sim_world);
    }
    for i in LE_ENGINE..LE_ENGINE + 16 {
        fill_engine_box(h, i, sim_world);
        trigger(h, F, i, Fire::Selection, LobbyEvent::Engine, sim_world);
    }
}

/// `LobbySetGameOptionEvents`: the host's option boxes and check boxes.
fn set_game_option_events<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    let boxes = [
        (LE_GAME_TYPE, LobbyEvent::GameType),
        (LE_MAP_SIZE, LobbyEvent::MapSize),
        (LE_MAP_TYPE, LobbyEvent::MapType),
        (LE_RESOURCES, LobbyEvent::Resources),
        (LE_EPOCH_START, LobbyEvent::EpochStart),
        (LE_EPOCH_END, LobbyEvent::EpochEnd),
        (LE_UNIT_LIMIT, LobbyEvent::UnitLimit),
        (LE_WONDERS, LobbyEvent::Wonders),
        (LE_VARIANT, LobbyEvent::Variant),
        (LE_DIFFICULTY, LobbyEvent::Difficulty),
        (LE_SPEED, LobbyEvent::Speed),
    ];
    for (control, event) in boxes {
        trigger(h, F, control, Fire::Selection, event, sim_world);
    }
    let checks = [
        (LE_CHECK_RECORD, LobbyEvent::RecordGames),
        (LE_CHECK_REVEAL, LobbyEvent::RevealMap),
        (LE_CHECK_CUSTOM, LobbyEvent::CustomCivs),
        (LE_CHECK_LOCK_TEAMS, LobbyEvent::LockTeams),
        (LE_CHECK_LOCK_SPEED, LobbyEvent::LockSpeed),
        (LE_CHECK_CHEATS, LobbyEvent::CheatCodes),
        (LE_CHECK_VICTORY, LobbyEvent::Victory),
    ];
    for (control, event) in checks {
        trigger(h, F, control, Fire::Checked, event, sim_world);
        trigger(h, F, control, Fire::Unchecked, event, sim_world);
    }
}

/// `LobbyOpen`: the boxes filled (citizens, teams, map sizes and types, resources, epochs, unit limits, wonders,
/// variants, difficulties, speeds, game types), the type menus forgotten, the engine column's header.
pub(super) fn lobby_open<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_EVENT;
    for i in LE_CITIZENS..LE_CITIZENS + 16 {
        for j in 1..=20 {
            append(h, F, i, &number(j), sim_world);
        }
    }
    for i in LE_TEAM..LE_TEAM + 16 {
        append(h, F, i, b"-", sim_world);
        for j in 1..=4 {
            append(h, F, i, &number(j), sim_world);
        }
    }
    let sizes = rule(h, LobbyRule::MapSizes, sim_world);
    for k in 0..sizes {
        let id = rule(h, LobbyRule::MapSizeName(k), sim_world);
        let text = h.string(id);
        append(h, F, LE_MAP_SIZE, &text, sim_world);
    }
    let generators = rule(h, LobbyRule::Generators, sim_world);
    for j in 0..generators {
        let text = h.text(F, LobbyText::GeneratorDisplay(j), sim_world);
        append(h, F, LE_MAP_TYPE, &text, sim_world);
    }
    let levels = rule(h, LobbyRule::ResourceLevels, sim_world);
    for j in 0..levels {
        let id = rule(h, LobbyRule::ResourceLevelName(j), sim_world);
        let text = h.string(id);
        append(h, F, LE_RESOURCES, &text, sim_world);
    }
    let titles = h.epoch_titles(sim_world);
    let epochs = titles.count;
    for j in 0..=epochs {
        let text = h.string(titles.title_id(j) as u32); // every epoch, then "Random Epoch"
        append(h, F, LE_EPOCH_START, &text, sim_world);
    }
    for j in 0..epochs {
        let text = h.string(titles.title_id(j) as u32);
        append(h, F, LE_EPOCH_END, &text, sim_world);
    }
    for limit in unit_limits(h, sim_world) {
        append(h, F, LE_UNIT_LIMIT, &number(limit.into()), sim_world);
    }
    let text = h.string(LE_IDS_OFF);
    append(h, F, LE_WONDERS, &text, sim_world);
    let wonders = rule(h, LobbyRule::WondersMaximum, sim_world);
    for j in 1..=wonders {
        append(h, F, LE_WONDERS, &number(j as i64), sim_world);
    }
    let variants = rule(h, LobbyRule::Variants, sim_world);
    for j in 0..variants {
        if rule(h, LobbyRule::VariantSelectable(j), sim_world) != 0 {
            let id = rule(h, LobbyRule::VariantName(j), sim_world);
            let text = h.string(id);
            append(h, F, LE_VARIANT, &text, sim_world);
        }
    }
    let n = rule(h, LobbyRule::Difficulties, sim_world);
    for k in 0..n {
        let id = rule(h, LobbyRule::DifficultyName(k), sim_world);
        let text = h.string(id);
        append(h, F, LE_DIFFICULTY, &text, sim_world);
    }
    let n = rule(h, LobbyRule::Speeds, sim_world);
    for k in 0..n {
        let id = rule(h, LobbyRule::SpeedName(k), sim_world);
        let text = h.string(id);
        append(h, F, LE_SPEED, &text, sim_world);
    }
    for id in LE_IDS_GAME_TYPES {
        let text = h.string(id);
        append(h, F, LE_GAME_TYPE, &text, sim_world);
    }
    s.borrow_mut().menus = [None; 16];
    for i in 0..16 {
        show(h, F, LE_ENGINE + i, false, sim_world);
        show(h, F, LE_ENGINE_LABEL + i, false, sim_world);
    }
}

/// The single-player Random Map screen opened.
pub(super) fn activate<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_EVENT;
    lobby_open(h, s, sim_world);
    trigger(h, F, LE_CANCEL, Fire::ButtonUp, LobbyEvent::Cancel, sim_world);
    trigger(h, F, LE_START, Fire::ButtonUp, LobbyEvent::Start, sim_world);
    show(h, F, LE_START, true, sim_world);
}
