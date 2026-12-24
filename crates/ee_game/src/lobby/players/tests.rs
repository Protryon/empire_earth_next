use super::RowControl::{Edit, Label, Neither};
use super::*;
use PlayerKind::{Closed, Computer, Human, Observer, Open};

fn slot(kind: PlayerKind, n: u32, local: bool) -> EeScreensLobbySlot {
    EeScreensLobbySlot { kind, slot: n, is_local: local, ..Default::default() }
}

/// The random map setup of a single-player game: the host's own human (slot 0, ready) and a computer (slot 1).
fn single_player() -> EeScreensLobbyContext {
    EeScreensLobbyContext { server: true, multiplayer: false, load_type: 0, host_ready: false }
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
fn the_single_player_setup() {
    let c = single_player();
    let mut human = slot(Human, 0, true);
    human.is_ready = true;
    let r = host_row(&human, &c);
    assert_eq!((r.menu, r.text, r.controls), (TypeMenu::Own, SlotText::Name, [Edit, Edit, Edit, Edit]));
    let computer = slot(Computer, 1, false);
    let r = host_row(&computer, &c);
    assert_eq!((r.menu, r.text, r.controls), (TypeMenu::Free, SlotText::Computer, [Neither, Edit, Neither, Edit]));
    // the host edits the computer's team, citizens and engine; nobody's ready box shows in a single-player game
    let p = player_plan(&computer, &c);
    assert_eq!((p.ready, p.team, p.citizens, p.engine), (Shown::NEITHER, Shown::EDIT, Shown::EDIT, Shown::EDIT));
    let p = player_plan(&human, &c);
    assert_eq!((p.ready, p.colour, p.team), (Shown::NEITHER, Shown::LABEL, Shown::LABEL));
    // the computer's type box is the host's to change
    let n = name_plan(&computer, &c);
    assert_eq!((n.box_shown, n.label_shown), (true, false));
    let closed = slot(Closed, 5, false);
    assert_eq!(host_row(&closed, &c).text, SlotText::Closed);
}

#[test]
fn rows_past_eight_never_show() {
    let c = single_player();
    let computer = slot(Computer, 9, false);
    let p = player_plan(&computer, &c);
    assert_eq!((p.team, p.citizens, p.engine), (Shown::NEITHER, Shown::NEITHER, Shown::NEITHER));
    assert!(!name_plan(&computer, &c).box_shown);
}

#[test]
fn saved_games_show_open_slot_names_without_a_type_menu() {
    let c = EeScreensLobbyContext { load_type: 2, ..single_player() };
    let open = slot(Open, 2, false);
    let n = name_plan(&open, &c);
    assert_eq!((n.box_shown, n.label_shown), (false, true));
    assert_eq!(host_row(&open, &c).text, SlotText::Name);
}

#[test]
fn a_scenarios_rows() {
    let c = EeScreensLobbyContext { load_type: 1, host_ready: true, ..single_player() };
    let open = slot(Open, 4, false);
    let r = host_row(&open, &c);
    assert_eq!(
        (r.menu, r.text, r.controls),
        (TypeMenu::ScenarioFree, SlotText::Computer, [Neither, Neither, Neither, Neither])
    );
    let mut human = slot(Human, 2, false);
    assert_eq!(host_row(&human, &c).menu, TypeMenu::ScenarioTaken);
    human.b36 = true;
    assert_eq!(host_row(&human, &c).menu, TypeMenu::Free);
    // a ready scenario host's open slot plays as a computer: its team and citizens show as labels
    let p = player_plan(&open, &c);
    assert_eq!((p.team, p.citizens), (Shown::LABEL, Shown::LABEL));
}

#[test]
fn a_clients_rows() {
    let c = EeScreensLobbyContext { server: false, multiplayer: true, load_type: 0, host_ready: false };
    let me = slot(Human, 3, true);
    let r = client_row(&me, &c);
    assert_eq!((r.menu, r.controls), (TypeMenu::Own, [Edit, Edit, Edit, Label]));
    let other = slot(Human, 4, false);
    assert_eq!(client_row(&other, &c).controls, [Label; 4]);
    assert!(name_plan(&me, &c).box_shown); // not ready yet: the own type box
    assert!(!name_plan(&other, &c).box_shown);
    assert_eq!(player_plan(&me, &c).ready, Shown::EDIT);
}

#[test]
fn a_saved_engine_has_its_line_or_the_first() {
    assert_eq!([0, 1, 2, 3, 4, 9].map(|c| engine_line(c, &[0, 1, 3])), [0, 1, 0, 2, 0, 0]);
}
