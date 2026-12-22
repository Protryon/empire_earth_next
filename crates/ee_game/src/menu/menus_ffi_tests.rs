use super::*;
use crate::menu::scenario_screens::{EE_SCREENS_CS_DIFFICULTY, EE_SCREENS_CS_SELECT_SCENARIO};

fn picture() -> crate::iced_ui::theme::MapBackdrop {
    crate::iced_ui::theme::MapBackdrop { handle: crate::iced_ui::theme::synthetic_background(9), width: 2, height: 2 }
}

#[test]
fn the_campaign_scenario_screens_controls_on_its_model() {
    // the open's triggers, then refresh's difficulty box, progress line and backdrop, as the toolkit took them
    let mut m = Model::default();
    m.set_selection_event(2, EE_SCREENS_CS_SELECT_SCENARIO);
    m.set_selection_event(6, EE_SCREENS_CS_DIFFICULTY);
    m.set_display_mode(6, 1);
    m.combo_clear(6);
    for line in [b"Easy".as_slice(), b"Medium", b"Hard"] {
        m.combo_append(6, line);
    }
    m.set_backdrop(b"map.jpg", Some(picture()));
    m.remove_backdrop();
    assert_eq!((m.combo_lines(6).len(), m.backdrop()), (3, None));
    m.set_display_mode(10, 0);
    m.list_append(2, b"Scenario 1");
    assert_eq!(m.list_select(2, 0, true), Some(EE_SCREENS_CS_SELECT_SCENARIO));
    // the difficulty's selection fires the box's event; its selection read back
    assert_eq!(m.combo_select(6, 2), Some(EE_SCREENS_CS_DIFFICULTY));
    assert_eq!(m.combo_selection(6), 2);
    assert_eq!((m.shown(6), m.shown(10)), (Some(true), Some(false)));
}

#[test]
fn the_backdrops_removal_leaves_nothing() {
    let mut m = Model::default();
    m.set_backdrop(b"map.jpg", Some(picture()));
    m.remove_backdrop();
    assert_eq!(m, Model::default());
}

#[test]
fn the_scenario_intros_controls_on_its_model() {
    // the briefing page (title, panel, tab stop, text), the scroll to its end, the map page, the buttons' group
    let mut m = Model::default();
    m.set_label(8, b"Briefing");
    m.set_display_mode(8, 1);
    m.set_background_visible(0x49, true);
    m.set_tab_stop(1);
    m.set_label(7, b"a\nb");
    assert_eq!(m.label_line_count(7), 2);
    m.set_label_start_line(7, 1);
    assert_eq!((m.label(8), m.label_start_line(7), m.tab_stop()), (b"Briefing".to_vec(), 1, Some(1)));
    m.label_clear(7);
    m.set_background_visible(0x49, false);
    m.set_group_enabled(0, true);
    assert_eq!((m.label_line_count(7), m.background_visible(0x49), m.group_enabled(0)), (0, Some(false), Some(true)));
}
