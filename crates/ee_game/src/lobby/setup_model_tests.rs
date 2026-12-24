//! The setup's model: its controls answer the lobby's changes as the toolkit's did.

use super::*;
use crate::lobby::setup::{Choice, Flag, Seat};

fn seat(index: usize) -> LobbySeat {
    LobbySeat::from_index(index).unwrap()
}

#[test]
fn combo_boxes_keep_lines_and_selection_as_the_toolkit() {
    let team = Control::Team(seat(0));
    let mut m = LobbyControls::default();
    for line in [&b"-"[..], b"1", b"2"] {
        m.change(ControlChange::Append(team, line));
    }
    assert_eq!(m.control(team).current(), None);
    // a line out of range: nothing; in range: selected, the event fired (changed or not)
    m.change(ControlChange::SetTrigger(team, Fire::Selection, Some(LobbyEvent::Team)));
    m.change(ControlChange::Pick(team, 7));
    assert!(m.fired.is_empty());
    m.change(ControlChange::Pick(team, 2));
    m.change(ControlChange::Pick(team, 2));
    assert_eq!(m.control(team).current(), Some(2));
    assert_eq!(m.fired.drain(..).collect::<Vec<_>>(), [(LobbyEvent::Team, Some(seat(0))); 2]);
    // the select: no event
    m.change(ControlChange::Select(team, 1));
    assert_eq!((m.control(team).current(), m.fired.len()), (Some(1), 0));
    // an insert before the selection keeps it on its line; a removal too; clearing loses it
    m.change(ControlChange::InsertFirst(team, b"x"));
    assert_eq!(m.control(team).current(), Some(2));
    m.change(ControlChange::RemoveFirst(team));
    assert_eq!((m.control(team).current(), m.control(team).lines.len()), (Some(1), 3));
    m.change(ControlChange::Clear(team));
    assert_eq!((m.control(team).current(), m.control(team).lines.len()), (None, 0));
}

#[test]
fn checks_and_clicks_fire_their_events() {
    let mut m = LobbyControls::default();
    m.change(ControlChange::SetTrigger(Control::CustomCivs, Fire::Checked, Some(LobbyEvent::CustomCivs)));
    m.change(ControlChange::SetTrigger(Control::CustomCivs, Fire::Unchecked, Some(LobbyEvent::CustomCivs)));
    assert!(m.has_trigger(Control::CustomCivs, Fire::Checked));
    assert!(!m.has_trigger(Control::CustomCivs, Fire::ButtonUp));
    m.change(ControlChange::SetChecked(Control::CustomCivs, true));
    assert!(m.control(Control::CustomCivs).checked && m.fired.is_empty());
    // a person's click: changed, fired; the same value again: nothing
    m.check(Control::CustomCivs, false);
    m.check(Control::CustomCivs, false);
    assert_eq!(m.fired.drain(..).collect::<Vec<_>>(), [(LobbyEvent::CustomCivs, None)]);
    // a click fires the button's event
    m.change(ControlChange::SetTrigger(Control::Start, Fire::ButtonUp, Some(LobbyEvent::Start)));
    m.click(Control::Start);
    assert_eq!(m.fired.pop_front(), Some((LobbyEvent::Start, None)));
    // an event taken away: none
    m.change(ControlChange::SetTrigger(Control::Start, Fire::ButtonUp, None));
    m.click(Control::Start);
    assert!(m.fired.is_empty() && !m.has_trigger(Control::Start, Fire::ButtonUp));
}

#[test]
fn the_fixture_sees_combo_boxes_and_the_option_checks_by_their_numbers() {
    let mut m = LobbyControls::default();
    m.change(ControlChange::Append(Control::Engine(seat(1)), b"Classic"));
    m.change(ControlChange::SetTrigger(Control::MapSize, Fire::Selection, Some(LobbyEvent::MapSize)));
    m.change(ControlChange::Append(Control::PlayerType(seat(0)), b"Open"));
    m.pick(Control::PlayerType(seat(0)), 0);
    m.change(ControlChange::SetChecked(Control::RevealMap, true));
    let (combos, checks) = m.fixture_view();
    assert_eq!(
        combos,
        [(30, Some(0), vec![b"Open".to_vec()]), (177, None, vec![]), (276, None, vec![b"Classic".to_vec()])]
    );
    assert_eq!(checks, [214, 215, 216, 217, 218, 219, 220].map(|number| (number, number == 215)));
    // a new opening starts from the table, the open event kept
    m.open_event = Some(LobbyEvent::ActivateSingle);
    m.reset();
    assert_eq!((m.controls.len(), m.open_event), (0, Some(LobbyEvent::ActivateSingle)));
}

#[test]
fn setup_commands_update_the_model_once_and_reject_stale_lines() {
    let mut model = LobbyControls::default();
    let choice = Choice::Team(Seat::new(1).unwrap());
    let control = Control::Team(seat(1));
    model.control(control).append(b"-");
    model.control(control).append(b"1");
    model.control(control).triggers.insert(Fire::Selection, Some(LobbyEvent::Team));
    model.control(Control::RevealMap).triggers.insert(Fire::Checked, Some(LobbyEvent::RevealMap));
    assert!(model.accept(Command::Select { choice, line: 1 }));
    assert!(!model.accept(Command::Select { choice, line: 2 }));
    assert_eq!(model.control(control).current(), Some(1));
    assert!(model.accept(Command::Set { flag: Flag::RevealMap, checked: true }));
    assert!(model.control(Control::RevealMap).checked);
    assert!(model.fired.is_empty());
}
