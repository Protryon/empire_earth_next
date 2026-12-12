//! The HUD model's tests: its open's seed, the writers' updates and the reads the HUD's host makes.

use super::*;

fn bar(cur: i32, max: i32, top: &str, bottom: &str, enabled: bool) -> BarModel {
    BarModel { range: Some((cur, max)), value_top: top.into(), value_bottom: bottom.into(), enabled }
}

#[test]
fn the_seed_replaces_the_labels_and_bars_and_keeps_the_side_channels() {
    let mut m = HudModel::default();
    m.set_label(6, "100".into());
    m.set_label(99, "stale".into());
    m.box_visuals.bar_colors.insert(30, 1);
    m.seed(
        [(6, "200".to_owned()), (24, "5/75".to_owned())],
        [(30, bar(10, 20, "", "10/20", true))],
        [(78, ButtonModel { icon_id: Some(7), disabled: false, queue_count: 2 })],
    );
    assert_eq!(m.button(78).queue_count, 2);
    assert_eq!(m.label(6), "200");
    assert_eq!(m.label(24), "5/75");
    // a label the seed did not name: none
    assert_eq!(m.label(99), "");
    assert_eq!(m.bar_range(30), Some((10, 20)));
    assert_eq!(m.bar_detail(30).color_code, 1);
}

#[test]
fn a_write_replaces_the_labels_line() {
    let mut m = HudModel::default();
    m.set_label(108, "00:01:00".into());
    m.set_label(108, "00:01:01".into());
    assert_eq!(m.label(108), "00:01:01");
    assert_eq!(m.label(109), "");
}

#[test]
fn a_bars_detail_carries_the_status_boxs_icon_and_colour() {
    let mut m = HudModel::default();
    m.set_bar(31, bar(3, 8, "Attack", "3/8", false));
    // no colour yet: green
    let d = m.bar_detail(31);
    assert_eq!((d.cur, d.max, d.color_code, d.icon_index), (3, 8, 3, None));
    assert_eq!((d.value_top.as_str(), d.value_bottom.as_str(), d.enabled), ("Attack", "3/8", false));
    m.box_visuals.bar_icons.insert(31, 12);
    m.box_visuals.bar_colors.insert(31, 2);
    let d = m.bar_detail(31);
    assert_eq!((d.icon_index, d.color_code), (Some(12), 2));
    // a bar without an inner bar: no range, a zero detail
    m.set_bar(50, BarModel { range: None, ..BarModel::default() });
    assert_eq!(m.bar_range(50), None);
    assert_eq!((m.bar_detail(50).cur, m.bar_detail(50).max), (0, 0));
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
fn a_buttons_face_is_replaced_whole() {
    let mut m = HudModel::default();
    assert_eq!(m.button(80), ButtonModel::default());
    m.set_button(80, ButtonModel { icon_id: Some(3), disabled: true, queue_count: 0 });
    m.set_button(80, ButtonModel { icon_id: Some(4), disabled: false, queue_count: 5 });
    assert_eq!(m.button(80), ButtonModel { icon_id: Some(4), disabled: false, queue_count: 5 });
}
