use super::*;
use PlayerKind::{Computer, Human, Open};

fn view() -> EeScreensLobbyOptionsView {
    EeScreensLobbyOptionsView { server: true, unit_line: 3, ..Default::default() }
}

#[test]
fn the_host_before_ready_edits_a_random_map() {
    let p = show_options(&view());
    assert!(p.editable);
    assert_eq!(p.map_rows, OptionRow::Edit);
    assert_eq!(p.unit_line, 3);
    assert_eq!(p.cheats_row, OptionRow::Edit);
    let ready = show_options(&EeScreensLobbyOptionsView { host_ready: true, ..view() });
    assert!(!ready.editable);
    assert_eq!(ready.map_rows, OptionRow::Label);
    let loaded = show_options(&EeScreensLobbyOptionsView { load_type: 2, ..view() });
    assert_eq!(loaded.map_rows, OptionRow::Hidden);
    assert!(loaded.scenario_info && !loaded.editable);
    assert_eq!((loaded.type_line, loaded.type_label), (GameSource::SavedGame, Some(GameSource::SavedGame)));
    let multiplayer = show_options(&EeScreensLobbyOptionsView { options_multiplayer: true, ..view() });
    assert_eq!(multiplayer.cheats_row, OptionRow::Keep);
}

#[test]
fn game_type_lines_and_strings() {
    use GameSource::{RandomMap, SavedGame, Scenario};
    let sources = [0, 1, 2, 3].map(GameSource::of_load_type);
    assert_eq!(sources, [Some(RandomMap), Some(Scenario), Some(SavedGame), None]);
    assert_eq!([RandomMap, SavedGame, Scenario].map(|source| source as u32), [0, 1, 2], "the box's lines");
    // a load type past them: the first line, no label
    let other = show_options(&EeScreensLobbyOptionsView { load_type: 3, ..view() });
    assert_eq!((other.type_line, other.type_label), (RandomMap, None));
    // the client never sets the box; the server only when it differs
    let v = EeScreensLobbyOptionsView { type_selected: true, ..view() };
    assert!(!show_options(&v).set_type_line);
    assert!(show_options(&EeScreensLobbyOptionsView { type_selected: false, ..view() }).set_type_line);
    assert!(!show_options(&EeScreensLobbyOptionsView { server: false, ..v }).set_type_line);
}

#[test]
fn a_unit_limit_has_the_line_of_the_last_that_is_not_above_it() {
    let limits = [50, 75, 100, 200, 400];
    assert_eq!([50, 74, 100, 399, 400, 599].map(|limit| unit_limit_line(limit, &limits)), [0, 0, 2, 3, 4, 4]);
    assert!([40, 600, 5000].iter().all(|limit| unit_limit_line(*limit, &limits) as usize >= limits.len()));
}

#[test]
fn variants_count_the_selectable_ones() {
    let s = [true, false, true, true, false];
    assert_eq!(variant_line(&s, 3), 2);
    assert_eq!(variant_line(&s, 1), 0); // not selectable
    assert_eq!(variant_line(&s, 9), 0);
    assert_eq!(variant_of_line(&s, 2), Some(3));
    assert_eq!(variant_of_line(&s, 3), None);
}

#[test]
fn epoch_start_moves_the_end_up() {
    let mut s = EeScreensLobbyOptionState { epoch_count: 15, ..Default::default() };
    s.current.epoch_start = 2;
    s.current.epoch_end = 4;
    let c = option_change(LobbyOption::EpochStart, 6, &s, &[]);
    assert!(c.update_epoch_end);
    assert_eq!(c.messages.len(), 2);
    assert_eq!(c.messages[1], EeScreensLobbyMessage { option: LobbyOption::EpochEnd, value: 6 });
    // random (the epoch count) counts from the first epoch: the end stays
    assert_eq!(option_change(LobbyOption::EpochStart, 15, &s, &[]).messages.len(), 1);
    // the end box counts from the start
    let e = option_change(LobbyOption::EpochEnd, 3, &s, &[]);
    assert_eq!(e.messages[0].value, 5);
    assert_eq!(option_change(LobbyOption::EpochEnd, 2, &s, &[]).messages.len(), 0);
}

#[test]
fn unit_limit_and_flags() {
    let mut s = EeScreensLobbyOptionState { unit_limits: (100..=400).step_by(50).collect(), ..Default::default() };
    s.current.unit_limit = 300;
    assert_eq!(option_change(LobbyOption::UnitLimit, 4, &s, &[]).messages.len(), 0);
    assert_eq!(option_change(LobbyOption::UnitLimit, 5, &s, &[]).messages[0].value, 350);
    let c = option_change(LobbyOption::RevealMap, 1, &s, &[]);
    assert_eq!(c.messages[0], EeScreensLobbyMessage { option: LobbyOption::RevealMap, value: 1 });
    assert!(option_change(LobbyOption::Difficulty, 2, &s, &[]).set_difficulty);
    assert_eq!(option_change(LobbyOption::MapType, 2, &s, &[]).messages.len(), 0);
}

fn slot(kind: PlayerKind, color: u32, team: u32) -> EeScreensLobbyStartSlot {
    EeScreensLobbyStartSlot { kind, color, team, ready: true }
}

#[test]
fn start_needs_two_players_and_a_human() {
    let mut s = [slot(Open, 0, 0); 16];
    s[0] = slot(Human, 0, 0);
    let r = start_check(0, true, false, &s);
    assert_eq!((r.result, &r.problems[..]), (false, &[StartProblem::OnePlayer][..]));
    s[1] = slot(Computer, 1, 0);
    assert!(start_check(0, true, false, &s).result);
    s[0] = slot(Computer, 0, 0);
    assert_eq!(start_check(0, true, true, &s).problems, [StartProblem::NeedHuman]);
}

#[test]
fn start_colours_teams_and_ready() {
    let mut s = [slot(Open, 0, 0); 16];
    s[0] = slot(Human, 2, 1);
    s[1] = slot(Human, 2, 1);
    s[2] = slot(Human, 2, 1);
    let r = start_check(0, true, false, &s);
    assert_eq!(r.problems, [StartProblem::SameColour; 2]); // one message per clash; the team check needs a passing result
    s[1].color = 3;
    s[2].color = 4;
    assert_eq!(start_check(0, true, false, &s).problems, [StartProblem::SameTeam]);
    s[2].team = 0;
    assert!(start_check(0, true, false, &s).result);
    s[2].ready = false;
    assert_eq!(start_check(0, true, true, &s).problems, [StartProblem::NotReady]);
    s[2].ready = true;
    assert!(start_check(0, true, true, &s).result);
    // a loaded game that failed has shown its own messages
    let l = start_check(2, false, false, &s);
    assert!(!l.result && l.problems.is_empty());
}
