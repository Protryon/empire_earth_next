use super::*;
use ee_sim::ai::seat::ComputerEngine;
use PlayerKind::{Closed, Computer, Human, Observer, Open};

fn slot(kind: PlayerKind, n: u32, local: bool) -> EeScreensLobbyPlayerRecord {
    EeScreensLobbyPlayerRecord { kind, slot: n, is_local: local, ..Default::default() }
}

#[test]
fn every_selected_line_exists_and_open_and_computer_map_back() {
    use TypeMenu::{Free, Own, ScenarioFree, ScenarioTaken, Taken};
    for menu in [Free, Taken, Own, ScenarioFree, ScenarioTaken] {
        let lines = menu.lines();
        for kind in [Human, Computer, Observer, Open, Closed] {
            let line = menu.line_of(kind);
            assert!((line as usize) < lines.len(), "menu {menu:?} kind {kind:?}");
        }
        // an open or a computer line is that type again
        for (i, &(text, _)) in lines.iter().enumerate() {
            let kind = match text {
                SlotText::Open => Open,
                SlotText::Computer => Computer,
                SlotText::Closed => Closed,
                SlotText::Observe => Observer,
                SlotText::Name => Human,
            };
            assert_eq!(menu.kind_of(i as u32), Some(kind));
            assert_eq!(menu.line_of(kind), i as u32, "menu {menu:?} kind {kind:?}");
        }
        assert_eq!(menu.kind_of(lines.len() as u32), None);
        // the menu without the name
        if let Some(free) = menu.without_name() {
            assert_eq!(free.lines(), &lines[1..]);
        }
    }
}

#[test]
fn the_host_changes_the_teams_of_the_computers_and_its_own() {
    let own = Row { menu: TypeMenu::Own, edits_team: true };
    assert_eq!(host_row(&slot(Human, 0, true), 0), own);
    assert_eq!(host_row(&slot(Computer, 1, false), 0), Row { menu: TypeMenu::Free, edits_team: true });
    assert_eq!(host_row(&slot(Human, 1, false), 0), Row { menu: TypeMenu::Taken, edits_team: false });
    assert_eq!(host_row(&slot(Closed, 5, false), 0), Row { menu: TypeMenu::Free, edits_team: false });
}

#[test]
fn a_scenario_sets_the_teams_and_says_who_may_play() {
    let row = |menu| Row { menu, edits_team: false };
    assert_eq!(host_row(&slot(Open, 4, false), 1), row(TypeMenu::ScenarioFree));
    let mut human = slot(Human, 2, false);
    assert_eq!(host_row(&human, 1), row(TypeMenu::ScenarioTaken));
    human.b36 = true;
    assert_eq!(host_row(&human, 1), row(TypeMenu::Free));
}

#[test]
fn a_client_changes_only_its_own_row() {
    assert_eq!(client_row(&slot(Human, 3, true), 0), Row { menu: TypeMenu::Own, edits_team: true });
    assert_eq!(client_row(&slot(Human, 4, false), 0), Row { menu: TypeMenu::Free, edits_team: false });
}

#[test]
fn a_saved_engine_has_its_line_or_the_first() {
    let choices = [0, 1, 3].map(ComputerEngine::from_number);
    let line = |number| engine_line(ComputerEngine::from_number(number), &choices);
    assert_eq!([0, 1, 2, 3, 4, 9].map(line), [0, 1, 0, 2, 0, 0]);
}
