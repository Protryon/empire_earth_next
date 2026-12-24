use super::*;
use ee_mods::editor::{EditorControl, EditorRow, ROLES};

fn row(of: usize, name: &str, tab: EditorTab) -> EditorRow {
    EditorRow { of, name: name.to_string(), tab, height: None, gap: 4.0 }
}

fn control(of: usize, name: &str, tab: EditorTab, width: f32, place: Place) -> EditorControl {
    let gap = if matches!(place, Place::Row(_)) { 4.0 } else { 2.0 };
    EditorControl {
        of,
        name: name.to_string(),
        tab,
        kind: ControlKind::CheckBox,
        text: "key".to_string(),
        items: Vec::new(),
        width,
        height: None,
        gap,
        place,
    }
}

fn beside(control: ControlName, side: Side) -> Place {
    Place::Beside { control, side, along: 0.0 }
}

fn panel(rows: Vec<EditorRow>, controls: Vec<EditorControl>) -> (ModPanel, Vec<(usize, String)>) {
    ModPanel::new(Arc::new(EditorParts { rows, controls, keys: Vec::new() }), |key| format!("<{key}>"))
}

fn areas(panel: &ModPanel) -> Vec<[f32; 4]> {
    let area = |c: &Option<ModControl>| c.as_ref().map(|c| [c.area.left, c.area.top, c.area.width, c.area.height]);
    panel.controls.iter().map(|c| area(c).expect("a place")).collect()
}

#[test]
fn rows_stack_above_the_panel_and_their_controls_go_on_in_a_new_row() {
    let in_row = |name: &str, width| control(0, name, EditorTab::Terrain, width, Place::Row("r".to_string()));
    let rows = vec![row(0, "r", EditorTab::Terrain), row(1, "other", EditorTab::Terrain)];
    let (panel, left_out) = panel(rows, vec![in_row("a", 500.0), in_row("b", 500.0), in_row("c", 100.0)]);
    assert!(left_out.is_empty());
    // (the row takes 5 to 1019: the second box begins the row above, and the third follows it)
    assert_eq!(areas(&panel), [[5.0, 583.0, 500.0, 19.0], [509.0, 583.0, 500.0, 19.0], [5.0, 560.0, 100.0, 19.0]]);
    let band = panel.band(EditorPage::Terrain).unwrap();
    assert_eq!((band.top, band.height, band.width), (537.0, 69.0, 1024.0));
    assert_eq!(panel.band(EditorPage::Map), None);
    assert_eq!(panel.on_page(EditorPage::Terrain).count(), 3);
    assert_eq!(panel.on_page(EditorPage::Players).count(), 0);
}

#[test]
fn the_units_tabs_rows_stand_beside_its_pane() {
    let of = |name: &str, width| control(0, name, EditorTab::Units, width, Place::Row("r".to_string()));
    let (panel, left_out) = panel(vec![row(0, "r", EditorTab::Units)], vec![of("a", 790.0), of("b", 789.0)]);
    assert_eq!(left_out.len(), 1);
    assert_eq!(panel.controls[1].as_ref().unwrap().area, Area::new(230.0, 583.0, 789.0, 19.0));
    // (790 fit nowhere: the row takes 230 to 1019)
    assert!(panel.controls[0].is_none());
    assert_eq!(panel.band(EditorPage::Units).unwrap().left, 225.0);
}

#[test]
fn controls_beside_one_side_stack_outwards() {
    let list = ControlName::Own("map.map_style");
    let own = ControlName::Mods { of: 0, name: "a".to_string() };
    let (panel, left_out) = panel(
        Vec::new(),
        vec![
            control(0, "a", EditorTab::Map, 30.0, beside(list.clone(), Side::Right)),
            control(1, "b", EditorTab::Map, 40.0, beside(list, Side::Right)),
            control(1, "c", EditorTab::Map, 50.0, beside(own, Side::Bottom)),
            control(1, "d", EditorTab::Map, 50.0, beside(ControlName::Own("editor.undo_button"), Side::Top)),
            control(1, "e", EditorTab::Map, 50.0, Place::Row("none".to_string())),
        ],
    );
    let area = |at: usize| panel.controls[at].as_ref().unwrap().area;
    assert_eq!(area(0), Area::new(286.0, 669.0, 30.0, 19.0));
    assert_eq!(area(1), Area::new(318.0, 669.0, 40.0, 19.0));
    assert_eq!(area(2), Area::new(286.0, 690.0, 50.0, 19.0));
    assert!(panel.controls[3].is_none() && panel.controls[4].is_none());
    assert_eq!(left_out.len(), 2);
    assert_eq!(
        left_out[1],
        (1, "the scenario editor leaves out \"e\": there is no row \"none\" on its tab".to_string())
    );
}

#[test]
fn the_controls_take_what_the_player_does_and_give_their_values() {
    let mut controls: Vec<_> = [
        ("box", ControlKind::CheckBox),
        ("text", ControlKind::EditBox),
        ("list", ControlKind::ComboBox),
        ("button", ControlKind::Button),
    ]
    .map(|(name, kind)| {
        let place = Place::Row("r".to_string());
        EditorControl { kind, ..control(0, name, EditorTab::Map, 80.0, place) }
    })
    .into();
    controls[2].items = vec!["one".to_string(), "two".to_string()];
    let (mut panel, _) = panel(vec![row(0, "r", EditorTab::Map)], controls);
    assert_eq!(panel.value(0, "text"), Some(ControlValue::Text("<key>".to_string())));
    assert_eq!(panel.value(0, "list"), Some(ControlValue::Whole(0)));
    let mut change = |at, change| panel.change(at, change);
    let typed = || ControlChange::Typed("7".to_string());
    assert_eq!(change(0, ControlChange::Pressed), Some(&[Word::Click, Word::Checked][..]));
    assert_eq!(change(1, typed()), Some(&[Word::Changed][..]));
    assert_eq!(change(1, typed()), Some(&[][..]));
    assert_eq!(change(2, ControlChange::Picked(1)), Some(&[Word::Selected][..]));
    assert_eq!(change(2, ControlChange::Picked(2)), None);
    assert_eq!(change(3, ControlChange::Pressed), Some(&[Word::Click][..]));
    assert_eq!(change(3, ControlChange::Picked(0)), None);
    assert_eq!(change(9, ControlChange::Pressed), None);
    assert_eq!(panel.value(0, "box"), Some(ControlValue::YesNo(true)));
    assert_eq!(panel.value(0, "text"), Some(ControlValue::Text("7".to_string())));
    assert_eq!(panel.value(0, "list"), Some(ControlValue::Whole(1)));
    assert_eq!(panel.value(0, "button"), None);
    assert_eq!(panel.value(1, "box"), None);
}

#[test]
fn every_role_has_its_place_and_its_value() {
    let missing: Vec<_> = ROLES.iter().filter(|role| role_area(role).is_none()).collect();
    assert_eq!(missing, [&"editor.undo_button", &"editor.redo_button", &"units.title_label"]);
    for role in ROLES {
        let Some(area) = role_area(role) else { continue };
        assert!(area.left >= 0.0 && area.left + area.width <= 1024.0 && area.top + area.height <= 768.0, "{role}");
    }
    let values = EditorValues::of(&EditorModel::default());
    let shown = |role| values.own_value(role);
    assert_eq!(shown("map.width"), Some(ControlValue::Whole(0)));
    assert_eq!(shown("map.seed"), Some(ControlValue::Text("0".to_string())));
    assert_eq!(shown("map.create_map_button"), None);
    assert_eq!(shown("elevation.raise_button"), Some(ControlValue::YesNo(true)));
    assert_eq!(shown("units.land_button"), Some(ControlValue::YesNo(true)));
    assert_eq!(shown("units.unit_list"), None);
    assert_eq!(shown("editor.player_list"), Some(ControlValue::Whole(0)));
    assert_eq!(shown("editor.mini_map"), None);
}

#[test]
fn only_the_mod_that_holds_the_map_has_it_made_and_only_once() {
    let (first, second) = (Requests::default(), Requests::default());
    let make = |of| EditorRequest::CreateMap { of };
    first.hold_map(Some(3));
    assert!(!first.add(make(2)) && !second.add(make(3)));
    assert!(first.add(EditorRequest::Refill) && first.add(make(3)) && !first.add(make(3)));
    // the next editor begins without them
    assert_eq!(second.take(), []);
    assert_eq!(first.take(), [EditorRequest::Refill, make(3)]);
    assert_eq!(first.take(), []);
}
