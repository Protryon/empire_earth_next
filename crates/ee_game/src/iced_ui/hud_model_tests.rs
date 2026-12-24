//! The HUD model's tests: the status box's side channel and the reads the HUD's host makes.

use super::*;
use ee_sim::ids::ClassId;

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
    assert_eq!(box_label_index(11, BoxControl::Name), Some(43));
    assert_eq!(box_label_index(11, BoxControl::Civilization), Some(100));
    assert_eq!(box_label_index(11, BoxControl::ArmorTitle), Some(41));
    assert_eq!(box_label_index(22, BoxControl::ArmorTitle), None);
    assert_eq!(box_label_index(11, BoxControl::Portrait), None);
    assert_eq!(box_label_index(22, BoxControl::Name), None);
}

#[test]
fn the_last_two_bars_are_reversed_on_the_form() {
    let bars = [BoxBar::HitPoints, BoxBar::Middle, BoxBar::Third, BoxBar::Fourth];
    assert_eq!(bars.map(bar_index), [30, 31, 51, 50]);
}

#[test]
fn bar_writes_replace_both_lines_and_enabled_but_preserve_the_selections_icons() {
    let mut model = HudModel::default();
    let mut hp = detail();
    hp.value_top = "+ 2".into();
    hp.value_bottom = "3/8".into();
    model.write_bar(30, BarWrite::Range(8));
    model.write_bar(30, BarWrite::Value(3));
    model.write_bar(30, BarWrite::Line { top: true, text: "+ 2".into() });
    model.write_bar(30, BarWrite::Line { top: false, text: "3/8".into() });
    model.box_visuals.bar_icons.insert(30, 24);
    model.box_visuals.bar_colors.insert(30, 2);
    hp.icon_index = Some(24);
    hp.color_code = 2;
    assert_eq!(model.bar(30), Some(hp));
    assert_eq!(model.bar(31), None);
    let mut next = StatusBarDetail { cur: 5, max: 7, value_bottom: "5/7".into(), ..Default::default() };
    model.write_bar(30, BarWrite::Range(7));
    model.write_bar(30, BarWrite::Value(12));
    assert_eq!(model.bar(30).unwrap().cur, 7);
    model.write_bar(30, BarWrite::Value(-5));
    assert_eq!(model.bar(30).unwrap().cur, 0);
    model.write_bar(30, BarWrite::Value(5));
    model.write_bar(30, BarWrite::Enabled(false));
    model.write_bar(30, BarWrite::Line { top: true, text: String::new() });
    model.write_bar(30, BarWrite::Line { top: false, text: "5/7".into() });
    next.icon_index = Some(24);
    next.color_code = 2;
    assert_eq!(model.bar(30), Some(next));
    model.box_visuals = BoxVisuals::default();
    assert_eq!(model.bar(30), None);
}

#[test]
fn only_the_action_and_research_ranges_of_form_11_own_command_slots() {
    for slot in [78, 86, 110, 205] {
        assert_eq!(command_slot(11, slot), Some(slot));
        assert_eq!(command_slot(24, slot), None);
    }
    for slot in [42, 77, 87, 109, 206] {
        assert_eq!(command_slot(11, slot), None);
    }
}

#[test]
fn command_copy_updates_the_icon_dither_and_visible_count_together() {
    let mut model = HudModel::default();
    model.bind_command(111, CommandTarget::Command(Command::from_button(7)));
    model.publish_command(
        111,
        CommandTarget::Command(Command::from_button(7)),
        CommandFace { icon_id: Some(7), disabled: false, queue_count: 0, number: None },
    );
    assert_eq!(model.command(111), Some(CommandFace { icon_id: Some(7), ..Default::default() }));
    // the copy's count is not the group's: only the group's recount, published, changes it
    model.publish_command(
        111,
        CommandTarget::Command(Command::from_button(7)),
        CommandFace { icon_id: Some(7), disabled: true, queue_count: 4, number: None },
    );
    let mut expected = CommandFace { icon_id: Some(7), disabled: true, queue_count: 0, number: None };
    assert_eq!(model.command(111), Some(expected));
    for count in [2, 0] {
        model.staged_counts.insert(111, count);
        model.finish_commands();
        expected.queue_count = count;
        assert_eq!(model.command(111), Some(expected));
    }
    model.staged_counts.insert(111, 2);
    model.finish_commands();
    expected.queue_count = 2;
    model.staged_counts.insert(112, 1);
    model.finish_commands();
    assert_eq!(model.command(112), None);
    model.bind_command(111, CommandTarget::Command(Command::from_button(8)));
    model.publish_command(111, CommandTarget::Command(Command::from_button(7)), expected);
    assert_eq!(model.command(111), Some(CommandFace::default()));
    model.clear_commands();
    assert_eq!(model.command(111), None);
}

#[test]
fn bar_writes_preserve_lines_and_independent_upgrade_state() {
    let mut hud = HudModel::default();
    for (improvement, (slot, control)) in [
        (BoxControl::Bar(BoxBar::HitPoints), 30),
        (BoxControl::Bar(BoxBar::Middle), 31),
        (BoxControl::Bar(BoxBar::Third), 51),
        (BoxControl::Bar(BoxBar::Fourth), 50),
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(id, bar)| Some((EEImprovementKind::from_id(8 + id as u32)?, bar)))
    {
        assert!(owns_control(control));
        hud.write_box(11, slot, BoxWrite::Improvement(improvement));
        hud.write_box(11, slot, BoxWrite::Bar(BarWrite::Line { top: false, text: "3/7".into() }));
        assert!(!hud.bar_line_changed(control, false, b"3/7"));
        assert!(hud.bar_line_changed(control, true, b"3/7"));
        assert!(hud.bar_line_changed(control, false, b"4/7"));
        hud.record_refusal(control, control);
    }
    hud.write_box(11, BoxControl::Bar(BoxBar::Middle), BoxWrite::Bar(BarWrite::Enabled(false)));
    assert_eq!(hud.improvement(31), None);
    for control in [30, 50, 51] {
        assert_eq!(hud.improvement(control).unwrap().last_message, control);
    }
    hud.write_box(11, BoxControl::Icon(0), BoxWrite::Reset);
    assert!(hud.bar_line_changed(30, false, b"3/7"));
    assert_eq!(hud.improvement(30), None);
}

#[test]
fn improvement_ids_follow_the_writer_and_throttle_by_button_across_selections() {
    use EEImprovementKind::{kImprovementArrowArmor, kImprovementAttack, kImprovementLaserArmor};
    let mut hud = HudModel::default();
    *hud.improvement_slot_mut(11, BoxControl::Icon(0)).unwrap() = Some(kImprovementLaserArmor);
    *hud.improvement_slot_mut(11, BoxControl::Icon(8)).unwrap() = Some(kImprovementArrowArmor);
    assert!(hud.improvement_slot_mut(12, BoxControl::Icon(0)).is_none());
    assert!(hud.improvement_slot_mut(11, BoxControl::Icon(9)).is_none());
    hud.record_refusal(69, 500);
    assert_eq!(hud.improvement(69), Some(Improvement { attribute: kImprovementLaserArmor, last_message: 500 }));
    assert_eq!(hud.improvement(77), Some(Improvement { attribute: kImprovementArrowArmor, last_message: 0 }));
    for control in [68, 70, 78, u32::MAX] {
        assert_eq!(hud.improvement(control), None);
    }
    hud.box_visuals = BoxVisuals::default();
    assert_eq!(hud.improvement(69), None);
    *hud.improvement_slot_mut(11, BoxControl::Icon(0)).unwrap() = Some(kImprovementAttack);
    assert_eq!(hud.improvement(69), Some(Improvement { attribute: kImprovementAttack, last_message: 500 }));
}

#[test]
fn command_input_tracks_the_binding_before_the_first_frame_and_clears_on_selection() {
    use crate::hud::status_button::Research;
    let mut model = HudModel::default();
    let citizen = CommandTarget::Research(Research {
        technology: TechnologyId::new(12),
        unit_type: ClassId::new(41),
        unit_id: 7,
    });
    model.bind_command(111, citizen);
    model.bind_command(78, CommandTarget::Command(Command::from_button(3)));
    model.bind_command(77, citizen);
    assert_eq!(model.command_input(111), Some((citizen, 0)));
    assert_eq!(model.command_input(78), Some((CommandTarget::Command(Command::from_button(3)), 0)));
    assert_eq!(model.command_input(77), None);
    model.command_refused(111, 33);
    model.clear_commands();
    assert_eq!(model.command_input(78), None);
    assert_eq!(model.command_input(111), None);
    model.bind_command(111, citizen);
    assert_eq!(model.command_input(111), Some((citizen, 33)));
}

#[test]
fn hud_layout_matches_the_game_tables_and_preserves_individual_visibility_across_group_changes() {
    use crate::iced_ui::hud::*;
    let db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    assert_eq!(db.initial_label(CTL_FOOD, |_| unreachable!()), "0");
    assert_eq!(db.initial_label(32, |id| id.to_string()), "30419");
    assert_eq!(db.initial_label(CTL_ACTION_FIRST, |_| unreachable!()), "");
    let size = (1023.0, 639.0);
    let ctl = |index| db.controls.iter().find(|c| c.index == index).unwrap();
    let bg = db.backgrounds.iter().find(|bg| bg.id == 100).unwrap();
    let mut model = HudModel::default();
    assert!(!crate::iced_ui::creates_toolkit_control(FORM_MAIN_GAME, CTL_DIALOG_PORTRAIT));
    assert!(!crate::iced_ui::creates_toolkit_control(FORM_MAIN_GAME, CTL_DIALOG_MESSAGE));
    assert!(!model.visible(ctl(CTL_DIALOG_MESSAGE)));
    assert!(!ctl(CTL_DIALOG_MESSAGE).blocks_world_clicks);
    assert!(!model.visible(ctl(CTL_DIALOG_PORTRAIT)));
    model.set_dialog_portrait(31);
    model.clear_commands();
    assert!(model.visible(ctl(CTL_DIALOG_PORTRAIT)));
    assert_eq!(model.command(CTL_DIALOG_PORTRAIT).unwrap().icon_id, Some(31));
    model.set_dialog_portrait(-1);
    assert!(!model.visible(ctl(CTL_DIALOG_PORTRAIT)));
    assert_eq!(model.command(CTL_DIALOG_PORTRAIT).unwrap().icon_id, None);
    assert!(!model.background_visible(bg));
    model.backgrounds.insert(bg.id, true);
    assert!(model.background_visible(bg));
    assert_eq!(layout_pixels(bg.rect_frac, size), [0.0, 461.0, 173.0, 602.0]);
    assert_eq!(ctl(0).layout_pixels(size), [48.0, 0.0, 87.0, 17.0]);
    assert_eq!(ctl(30).layout_pixels(size), [56.0, 496.0, 152.0, 529.0]);
    assert_eq!(ctl(69).layout_pixels(size), [6.0, 532.0, 54.0, 565.0]);
    assert!(model.visible(ctl(0)));
    assert!(!model.visible(ctl(CTL_HELP_INFO)));
    model.shown.insert(CTL_HELP_INFO, true);
    assert!(!model.visible(ctl(CTL_HELP_INFO)));
    assert_eq!(model.label(CTL_HELP_INFO), None);
    assert!(!model.visible(ctl(78)));
    assert!(!model.visible(ctl(228)));
    model.shown.insert(78, true);
    assert!(model.visible(ctl(78)));
    assert!(model.group_enabled(1));
    for group in [2, 8, 9] {
        assert!(!model.group_enabled(group));
        let mut item = ctl(78).clone();
        item.group = group;
        assert!(!model.visible(&item));
        model.groups.insert(group, true);
        assert!(model.visible(&item));
        model.groups.insert(group, false);
        assert!(!model.visible(&item));
    }
    model.groups.insert(1, false);
    assert!(!model.group_enabled(1));
    assert!(!model.visible(ctl(78)));
    model.groups.insert(1, true);
    assert!(model.visible(ctl(78)));
    assert!(!model.visible(ctl(79)));
}

#[test]
fn status_box_visibility_uses_the_form_slots() {
    let expected =
        [69, 70, 71, 72, 73, 74, 75, 76, 77, 32, 33, 34, 35, 36, 37, 38, 39, 40, 30, 31, 42, 43, 100, 41, 51, 50];
    let mut controls: Vec<_> = (0..9).map(BoxControl::Icon).chain((0..9).map(BoxControl::Label)).collect();
    controls.extend([BoxBar::HitPoints, BoxBar::Middle].map(BoxControl::Bar));
    controls.extend([BoxControl::Portrait, BoxControl::Name, BoxControl::Civilization, BoxControl::ArmorTitle]);
    controls.extend([BoxBar::Third, BoxBar::Fourth].map(BoxControl::Bar));
    assert_eq!(controls.len(), expected.len());
    for (control, index) in controls.into_iter().zip(expected) {
        assert_eq!(box_index(control), Some(index));
    }
    assert_eq!(box_index(BoxControl::Icon(9)), None);
    assert_eq!(box_index(BoxControl::Label(9)), None);
}

#[test]
fn editor_box_changes_cannot_replace_the_main_games_selection_or_visibility() {
    let mut model = HudModel::default();
    let writes = || {
        [
            (BoxControl::Icon(0), BoxWrite::Improvement(EEImprovementKind::kImprovementMissileArmor)),
            (BoxControl::Icon(0), BoxWrite::Icon { pressed: false, cell: 10 }),
            (BoxControl::Icon(0), BoxWrite::Icon { pressed: true, cell: 11 }),
            (BoxControl::Bar(BoxBar::HitPoints), BoxWrite::Bar(BarWrite::Range(50))),
            (BoxControl::Bar(BoxBar::HitPoints), BoxWrite::Bar(BarWrite::Value(44))),
            (BoxControl::Bar(BoxBar::HitPoints), BoxWrite::BarIcon(24)),
            (BoxControl::Bar(BoxBar::HitPoints), BoxWrite::BarColor(2)),
            (BoxControl::Bar(BoxBar::Middle), BoxWrite::Help(700)),
            (BoxControl::Portrait, BoxWrite::Visible(true)),
        ]
    };
    for (slot, write) in writes() {
        model.write_box(24, slot, write);
    }
    assert_eq!(model, HudModel::default());
    for (slot, write) in writes() {
        model.write_box(11, slot, write);
    }
    assert_eq!(model.attr_icons(69), (Some(10), Some(11)));
    assert_eq!(model.improvement(69).unwrap().attribute, EEImprovementKind::kImprovementMissileArmor);
    let bar = model.bar(30).unwrap();
    assert_eq!((bar.cur, bar.max, bar.icon_index, bar.color_code), (44, 50, Some(24), 2));
    assert_eq!(model.help_ids.get(&31), Some(&700));
    assert_eq!(model.shown.get(&42), Some(&true));
    let before = model.clone();
    model.write_box(24, BoxControl::Icon(0), BoxWrite::Reset);
    assert_eq!(model, before);
    model.write_box(11, BoxControl::Icon(0), BoxWrite::Reset);
    assert_eq!(model.box_visuals, BoxVisuals::default());
}

#[test]
fn skip_model_owned_hud_labels_on_the_world_input_form() {
    use crate::iced_ui::creates_toolkit_control;
    use crate::iced_ui::hud::*;
    for slot in (CTL_FOOD..=11).chain(CTL_STAT_FIRST..=CTL_ARMOR_TITLE).chain([
        CTL_POPULATION,
        CTL_TITLE,
        CTL_UNIT_NAME,
        CTL_CIV_NAME,
    ]) {
        assert!(fixed_label(slot));
        assert!(!creates_toolkit_control(FORM_MAIN_GAME, slot));
        assert!(!creates_toolkit_control(9999, slot));
    }
    for slot in (CTL_HELP_INFO..=23).chain([CTL_GAME_CLOCK]) {
        assert!(fits_text(slot));
        assert!(!creates_toolkit_control(FORM_MAIN_GAME, slot));
    }
    for slot in [95, 96, 97, 98, 99, CTL_UNIT_ICON_BAR, 224, 254] {
        assert!(!creates_toolkit_control(FORM_MAIN_GAME, slot));
    }
    assert!(!creates_toolkit_control(FORM_MAIN_GAME, CTL_MINIMAP));
    assert!(!creates_toolkit_control(FORM_MAIN_GAME, CTL_SELECT_UNITS));
    assert!(!creates_toolkit_control(FORM_MAIN_GAME, CTL_COMMAND_UNITS));
    assert!(!creates_toolkit_control(crate::iced_ui::FORM_SETTINGS, CTL_COMMAND_UNITS));
}

#[test]
fn upgrade_costs_follow_bindings_and_do_not_leak_to_a_new_selection() {
    use crate::iced_ui::hud::*;
    let mut model = HudModel::default();
    for i in 0..CTL_STAT_COUNT as u32 {
        model.write_box(FORM_MAIN_GAME, BoxControl::Icon(i), BoxWrite::CostLabel(Some(i)));
        model.write_box(FORM_MAIN_GAME, BoxControl::Icon(i), BoxWrite::Cost(i.to_string()));
    }
    for i in 0..CTL_STAT_COUNT as u32 {
        model.write_box(22, BoxControl::Icon(i), BoxWrite::Cost("editor".into()));
        assert_eq!(model.label(CTL_STAT_FIRST + i), Some(i.to_string().as_str()));
    }
    model.write_box(FORM_MAIN_GAME, BoxControl::Icon(0), BoxWrite::CostLabel(None));
    model.write_box(FORM_MAIN_GAME, BoxControl::Icon(0), BoxWrite::Cost("detached".into()));
    assert_eq!(model.label(CTL_STAT_FIRST), Some("0"));
    model.write_box(FORM_MAIN_GAME, BoxControl::Icon(0), BoxWrite::Reset);
    model.write_box(FORM_MAIN_GAME, BoxControl::Icon(1), BoxWrite::Cost("stale".into()));
    assert_eq!(model.label(CTL_STAT_FIRST + 1), Some("1"));
}

#[test]
fn choosing_a_behavior_or_formation_updates_only_the_selected_commands_sprites() {
    let mut model = HudModel::default();
    model.copy_command_sprites(78, 228);
    model.copy_command_sprites(86, 236);
    model.copy_command_sprites(78, 233);
    model.copy_command_sprites(86, 243);
    model.copy_command_sprites(78, 234);
    model.copy_command_sprites(110, 232);
    assert_eq!(model.command_sprite(78), Some(233));
    assert_eq!(model.command_sprite(86), Some(243));
    assert_eq!(model.command_sprite(110), None);
    model.clear_commands();
    assert_eq!(model.command_sprite(78), None);
    assert_eq!(model.command_sprite(86), None);
}

#[test]
fn restarting_an_active_blink_preserves_the_poll_and_stopping_does_not_force_visibility() {
    let mut model = HudModel::default();
    model.set_blink(234, true, 42);
    model.set_blink(234, true, 70);
    assert_eq!(model.shown.get(&234), Some(&true));
    assert_eq!(model.blinking.get(&234), Some(&42));
    model.shown.insert(234, false);
    model.set_blink(234, false, 90);
    assert_eq!(model.shown.get(&234), Some(&false));
    assert_eq!(model.blinking.get(&234), None);
}

#[test]
fn fixture_orders_require_a_bound_command_and_a_visible_widget() {
    let mut hud = HudModel::default();
    let probes = [ee_iced::Probed {
        key: "hud_cmd_2",
        label: String::new(),
        bounds: iced_core::Rectangle { x: 120.0, y: 60.0, width: 40.0, height: 30.0 },
    }];
    assert_eq!(hud.fixture_command_center(18, &probes), None);
    hud.bind_command(78, CommandTarget::Command(Command::from_button(18)));
    assert_eq!(hud.fixture_command_center(18, &probes), None);
    hud.bind_command(79, CommandTarget::Command(Command::from_button(18)));
    assert_eq!(hud.fixture_command_center(18, &probes), Some((140.0, 75.0)));
    assert_eq!(hud.fixture_command_center(6, &probes), None);
    hud.clear_commands();
    assert_eq!(hud.fixture_command_center(18, &probes), None);
}

#[test]
fn unit_panel_blocks_world_clicks_only_inside_visible_inclusive_edges() {
    use crate::iced_ui::hud::{Form11Db, BG_UNIT_INFO_TRANSLUCENT};
    let mut model = super::HudModel::default();
    let db = Form11Db::builtin();
    let size = (999.0, 999.0);
    assert!(!model.unit_info_contains(&db, size, 0.0, 721.0));
    model.backgrounds.insert(BG_UNIT_INFO_TRANSLUCENT, true);
    assert!(model.unit_info_contains(&db, size, 0.0, 721.0));
    assert!(model.unit_info_contains(&db, size, 169.0, 941.0));
    assert!(!model.unit_info_contains(&db, size, 170.0, 941.0));
    assert!(!model.unit_info_contains(&db, size, 169.0, 942.0));
    assert!(!model.unit_info_contains(&db, size, 0.0, 720.0));
}

#[test]
fn hidden_error_log_keeps_only_the_latest_diagnostic_without_a_control() {
    use crate::iced_ui::hud::{CTL_ERROR_LOG, FORM_MAIN_GAME};
    assert!(!crate::iced_ui::creates_toolkit_control(FORM_MAIN_GAME, CTL_ERROR_LOG));
    let mut model = HudModel::default();
    model.set_label(CTL_ERROR_LOG, "failed".into());
    model.set_label(CTL_ERROR_LOG, "checksum mismatch".into());
    assert_eq!(model.label(CTL_ERROR_LOG), Some("checksum mismatch"));
    assert_eq!(HudModel::default().label(CTL_ERROR_LOG), None);
}

#[test]
fn command_counts_and_keyboard_releases_follow_the_current_selection() {
    use crate::hud::status_button::Research;
    let mut panel = HudModel::default();
    let unit =
        CommandTarget::Research(Research { technology: TechnologyId::new(42), unit_id: 3, unit_type: ClassId::new(7) });
    for slot in (78..=86).chain(110..=205) {
        assert!(!crate::iced_ui::creates_toolkit_control(11, slot));
    }
    panel.bind_command(78, CommandTarget::Command(Command::from_button(3)));
    panel.bind_command(110, unit);
    assert_eq!(panel.research_technology(78), None);
    assert_eq!(panel.research_technology(110), Some(TechnologyId::new(42)));
    for amount in [1, 2] {
        panel.add_queued(110, amount);
    }
    panel.finish_commands();
    assert_eq!(panel.command(110).unwrap().queue_count, 3);
    // a mod's number is the button's until the next count, and stays when its picture changes
    panel.reset_queued(110);
    panel.staged_numbers.insert(110, 0);
    panel.finish_commands();
    panel.publish_command(110, unit, CommandFace { icon_id: Some(7), ..Default::default() });
    assert_eq!(panel.command(110).unwrap().number, Some(0));
    panel.reset_queued(110);
    panel.finish_commands();
    assert_eq!(panel.command(110).unwrap(), CommandFace { icon_id: Some(7), ..Default::default() });
    assert!(!panel.command_key(110, true));
    assert!(panel.command_key(110, false));
    assert!(!panel.command_key(110, false));
    assert!(!panel.command_key(110, true));
    panel.clear_commands();
    assert_eq!(panel.research_technology(110), None);
    panel.bind_command(110, unit);
    assert!(!panel.command_key(110, false));
}

#[test]
fn world_gestures_keep_capture_across_panel_edges_until_release_or_cancel() {
    use crate::editor::editor_object::selection::{Button, Gesture, Pointer};
    use ee_base::math::types::{Ge2DPoint, GeRectangle};
    let mut model = HudModel::default();
    let mut pointer =
        Pointer { view: GeRectangle::new(0., 0., 160., 100.), press: Some(Button::Left), ..Default::default() };
    let at = Ge2DPoint { x: 64., y: 60. };
    assert!(!model.world_capture());
    assert_eq!(model.selection.update(at, pointer), Some(Gesture::Begin));
    assert!(model.world_capture());
    pointer.press = None;
    pointer.held[0] = true;
    let panel = Ge2DPoint { x: 100., y: 140. };
    assert!(model.selection.update(panel, pointer).is_none());
    assert!(model.world_capture());
    assert!(model.selection.outline().unwrap().bottom <= pointer.view.bottom);
    pointer.released[0] = true;
    assert!(matches!(model.selection.update(panel, pointer), Some(Gesture::Box(Button::Left, _))));
    assert!(!model.world_capture());
    model.command_drag.begin(at, Default::default(), true);
    assert!(model.world_capture());
    model.command_drag.cancel();
    assert!(!model.world_capture());
}

/// The playtest's "Tower - Primitive" showed its attack and range icons without their numbers: `Fill` hides the
/// nine attribute labels and shows only the buttons, whose `CopyData` draws the bound cost label.
#[test]
fn an_attribute_label_shows_with_its_button_after_fill_hid_it() {
    use crate::iced_ui::hud::*;
    let db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    let ctl = |index| db.controls.iter().find(|c| c.index == index).unwrap();
    let mut model = HudModel::default();
    // `Fill`: every icon and label hidden, then attack (icon 0) and range (icon 1) shown and bound to labels 0, 1.
    for i in 0..CTL_STAT_COUNT as u32 {
        model.write_box(FORM_MAIN_GAME, BoxControl::Icon(i), BoxWrite::Visible(false));
        model.write_box(FORM_MAIN_GAME, BoxControl::Label(i), BoxWrite::Visible(false));
    }
    for (i, text) in [(0, "12+0"), (1, "6+0")] {
        model.write_box(FORM_MAIN_GAME, BoxControl::Icon(i), BoxWrite::Visible(true));
        model.write_box(FORM_MAIN_GAME, BoxControl::Icon(i), BoxWrite::CostLabel(Some(i)));
        // `Refresh`: "%ld+%ld" as the icon's cost.
        model.write_box(FORM_MAIN_GAME, BoxControl::Icon(i), BoxWrite::Cost(text.into()));
    }
    let size = (1024.0, 768.0);
    for (index, text) in [(CTL_STAT_FIRST, "12+0"), (CTL_STAT_FIRST + 1, "6+0")] {
        assert!(model.visible(ctl(index)), "label {index}");
        assert_eq!(model.label(index), Some(text));
        let [l, t, r, b] = ctl(index).layout_pixels(size);
        assert!(r - l > 10.0 && b - t > 5.0, "label {index}: {:?}", [l, t, r, b]);
    }
    // An unbound label stays hidden; one whose button is hidden again, or a new selection, hides it.
    assert!(!model.visible(ctl(CTL_STAT_FIRST + 2)));
    model.write_box(FORM_MAIN_GAME, BoxControl::Icon(1), BoxWrite::Visible(false));
    assert!(!model.visible(ctl(CTL_STAT_FIRST + 1)));
    model.write_box(FORM_MAIN_GAME, BoxControl::Icon(0), BoxWrite::Reset);
    assert!(!model.visible(ctl(CTL_STAT_FIRST)));
}

/// A building's queued count ("1" on its unit's button) blinked out: the group's `Update` resets every research
/// button's count and adds each queued run back, one model write at a time, while the HUD reads the model from the
/// UI thread whenever it draws. The counts change only when `CopyData` publishes the command faces, and a face
/// copied before a recount cannot put its old count back.
#[test]
fn a_queued_count_never_reads_zero_while_the_group_recounts_it() {
    use crate::hud::status_button::Research;
    let mut panel = HudModel::default();
    let target =
        CommandTarget::Research(Research { technology: TechnologyId::new(42), unit_id: 3, unit_type: ClassId::new(7) });
    panel.bind_command(110, target);
    let count = |panel: &HudModel| panel.command(110).unwrap().queue_count;
    let recount = |panel: &mut HudModel, queued: i32| {
        panel.reset_queued(110);
        if queued > 0 {
            panel.add_queued(110, queued);
        }
    };
    recount(&mut panel, 1);
    panel.finish_commands();
    assert_eq!(count(&panel), 1);
    for _ in 0..3 {
        panel.reset_queued(110);
        assert_eq!(count(&panel), 1, "between the reset and the add");
        panel.add_queued(110, 1);
        assert_eq!(count(&panel), 1);
        // the copy's face, taken before the recount, carries a stale count
        let stale = CommandFace { icon_id: Some(9), queue_count: 0, ..Default::default() };
        panel.publish_command(110, target, stale);
        assert_eq!(count(&panel), 1);
        panel.finish_commands();
        assert_eq!((count(&panel), panel.command(110).unwrap().icon_id), (1, Some(9)));
    }
    recount(&mut panel, 2);
    assert_eq!(count(&panel), 1);
    panel.finish_commands();
    assert_eq!(count(&panel), 2);
    recount(&mut panel, 0);
    panel.finish_commands();
    assert_eq!(count(&panel), 0);
    // a new selection starts at zero, whatever was staged for the old one
    recount(&mut panel, 4);
    panel.clear_commands();
    panel.bind_command(110, target);
    panel.finish_commands();
    assert_eq!(count(&panel), 0);
}

#[test]
fn a_command_reset_keeps_the_previous_panel_drawable_until_the_new_faces_are_ready() {
    use crate::hud::status_button::Research;
    let mut panel = HudModel::default();
    let target =
        CommandTarget::Research(Research { technology: TechnologyId::new(42), unit_id: 3, unit_type: ClassId::new(7) });
    panel.bind_command(110, target);
    panel.shown.insert(110, true);
    panel.copy_command_sprites(78, 228);
    panel.add_queued(110, 1);
    panel.publish_command(110, target, CommandFace { icon_id: Some(7), ..Default::default() });
    panel.finish_commands();
    let check_previous = |panel: &HudModel| {
        let frame = panel.draw_snapshot();
        assert_eq!(frame.shown.get(&110), Some(&true));
        assert!(!frame.shown.contains_key(&111));
        assert_eq!(frame.command_sprite(78), Some(228));
        assert_eq!(frame.command_input(110), Some((target, 0)));
        assert_eq!(
            frame.command(110),
            Some(CommandFace { icon_id: Some(7), disabled: false, queue_count: 1, number: None })
        );
    };
    panel.clear_commands();
    assert_eq!(panel.command_input(110), None);
    panel.shown.insert(110, false);
    panel.shown.insert(111, true);
    panel.shown.insert(69, true);
    check_previous(&panel);
    assert_eq!(panel.draw_snapshot().shown.get(&69), Some(&true));
    // A second reset in the same CopyData must not save a half-built panel.
    panel.clear_commands();
    panel.bind_command(110, target);
    panel.shown.insert(110, true);
    panel.copy_command_sprites(78, 233);
    panel.add_queued(110, 2);
    check_previous(&panel);
    panel.publish_command(110, target, CommandFace { icon_id: Some(8), ..Default::default() });
    panel.finish_commands();
    let frame = panel.draw_snapshot();
    assert_eq!(frame.command_sprite(78), Some(233));
    assert_eq!(
        frame.command(110),
        Some(CommandFace { icon_id: Some(8), disabled: false, queue_count: 2, number: None })
    );

    panel.add_queued(110, 1);
    panel.bind_command(110, CommandTarget::Command(Command::from_button(8)));
    panel.finish_commands();
    assert_eq!(panel.draw_snapshot().command(110), Some(CommandFace::default()));
    panel.clear_commands();
    panel.finish_commands();
    assert_eq!(panel.draw_snapshot().command(110), None);
}
