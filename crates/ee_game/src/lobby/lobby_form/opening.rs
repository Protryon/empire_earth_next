//! The form opened, activated and drawn again.

use super::*;

/// `LobbyRefresh`: every slot and the options, then the form.
pub(super) fn refresh<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    show_players(h, s, sim_world);
    show_game_options(h, LobbySource::Lobby, sim_world);
    update_form(h, s, sim_world);
}

/// Every slot's row.
pub(super) fn show_players<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    for seat in LobbySeat::all() {
        update_player(h, s, seat, None, sim_world);
    }
}

/// `LobbyUpdateEpochEnd`: the end epoch box trimmed or refilled to the epochs from the chosen start on.
pub(super) fn update_epoch_end<H: LobbyHost + ?Sized>(h: &mut H, titles: &ee_sim::tech::tech_ids::EpochTitles) {
    let Some(start) = h.selection(Control::EpochStart) else { return };
    let epochs = titles.count;
    let first = if start == epochs as u32 { 0 } else { start as i32 }; // random: every epoch
    let limit = epochs.wrapping_sub(h.lines(Control::EpochEnd) as i32);
    for _ in limit..first {
        h.change(ControlChange::RemoveFirst(Control::EpochEnd));
    }
    for epoch in (first..limit).rev() {
        let text = h.string(titles.title_id(epoch) as u32);
        h.change(ControlChange::InsertFirst(Control::EpochEnd, &text));
    }
}

/// `LobbyUpdateForm`: the end epoch, the local slots' (and the host's option) events, the form enabled.
pub fn update_form<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    if !h.visible() {
        return;
    }
    let titles = h.epoch_titles(sim_world);
    update_epoch_end(h, &titles);
    let o = h.options(LobbySource::Lobby, sim_world);
    let mut end = o.epoch_end;
    if o.epoch_start != titles.count {
        end = end.wrapping_sub(o.epoch_start);
    }
    select(h, Control::EpochEnd, end as u32);
    for seat in LobbySeat::all() {
        if lobby_player(h, seat, sim_world).r.is_local {
            set_player_events(h, s, seat);
        }
    }
    if h.is_server() {
        set_game_option_events(h);
        set_host_events(h);
    }
}

/// `LobbySetPlayerEvents`: a slot's type, colour (both clicks: the slot's default colour), team and ready events.
fn set_player_events<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, seat: LobbySeat) {
    trigger(h, Control::PlayerType(seat), Fire::Selection, LobbyEvent::PlayerType);
    s.borrow_mut().colours[seat.index()] = h.rule(LobbyRule::DefaultColour(seat.raw().into()));
    trigger(h, Control::Colour(seat), Fire::ButtonUp, LobbyEvent::ColourUp);
    trigger(h, Control::Colour(seat), Fire::RightUp, LobbyEvent::ColourDown);
    trigger(h, Control::Team(seat), Fire::Selection, LobbyEvent::Team);
    trigger(h, Control::Ready(seat), Fire::ButtonUp, LobbyEvent::Ready);
}

/// `LobbySetHostEvents`: the type boxes of the slots but the host's, every slot's citizens box and engine box
/// (filled).
fn set_host_events<H: LobbyHost + ?Sized>(h: &mut H) {
    for seat in LobbySeat::all().filter(|&seat| seat != LobbySeat::HOST) {
        trigger(h, Control::PlayerType(seat), Fire::Selection, LobbyEvent::PlayerType);
    }
    for seat in LobbySeat::all() {
        trigger(h, Control::Citizens(seat), Fire::Selection, LobbyEvent::Citizens);
    }
    for seat in LobbySeat::all() {
        fill_engine_box(h, seat);
        trigger(h, Control::Engine(seat), Fire::Selection, LobbyEvent::Engine);
    }
}

/// `LobbySetGameOptionEvents`: the host's option boxes and check boxes.
fn set_game_option_events<H: LobbyHost + ?Sized>(h: &mut H) {
    let boxes = [
        (Control::GameType, LobbyEvent::GameType),
        (Control::MapSize, LobbyEvent::MapSize),
        (Control::MapType, LobbyEvent::MapType),
        (Control::Resources, LobbyEvent::Resources),
        (Control::EpochStart, LobbyEvent::EpochStart),
        (Control::EpochEnd, LobbyEvent::EpochEnd),
        (Control::UnitLimit, LobbyEvent::UnitLimit),
        (Control::Wonders, LobbyEvent::Wonders),
        (Control::Variant, LobbyEvent::Variant),
        (Control::Difficulty, LobbyEvent::Difficulty),
        (Control::Speed, LobbyEvent::Speed),
    ];
    for (control, event) in boxes {
        trigger(h, control, Fire::Selection, event);
    }
    let checks = [
        (Control::RecordGames, LobbyEvent::RecordGames),
        (Control::RevealMap, LobbyEvent::RevealMap),
        (Control::CustomCivs, LobbyEvent::CustomCivs),
        (Control::LockTeams, LobbyEvent::LockTeams),
        (Control::LockSpeed, LobbyEvent::LockSpeed),
        (Control::CheatCodes, LobbyEvent::CheatCodes),
        (Control::Victory, LobbyEvent::Victory),
    ];
    for (control, event) in checks {
        trigger(h, control, Fire::Checked, event);
        trigger(h, control, Fire::Unchecked, event);
    }
}

/// The names of a rule's list as a box's lines.
fn append_names<H: LobbyHost + ?Sized>(h: &mut H, control: Control, list: LobbyRule, name: fn(u32) -> LobbyRule) {
    for i in 0..h.rule(list) {
        let id = h.rule(name(i));
        append_string(h, control, id);
    }
}

/// `LobbyOpen`: the boxes filled (citizens, teams, map sizes and types, resources, epochs, unit limits, wonders,
/// variants, difficulties, speeds, game types), the type menus forgotten.
pub(super) fn lobby_open<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    for seat in LobbySeat::all() {
        for citizens in 1..=20 {
            append_number(h, Control::Citizens(seat), citizens);
        }
    }
    for seat in LobbySeat::all() {
        append(h, Control::Team(seat), b"-");
        for team in 1..=4 {
            append_number(h, Control::Team(seat), team);
        }
    }
    append_names(h, Control::MapSize, LobbyRule::MapSizes, LobbyRule::MapSizeName);
    for i in 0..h.rule(LobbyRule::Generators) {
        let text = h.generator_display(i);
        append(h, Control::MapType, &text);
    }
    append_names(h, Control::Resources, LobbyRule::ResourceLevels, LobbyRule::ResourceLevelName);
    let titles = h.epoch_titles(sim_world);
    // every epoch, then "Random Epoch"
    for epoch in 0..=titles.count {
        append_string(h, Control::EpochStart, titles.title_id(epoch) as u32);
    }
    for epoch in 0..titles.count {
        append_string(h, Control::EpochEnd, titles.title_id(epoch) as u32);
    }
    for limit in unit_limits(h) {
        append_number(h, Control::UnitLimit, limit);
    }
    append_string(h, Control::Wonders, string_ids::IDS_LOBBY_OFF);
    for wonders in 1..=h.rule(LobbyRule::WondersMaximum) {
        append_number(h, Control::Wonders, wonders);
    }
    for (i, selectable) in (0..).zip(selectable_variants(h)) {
        if selectable {
            let id = h.rule(LobbyRule::VariantName(i));
            append_string(h, Control::Variant, id);
        }
    }
    append_names(h, Control::Difficulty, LobbyRule::Difficulties, LobbyRule::DifficultyName);
    append_names(h, Control::Speed, LobbyRule::Speeds, LobbyRule::SpeedName);
    for source in [GameSource::RandomMap, GameSource::SavedGame, GameSource::Scenario] {
        let id = match source {
            GameSource::RandomMap => string_ids::IDS_GAMETYPE_RANDOM_MAP,
            GameSource::SavedGame => string_ids::IDS_SAVED_GAME,
            GameSource::Scenario => string_ids::IDS_GAMETYPE_SCENARIO,
        };
        append_string(h, Control::GameType, id);
    }
    s.borrow_mut().menus = [None; LobbySeat::COUNT];
}

/// The single-player Random Map screen opened.
pub(super) fn activate<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    lobby_open(h, s, sim_world);
    trigger(h, Control::Cancel, Fire::ButtonUp, LobbyEvent::Cancel);
    trigger(h, Control::Start, Fire::ButtonUp, LobbyEvent::Start);
}
