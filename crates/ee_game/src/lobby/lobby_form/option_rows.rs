//! The game's options in their boxes.

use super::*;

/// The options of `source` (the lobby's, or the game type's copy) in the boxes.
pub fn show_game_options<H: LobbyHost + ?Sized>(h: &mut H, source: LobbySource, sim_world: &mut ee_sim::World) {
    let o = h.options(source, sim_world);
    if !h.on_top() {
        return;
    }
    let plan = options::show_options(&EeScreensLobbyOptionsView {
        load_type: o.load_type,
        lobby_load_type: h.options(LobbySource::Lobby, sim_world).load_type,
        server: h.is_server(),
        type_line: h.selection(Control::GameType),
        map_line: h.find_generator(source, sim_world),
        epoch_selected: h.selection(Control::EpochStart).is_some(),
    });
    if let Some(source) = plan.type_line {
        select(h, Control::GameType, source as u32);
    }
    select(h, Control::MapSize, o.map_size);
    if let Some(line) = plan.map_line {
        select(h, Control::MapType, line);
    }
    select(h, Control::Resources, o.resources);
    if plan.set_epoch_start {
        select(h, Control::EpochStart, o.epoch_start as u32);
    }
    let limits = unit_limits(h);
    select(h, Control::UnitLimit, options::unit_limit_line(o.unit_limit, &limits));
    select(h, Control::Wonders, o.wonders);
    let selectable = selectable_variants(h);
    select(h, Control::Variant, options::variant_line(&selectable, o.variant));
    select(h, Control::Difficulty, o.difficulty);
    select(h, Control::Speed, o.speed);
    let flags = [
        (Control::RecordGames, o.record_games),
        (Control::CustomCivs, o.custom_civs),
        (Control::RevealMap, o.reveal_map),
        (Control::LockTeams, o.lock_teams),
        (Control::LockSpeed, o.lock_speed),
        (Control::CheatCodes, o.cheat_codes),
    ];
    for (control, flag) in flags {
        if h.checked(control) != flag {
            h.change(ControlChange::SetChecked(control, flag));
        }
    }
    h.change(ControlChange::SetChecked(Control::Victory, true));
}
