//! The HUD model's tests: the status box's side channel and the reads the HUD's host makes.

use super::*;

fn detail() -> StatusBarDetail {
    StatusBarDetail {
        cur: 3,
        max: 8,
        value_top: String::new(),
        value_bottom: String::new(),
        icon_index: None,
        color_code: 0,
        enabled: true,
    }
}

#[test]
fn a_bar_takes_the_status_boxs_icon_and_colour() {
    let mut m = HudModel::default();
    let mut d = detail();
    // no colour yet: green
    m.bar_visuals(31, &mut d);
    assert_eq!((d.icon_index, d.color_code), (None, 3));
    m.box_visuals.bar_icons.insert(31, 12);
    m.box_visuals.bar_colors.insert(31, 2);
    m.bar_visuals(31, &mut d);
    assert_eq!((d.icon_index, d.color_code, d.cur, d.max), (Some(12), 2, 3, 8));
}

#[test]
fn an_improvement_buttons_faces_are_set_one_at_a_time() {
    let mut m = HudModel::default();
    assert_eq!(m.attr_icons(70), (None, None));
    m.set_attr_icon(70, false, 4);
    assert_eq!(m.attr_icons(70), (Some(4), None));
    m.set_attr_icon(70, true, 5);
    assert_eq!(m.attr_icons(70), (Some(4), Some(5)));
}

#[test]
fn form_slots_keep_independent_lines_and_explicit_clears() {
    use super::super::hud::{CTL_FOOD, CTL_HELP_INFO, CTL_TITLE, CTL_WOOD};

    let mut model = HudModel::default();
    assert_eq!(model.label(CTL_FOOD), None);
    model.set_label(6, "50".into());
    model.set_label(7, "10".into());
    model.set_label(25, "Prehistoric Age".into());
    model.set_label(6, "49".into());
    model.set_label(25, String::new());
    assert_eq!(model.label(CTL_FOOD), Some("49"));
    assert_eq!(model.label(CTL_WOOD), Some("10"));
    assert_eq!(model.label(CTL_TITLE), Some(""));
    assert_eq!(model.label(CTL_HELP_INFO), None);
}

#[test]
fn status_box_name_slots_translate_only_for_the_main_form() {
    use crate::screens::status_box::{EE_SCREENS_BOX_CTL_CIV, EE_SCREENS_BOX_CTL_NAME, EE_SCREENS_BOX_CTL_PORTRAIT};

    assert_eq!(box_label_index(11, EE_SCREENS_BOX_CTL_NAME), Some(43));
    assert_eq!(box_label_index(11, EE_SCREENS_BOX_CTL_CIV), Some(100));
    assert_eq!(box_label_index(11, EE_SCREENS_BOX_CTL_PORTRAIT), None);
    assert_eq!(box_label_index(22, EE_SCREENS_BOX_CTL_NAME), None);
}
