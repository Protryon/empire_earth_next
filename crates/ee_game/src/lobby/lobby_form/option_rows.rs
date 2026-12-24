//! The game's options as the form shows them.

use super::*;

// ---- the game options

/// A box shown and its label hidden, or the other way round.
fn show_option_row<H: LobbyHost + ?Sized>(
    h: &mut H,
    edit: bool,
    control: u32,
    text: u32,
    sim_world: &mut ee_sim::World,
) {
    show_either(h, control, text, if edit { Shown::EDIT } else { Shown::LABEL }, sim_world);
}

/// A map row (the leading label too) hidden, editable or a label.
fn show_map_row<H: LobbyHost + ?Sized>(
    h: &mut H,
    row: OptionRow,
    label0: u32,
    control: u32,
    text: u32,
    sim_world: &mut ee_sim::World,
) {
    let hidden = row == OptionRow::Hidden;
    show(h, LE_FORM_LOBBY, label0, !hidden, sim_world);
    if hidden {
        show_either(h, control, text, Shown::NEITHER, sim_world);
    } else {
        show_option_row(h, row == OptionRow::Edit, control, text, sim_world);
    }
}

/// `LobbyShowGameOptions`: the options of `source` (the lobby's, or the game type's copy) as editable boxes for the
/// host before ready (random maps only) or labels; record games and victory stay hidden.
pub fn show_game_options<H: LobbyHost + ?Sized>(
    h: &mut H,
    source: LobbySource,
    host: &LobbyPlayer,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    let o = &h.options(source, sim_world);
    let g = h.options(LobbySource::Lobby, sim_world);
    let ready = host.r.is_ready;
    let server = is_server(h, sim_world);
    if h.call(F, LobbyCall::CurrentFormIs(F), sim_world) == 0 {
        return;
    }
    const FLAGS: [(u32, u32, u32); OPTION_FLAGS] = [
        (LE_CHECK_RECORD, LE_BITMAP_RECORD, LE_LABEL_RECORD),
        (LE_CHECK_CUSTOM, LE_BITMAP_CUSTOM, LE_LABEL_CUSTOM),
        (LE_CHECK_REVEAL, LE_BITMAP_REVEAL, LE_LABEL_REVEAL),
        (LE_CHECK_LOCK_TEAMS, LE_BITMAP_LOCK_TEAMS, LE_LABEL_LOCK_TEAMS),
        (LE_CHECK_LOCK_SPEED, LE_BITMAP_LOCK_SPEED, LE_LABEL_LOCK_SPEED),
        (LE_CHECK_CHEATS, LE_BITMAP_CHEATS, LE_LABEL_CHEATS),
    ];
    let flags = [o.record_games, o.custom_civs, o.reveal_map, o.lock_teams, o.lock_speed, o.cheat_codes];
    let (type_selected, type_selection) = h.selection(F, LE_GAME_TYPE);
    let found = h.call(F, LobbyCall::FindGenerator(source), sim_world);
    let (epoch_selected, _) = h.selection(F, LE_EPOCH_START);
    let mut v = EeScreensLobbyOptionsView {
        load_type: o.load_type,
        lobby_load_type: g.load_type,
        server,
        host_ready: ready,
        lobby_multiplayer: g.multiplayer,
        options_multiplayer: o.multiplayer,
        type_selected,
        type_selection: type_selection as u32,
        map_found: found & 0x8000_0000 == 0,
        map_line: (found & 0x7fff_ffff) as u32,
        epoch_selected,
        unit_line: options::unit_limit_line(o.unit_limit, &unit_limits(h, sim_world)),
        wonders: o.wonders,
        flags,
        checked: [false; OPTION_FLAGS],
    };
    for (i, f) in FLAGS.iter().enumerate() {
        v.checked[i] = h.call(F, LobbyCall::Checkbox(f.0), sim_world) != 0;
    }
    let plan = options::show_options(&v);
    if plan.set_type_line {
        select(h, F, LE_GAME_TYPE, plan.type_line as u32, sim_world);
    }
    let text = plan.type_label.map_or_else(Vec::new, |source| h.string(LE_IDS_GAME_TYPES[source as usize]));
    label(h, F, LE_GAME_TYPE_LABEL, &text, sim_world);
    show_option_row(h, plan.type_editable, LE_GAME_TYPE, LE_GAME_TYPE_LABEL, sim_world);
    select(h, F, LE_MAP_SIZE, o.map_size as u32, sim_world);
    let (_, size) = h.selection(F, LE_MAP_SIZE);
    let sizes = rule(h, LobbyRule::MapSizes, sim_world);
    let id = rule(h, LobbyRule::MapSizeName(if size < sizes { size } else { 0 }), sim_world);
    let text = h.string(id);
    label(h, F, LE_MAP_SIZE_LABEL, &text, sim_world);
    show_map_row(h, plan.map_rows, LE_MAP_SIZE_LABEL0, LE_MAP_SIZE, LE_MAP_SIZE_LABEL, sim_world);
    if plan.set_map_line {
        select(h, F, LE_MAP_TYPE, plan.map_line as u32, sim_world);
    }
    let text = h.text(F, LobbyText::MapDisplay(source), sim_world);
    label(h, F, LE_MAP_TYPE_LABEL, &text, sim_world);
    show_map_row(h, plan.map_rows, LE_MAP_TYPE_LABEL0, LE_MAP_TYPE, LE_MAP_TYPE_LABEL, sim_world);
    if plan.scenario_info {
        let text = h.text(F, LobbyText::MapType, sim_world);
        label(h, F, LE_SCENARIO_INFO, &text, sim_world);
    }
    show(h, F, LE_SCENARIO_INFO, plan.scenario_info, sim_world);
    show(h, F, LE_SCENARIO_INFO_LABEL, plan.scenario_info, sim_world);
    let edit = plan.editable;
    select(h, F, LE_RESOURCES, o.resources as u32, sim_world);
    let id = rule(h, LobbyRule::ResourceLevelName(o.resources as u32), sim_world);
    let text = h.string(id);
    label(h, F, LE_RESOURCES_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_RESOURCES, LE_RESOURCES_LABEL, sim_world);
    let titles = h.epoch_titles(sim_world);
    let text = h.string(titles.title_id(o.epoch_start) as u32);
    label(h, F, LE_EPOCH_START_LABEL, &text, sim_world);
    if plan.set_epoch_start {
        select(h, F, LE_EPOCH_START, o.epoch_start as u32, sim_world);
    }
    show_option_row(h, edit, LE_EPOCH_START, LE_EPOCH_START_LABEL, sim_world);
    let text = h.string(titles.title_id(o.epoch_end) as u32);
    label(h, F, LE_EPOCH_END_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_EPOCH_END, LE_EPOCH_END_LABEL, sim_world);
    select(h, F, LE_UNIT_LIMIT, plan.unit_line as u32, sim_world);
    label(h, F, LE_UNIT_LIMIT_LABEL, &number_u(o.unit_limit), sim_world);
    show_option_row(h, edit, LE_UNIT_LIMIT, LE_UNIT_LIMIT_LABEL, sim_world);
    select(h, F, LE_WONDERS, o.wonders as u32, sim_world);
    let text = if plan.wonders_number { number_u(o.wonders) } else { h.string(LE_IDS_OFF) };
    label(h, F, LE_WONDERS_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_WONDERS, LE_WONDERS_LABEL, sim_world);
    let selectable = selectable_variants(h, sim_world);
    select(h, F, LE_VARIANT, options::variant_line(&selectable, o.variant) as u32, sim_world);
    let id = rule(h, LobbyRule::VariantName(o.variant as u32), sim_world);
    let text = h.string(id);
    label(h, F, LE_VARIANT_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_VARIANT, LE_VARIANT_LABEL, sim_world);
    select(h, F, LE_DIFFICULTY, o.difficulty as u32, sim_world);
    let n = rule(h, LobbyRule::Difficulties, sim_world);
    let id =
        rule(h, LobbyRule::DifficultyName(if (o.difficulty as u32) < n { o.difficulty as u32 } else { 0 }), sim_world);
    let text = h.string(id);
    label(h, F, LE_DIFFICULTY_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_DIFFICULTY, LE_DIFFICULTY_LABEL, sim_world);
    select(h, F, LE_SPEED, o.speed as u32, sim_world);
    let n = rule(h, LobbyRule::Speeds, sim_world);
    let id = rule(h, LobbyRule::SpeedName(if (o.speed as u32) < n { o.speed as u32 } else { 0 }), sim_world);
    let text = h.string(id);
    label(h, F, LE_SPEED_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_SPEED, LE_SPEED_LABEL, sim_world);
    // the check boxes: the box set when it differs, the label text; record games stay hidden, the cheat
    // codes row follows the plan (a multiplayer game keeps it as it is)
    for (i, f) in FLAGS.iter().enumerate() {
        if plan.set_checked[i] {
            h.call(F, LobbyCall::SetCheckbox { control: f.0, checked: flags[i] }, sim_world);
        }
        let text = h.text_checked(F, LobbyText::CheckLabel(f.0), sim_world).unwrap_or_default();
        label(h, F, f.2, &text, sim_world);
        let row = if i == 0 {
            OptionRow::Hidden
        } else if i == OPTION_FLAGS - 1 {
            plan.cheats_row
        } else if edit {
            OptionRow::Edit
        } else {
            OptionRow::Label
        };
        let (shown, labelled) = match row {
            OptionRow::Hidden => (false, false),
            OptionRow::Edit => (true, false),
            OptionRow::Label => (false, true),
            OptionRow::Keep => continue,
        };
        show(h, F, f.0, shown, sim_world);
        show(h, F, f.1, labelled, sim_world);
        show(h, F, f.2, labelled, sim_world);
    }
    h.call(F, LobbyCall::SetCheckbox { control: LE_CHECK_VICTORY, checked: true }, sim_world);
    show(h, F, LE_CHECK_VICTORY, false, sim_world);
    show(h, F, LE_BITMAP_VICTORY, false, sim_world);
    show(h, F, LE_LABEL_VICTORY, false, sim_world);
}

/// `LobbyUpdateGameOptions`: the options shown from the lobby options.
pub fn update_game_options<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let host = lobby_player(h, 0, sim_world);
    show_game_options(h, LobbySource::Lobby, &host, sim_world);
}
