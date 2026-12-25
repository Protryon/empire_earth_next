//! The HUD model's tests: the status box's side channel and the reads the HUD's host makes.

use super::*;
use crate::hud::main_group::Behavior;
use crate::hud::resource::Resource;
use ee_sim::formations::FormationKind;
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
    m.bar_visuals(Control::MIDDLE_BAR, &mut d);
    assert_eq!((d.icon_index, d.color_code), (None, 3));
    m.box_visuals.bar_icons.insert(Control::MIDDLE_BAR, 12);
    m.box_visuals.bar_colors.insert(Control::MIDDLE_BAR, 2);
    m.bar_visuals(Control::MIDDLE_BAR, &mut d);
    assert_eq!((d.icon_index, d.color_code, d.cur, d.max), (Some(12), 2, 3, 8));
}

#[test]
fn an_improvement_buttons_faces_are_set_one_at_a_time() {
    let mut m = HudModel::default();
    assert_eq!(m.attr_icons(Control::Box(BoxControl::Icon(1))), (None, None));
    m.set_attr_icon(Control::Box(BoxControl::Icon(1)), false, 4);
    assert_eq!(m.attr_icons(Control::Box(BoxControl::Icon(1))), (Some(4), None));
    m.set_attr_icon(Control::Box(BoxControl::Icon(1)), true, 5);
    assert_eq!(m.attr_icons(Control::Box(BoxControl::Icon(1))), (Some(4), Some(5)));
}

#[test]
fn form_slots_keep_independent_lines_and_explicit_clears() {
    let mut model = HudModel::default();
    assert_eq!(model.label(Control::Resource(Resource::Food)), None);
    model.set_label(Control::Resource(Resource::Food), "50".into());
    model.set_label(Control::Resource(Resource::Wood), "10".into());
    model.set_label(Control::Title, "Prehistoric Age".into());
    model.set_label(Control::Resource(Resource::Food), "49".into());
    model.set_label(Control::Title, String::new());
    assert_eq!(model.label(Control::Resource(Resource::Food)), Some("49"));
    assert_eq!(model.label(Control::Resource(Resource::Wood)), Some("10"));
    assert_eq!(model.label(Control::Title), Some(""));
    assert_eq!(model.label(Control::Help), None);
}

#[test]
fn the_status_boxs_names_are_labels_and_its_portrait_is_not() {
    for (control, label) in [
        (BoxControl::Name, true),
        (BoxControl::Civilization, true),
        (BoxControl::ArmorTitle, true),
        (BoxControl::Portrait, false),
    ] {
        assert_eq!(status_label(Control::Box(control)), label);
    }
}

#[test]
fn the_last_two_bars_are_reversed_on_the_form() {
    let bars = [BoxBar::HitPoints, BoxBar::Middle, BoxBar::Third, BoxBar::Fourth];
    assert_eq!(bars.map(|bar| Control::Box(BoxControl::Bar(bar)).number()), [30, 31, 51, 50]);
}

#[test]
fn bar_writes_replace_both_lines_and_enabled_but_preserve_the_selections_icons() {
    let mut model = HudModel::default();
    let mut hp = detail();
    hp.value_top = "+ 2".into();
    hp.value_bottom = "3/8".into();
    model.write_bar(Control::HP_BAR, BarWrite::Range(8));
    model.write_bar(Control::HP_BAR, BarWrite::Value(3));
    model.write_bar(Control::HP_BAR, BarWrite::Line { top: true, text: "+ 2".into() });
    model.write_bar(Control::HP_BAR, BarWrite::Line { top: false, text: "3/8".into() });
    model.box_visuals.bar_icons.insert(Control::HP_BAR, 24);
    model.box_visuals.bar_colors.insert(Control::HP_BAR, 2);
    hp.icon_index = Some(24);
    hp.color_code = 2;
    assert_eq!(model.bar(Control::HP_BAR), Some(hp));
    assert_eq!(model.bar(Control::MIDDLE_BAR), None);
    let mut next = StatusBarDetail { cur: 5, max: 7, value_bottom: "5/7".into(), ..Default::default() };
    model.write_bar(Control::HP_BAR, BarWrite::Range(7));
    model.write_bar(Control::HP_BAR, BarWrite::Value(12));
    assert_eq!(model.bar(Control::HP_BAR).unwrap().cur, 7);
    model.write_bar(Control::HP_BAR, BarWrite::Value(-5));
    assert_eq!(model.bar(Control::HP_BAR).unwrap().cur, 0);
    model.write_bar(Control::HP_BAR, BarWrite::Value(5));
    model.write_bar(Control::HP_BAR, BarWrite::Enabled(false));
    model.write_bar(Control::HP_BAR, BarWrite::Line { top: true, text: String::new() });
    model.write_bar(Control::HP_BAR, BarWrite::Line { top: false, text: "5/7".into() });
    next.icon_index = Some(24);
    next.color_code = 2;
    assert_eq!(model.bar(Control::HP_BAR), Some(next));
    model.box_visuals = BoxVisuals::default();
    assert_eq!(model.bar(Control::HP_BAR), None);
}

#[test]
fn only_the_action_and_research_ranges_own_command_slots() {
    for slot in [78, 86, 110, 205] {
        assert!(Control::from_number(slot).is_command());
    }
    for slot in [42, 77, 87, 109, 206] {
        assert!(!Control::from_number(slot).is_command());
    }
}

#[test]
fn command_copy_updates_the_icon_dither_and_visible_count_together() {
    let mut model = HudModel::default();
    model.bind_command(Control::Research(1), CommandTarget::Command(Command::from_button(7)));
    model.publish_command(
        Control::Research(1),
        CommandTarget::Command(Command::from_button(7)),
        CommandFace { icon_id: Some(7), disabled: false, queue_count: 0, number: None },
    );
    assert_eq!(model.command(Control::Research(1)), Some(CommandFace { icon_id: Some(7), ..Default::default() }));
    // the copy's count is not the group's: only the group's recount, published, changes it
    model.publish_command(
        Control::Research(1),
        CommandTarget::Command(Command::from_button(7)),
        CommandFace { icon_id: Some(7), disabled: true, queue_count: 4, number: None },
    );
    let mut expected = CommandFace { icon_id: Some(7), disabled: true, queue_count: 0, number: None };
    assert_eq!(model.command(Control::Research(1)), Some(expected));
    for count in [2, 0] {
        model.staged_counts.insert(Control::Research(1), count);
        model.finish_commands();
        expected.queue_count = count;
        assert_eq!(model.command(Control::Research(1)), Some(expected));
    }
    model.staged_counts.insert(Control::Research(1), 2);
    model.finish_commands();
    expected.queue_count = 2;
    model.staged_counts.insert(Control::Research(2), 1);
    model.finish_commands();
    assert_eq!(model.command(Control::Research(2)), None);
    model.bind_command(Control::Research(1), CommandTarget::Command(Command::from_button(8)));
    model.publish_command(Control::Research(1), CommandTarget::Command(Command::from_button(7)), expected);
    assert_eq!(model.command(Control::Research(1)), Some(CommandFace::default()));
    model.clear_commands();
    assert_eq!(model.command(Control::Research(1)), None);
}

#[test]
fn bar_writes_preserve_lines_and_independent_upgrade_state() {
    let mut hud = HudModel::default();
    let bars = [BoxBar::HitPoints, BoxBar::Middle, BoxBar::Third, BoxBar::Fourth];
    for (improvement, bar) in
        bars.into_iter().enumerate().filter_map(|(id, bar)| Some((EEImprovementKind::from_id(8 + id as u32)?, bar)))
    {
        let slot = BoxControl::Bar(bar);
        let control = Control::Box(slot);
        assert!(owns_control(control));
        hud.write_box(slot, BoxWrite::Improvement(improvement));
        hud.write_box(slot, BoxWrite::Bar(BarWrite::Line { top: false, text: "3/7".into() }));
        assert!(!hud.bar_line_changed(bar, false, b"3/7"));
        assert!(hud.bar_line_changed(bar, true, b"3/7"));
        assert!(hud.bar_line_changed(bar, false, b"4/7"));
        hud.record_refusal(control, control.number());
    }
    hud.write_box(BoxControl::Bar(BoxBar::Middle), BoxWrite::Bar(BarWrite::Enabled(false)));
    assert_eq!(hud.improvement(Control::MIDDLE_BAR), None);
    for bar in [BoxBar::HitPoints, BoxBar::Fourth, BoxBar::Third] {
        let control = Control::Box(BoxControl::Bar(bar));
        assert_eq!(hud.improvement(control).unwrap().last_message, control.number());
    }
    hud.write_box(BoxControl::Icon(0), BoxWrite::Reset);
    assert!(hud.bar_line_changed(BoxBar::HitPoints, false, b"3/7"));
    assert_eq!(hud.improvement(Control::HP_BAR), None);
}

#[test]
fn improvement_ids_follow_the_writer_and_throttle_by_button_across_selections() {
    use EEImprovementKind::{kImprovementArrowArmor, kImprovementAttack, kImprovementLaserArmor};
    let mut hud = HudModel::default();
    hud.write_box(BoxControl::Icon(0), BoxWrite::Improvement(kImprovementLaserArmor));
    hud.write_box(BoxControl::Icon(8), BoxWrite::Improvement(kImprovementArrowArmor));
    assert_eq!(improvement_slot(Control::Box(BoxControl::Icon(9))), None);
    hud.record_refusal(Control::Box(BoxControl::Icon(0)), 500);
    assert_eq!(
        hud.improvement(Control::Box(BoxControl::Icon(0))),
        Some(Improvement { attribute: kImprovementLaserArmor, last_message: 500 })
    );
    assert_eq!(
        hud.improvement(Control::Box(BoxControl::Icon(8))),
        Some(Improvement { attribute: kImprovementArrowArmor, last_message: 0 })
    );
    for control in [68, 70, 78, u32::MAX] {
        assert_eq!(hud.improvement(Control::from_number(control)), None);
    }
    hud.box_visuals = BoxVisuals::default();
    assert_eq!(hud.improvement(Control::Box(BoxControl::Icon(0))), None);
    hud.write_box(BoxControl::Icon(0), BoxWrite::Improvement(kImprovementAttack));
    assert_eq!(
        hud.improvement(Control::Box(BoxControl::Icon(0))),
        Some(Improvement { attribute: kImprovementAttack, last_message: 500 })
    );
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
    model.bind_command(Control::Research(1), citizen);
    model.bind_command(Control::Action(0), CommandTarget::Command(Command::from_button(3)));
    model.bind_command(Control::Box(BoxControl::Icon(8)), citizen);
    assert_eq!(model.command_input(Control::Research(1)), Some((citizen, 0)));
    assert_eq!(model.command_input(Control::Action(0)), Some((CommandTarget::Command(Command::from_button(3)), 0)));
    assert_eq!(model.command_input(Control::Box(BoxControl::Icon(8))), None);
    model.command_refused(Control::Research(1), 33);
    model.clear_commands();
    assert_eq!(model.command_input(Control::Action(0)), None);
    assert_eq!(model.command_input(Control::Research(1)), None);
    model.bind_command(Control::Research(1), citizen);
    assert_eq!(model.command_input(Control::Research(1)), Some((citizen, 33)));
}

#[test]
fn hud_layout_matches_the_game_tables_and_preserves_individual_visibility_across_group_changes() {
    use crate::iced_ui::hud::*;
    let db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    assert_eq!(db.initial_label(Control::Resource(Resource::Food), |_| unreachable!()), "0");
    assert_eq!(db.initial_label(Control::Box(BoxControl::Label(0)), |id| id.to_string()), "30419");
    assert_eq!(db.initial_label(Control::Action(0), |_| unreachable!()), "");
    let size = (1023.0, 639.0);
    let ctl = |control| db.controls.iter().find(|c| c.control == control).unwrap();
    let bg = db.backgrounds.iter().find(|bg| bg.id == Background::UnitInfo).unwrap();
    let mut model = HudModel::default();
    assert!(crate::iced_ui::hud_model::owns_control(Control::DialogPortrait));
    assert!(crate::iced_ui::hud_model::owns_control(Control::DialogMessage));
    assert!(!model.visible(ctl(Control::DialogMessage)));
    assert!(!ctl(Control::DialogMessage).blocks_world_clicks);
    assert!(!model.visible(ctl(Control::DialogPortrait)));
    model.set_dialog_portrait(31);
    model.clear_commands();
    assert!(model.visible(ctl(Control::DialogPortrait)));
    assert_eq!(model.command(Control::DialogPortrait).unwrap().icon_id, Some(31));
    model.set_dialog_portrait(-1);
    assert!(!model.visible(ctl(Control::DialogPortrait)));
    assert_eq!(model.command(Control::DialogPortrait).unwrap().icon_id, None);
    assert!(!model.background_visible(bg));
    model.backgrounds.insert(bg.id, true);
    assert!(model.background_visible(bg));
    assert_eq!(layout_pixels(bg.rect_frac, size), [0.0, 461.0, 173.0, 602.0]);
    assert_eq!(ctl(Control::Diplomacy).layout_pixels(size), [48.0, 0.0, 87.0, 17.0]);
    assert_eq!(ctl(Control::HP_BAR).layout_pixels(size), [56.0, 496.0, 152.0, 529.0]);
    assert_eq!(ctl(Control::Box(BoxControl::Icon(0))).layout_pixels(size), [6.0, 532.0, 54.0, 565.0]);
    assert!(model.visible(ctl(Control::Diplomacy)));
    assert!(!model.visible(ctl(Control::Help)));
    model.shown.insert(Control::Help, true);
    assert!(!model.visible(ctl(Control::Help)));
    assert_eq!(model.label(Control::Help), None);
    assert!(!model.visible(ctl(Control::Action(0))));
    assert!(!model.visible(ctl(Control::Behavior(Behavior::StandGround))));
    model.shown.insert(Control::Action(0), true);
    assert!(model.visible(ctl(Control::Action(0))));
    assert!(model.group_enabled(1));
    for group in [2, 8, 9] {
        assert!(!model.group_enabled(group));
        let mut item = ctl(Control::Action(0)).clone();
        item.group = group;
        assert!(!model.visible(&item));
        model.groups.insert(group, true);
        assert!(model.visible(&item));
        model.groups.insert(group, false);
        assert!(!model.visible(&item));
    }
    model.groups.insert(1, false);
    assert!(!model.group_enabled(1));
    assert!(!model.visible(ctl(Control::Action(0))));
    model.groups.insert(1, true);
    assert!(model.visible(ctl(Control::Action(0))));
    assert!(!model.visible(ctl(Control::Action(1))));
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
        assert_eq!(Control::Box(control).number(), index);
        assert_eq!(Control::from_number(index), Control::Box(control));
    }
    // An icon or a label past the nine is no control: a write to it changes nothing.
    let mut model = HudModel::default();
    for control in [BoxControl::Icon(9), BoxControl::Label(9)] {
        model.write_box(control, BoxWrite::Visible(true));
    }
    assert!(model.shown.is_empty());
}

#[test]
fn box_changes_reach_the_boxs_own_controls_and_a_reset_clears_them() {
    let mut model = HudModel::default();
    let writes = [
        (BoxControl::Icon(0), BoxWrite::Improvement(EEImprovementKind::kImprovementMissileArmor)),
        (BoxControl::Icon(0), BoxWrite::Icon { pressed: false, cell: 10 }),
        (BoxControl::Icon(0), BoxWrite::Icon { pressed: true, cell: 11 }),
        (BoxControl::Bar(BoxBar::HitPoints), BoxWrite::Bar(BarWrite::Range(50))),
        (BoxControl::Bar(BoxBar::HitPoints), BoxWrite::Bar(BarWrite::Value(44))),
        (BoxControl::Bar(BoxBar::HitPoints), BoxWrite::BarIcon(24)),
        (BoxControl::Bar(BoxBar::HitPoints), BoxWrite::BarColor(2)),
        (BoxControl::Bar(BoxBar::Middle), BoxWrite::Help(700)),
        (BoxControl::Portrait, BoxWrite::Visible(true)),
    ];
    for (slot, write) in writes {
        model.write_box(slot, write);
    }
    assert_eq!(model.attr_icons(Control::Box(BoxControl::Icon(0))), (Some(10), Some(11)));
    assert_eq!(
        model.improvement(Control::Box(BoxControl::Icon(0))).unwrap().attribute,
        EEImprovementKind::kImprovementMissileArmor
    );
    let bar = model.bar(Control::HP_BAR).unwrap();
    assert_eq!((bar.cur, bar.max, bar.icon_index, bar.color_code), (44, 50, Some(24), 2));
    assert_eq!(model.help_ids.get(&Control::MIDDLE_BAR), Some(&700));
    assert_eq!(model.shown.get(&Control::PORTRAIT), Some(&true));
    model.write_box(BoxControl::Icon(0), BoxWrite::Reset);
    assert_eq!(model.box_visuals, BoxVisuals::default());
}

#[test]
fn skip_model_owned_hud_labels_on_the_world_input_form() {
    use crate::iced_ui::hud::*;
    for slot in (6..=11).chain(32..=41).chain([24, 25, 43, 100]).map(Control::from_number) {
        assert!(fixed_label(slot));
        assert!(crate::iced_ui::hud_model::owns_control(slot));
    }
    for slot in (12..=23).chain([108]).map(Control::from_number) {
        assert!(fits_text(slot));
        assert!(crate::iced_ui::hud_model::owns_control(slot));
    }
    for slot in [95, 96, 97, 98, 99, 222, 224, 254].map(Control::from_number) {
        assert!(crate::iced_ui::hud_model::owns_control(slot));
    }
    assert!(crate::iced_ui::hud_model::owns_control(Control::MiniMap));
    assert!(crate::iced_ui::hud_model::owns_control(Control::SelectUnits));
    assert!(crate::iced_ui::hud_model::owns_control(Control::CommandUnits));
}

#[test]
fn upgrade_costs_follow_bindings_and_do_not_leak_to_a_new_selection() {
    use crate::iced_ui::hud::*;
    let mut model = HudModel::default();
    for i in 0..Control::ICONS {
        model.write_box(BoxControl::Icon(i), BoxWrite::CostLabel(Some(i)));
        model.write_box(BoxControl::Icon(i), BoxWrite::Cost(i.to_string()));
    }
    for i in 0..Control::ICONS {
        assert_eq!(model.label(Control::Box(BoxControl::Label(i))), Some(i.to_string().as_str()));
    }
    model.write_box(BoxControl::Icon(0), BoxWrite::CostLabel(None));
    model.write_box(BoxControl::Icon(0), BoxWrite::Cost("detached".into()));
    assert_eq!(model.label(Control::Box(BoxControl::Label(0))), Some("0"));
    model.write_box(BoxControl::Icon(0), BoxWrite::Reset);
    model.write_box(BoxControl::Icon(1), BoxWrite::Cost("stale".into()));
    assert_eq!(model.label(Control::Box(BoxControl::Label(1))), Some("1"));
}

#[test]
fn choosing_a_behavior_or_formation_updates_only_the_selected_commands_sprites() {
    let mut model = HudModel::default();
    model.copy_command_sprites(Control::Action(0), Control::Behavior(Behavior::StandGround));
    model.copy_command_sprites(Control::Action(8), Control::Formation(FormationKind::from_id(0).unwrap()));
    model.copy_command_sprites(Control::Action(0), Control::Behavior(Behavior::Guard));
    model.copy_command_sprites(Control::Action(8), Control::Formation(FormationKind::OutwardCircle));
    model.copy_command_sprites(Control::Action(0), Control::CivBuilderAlert);
    model.copy_command_sprites(Control::Research(0), Control::Behavior(Behavior::Scout));
    assert_eq!(model.command_sprite(Control::Action(0)), Some(Control::Behavior(Behavior::Guard)));
    assert_eq!(model.command_sprite(Control::Action(8)), Some(Control::Formation(FormationKind::OutwardCircle)));
    assert_eq!(model.command_sprite(Control::Research(0)), None);
    model.clear_commands();
    assert_eq!(model.command_sprite(Control::Action(0)), None);
    assert_eq!(model.command_sprite(Control::Action(8)), None);
}

#[test]
fn restarting_an_active_blink_preserves_the_poll_and_stopping_does_not_force_visibility() {
    let mut model = HudModel::default();
    model.set_blink(Control::CivBuilderAlert, true, 42);
    model.set_blink(Control::CivBuilderAlert, true, 70);
    assert_eq!(model.shown.get(&Control::CivBuilderAlert), Some(&true));
    assert_eq!(model.blinking.get(&Control::CivBuilderAlert), Some(&42));
    model.shown.insert(Control::CivBuilderAlert, false);
    model.set_blink(Control::CivBuilderAlert, false, 90);
    assert_eq!(model.shown.get(&Control::CivBuilderAlert), Some(&false));
    assert_eq!(model.blinking.get(&Control::CivBuilderAlert), None);
}

#[test]
fn fixture_orders_require_a_bound_command_and_a_visible_widget() {
    let mut hud = HudModel::default();
    let probes = [ee_iced::Probed {
        key: "hud_cmd_2",
        label: String::new(),
        bounds: iced_core::Rectangle { x: 120.0, y: 60.0, width: 40.0, height: 30.0 },
    }];
    assert_eq!(hud.fixture_command_center(Command::Patrol, &probes), None);
    hud.bind_command(Control::Action(0), CommandTarget::Command(Command::from_button(18)));
    assert_eq!(hud.fixture_command_center(Command::Patrol, &probes), None);
    hud.bind_command(Control::Action(1), CommandTarget::Command(Command::from_button(18)));
    assert_eq!(hud.fixture_command_center(Command::Patrol, &probes), Some((140.0, 75.0)));
    assert_eq!(hud.fixture_command_center(Command::AttackGround, &probes), None);
    hud.clear_commands();
    assert_eq!(hud.fixture_command_center(Command::Patrol, &probes), None);
}

#[test]
fn unit_panel_blocks_world_clicks_only_inside_visible_inclusive_edges() {
    use crate::iced_ui::hud::Form11Db;
    let mut model = super::HudModel::default();
    let db = Form11Db::builtin();
    let size = (999.0, 999.0);
    assert!(!model.unit_info_contains(&db, size, 0.0, 721.0));
    model.backgrounds.insert(Background::UnitInfo, true);
    assert!(model.unit_info_contains(&db, size, 0.0, 721.0));
    assert!(model.unit_info_contains(&db, size, 169.0, 941.0));
    assert!(!model.unit_info_contains(&db, size, 170.0, 941.0));
    assert!(!model.unit_info_contains(&db, size, 169.0, 942.0));
    assert!(!model.unit_info_contains(&db, size, 0.0, 720.0));
}

#[test]
fn hidden_error_log_keeps_only_the_latest_diagnostic_without_a_control() {
    assert!(crate::iced_ui::hud_model::owns_control(Control::ErrorLog));
    let mut model = HudModel::default();
    model.set_label(Control::ErrorLog, "failed".into());
    model.set_label(Control::ErrorLog, "checksum mismatch".into());
    assert_eq!(model.label(Control::ErrorLog), Some("checksum mismatch"));
    assert_eq!(HudModel::default().label(Control::ErrorLog), None);
}

#[test]
fn command_counts_and_keyboard_releases_follow_the_current_selection() {
    use crate::hud::status_button::Research;
    let mut panel = HudModel::default();
    let unit =
        CommandTarget::Research(Research { technology: TechnologyId::new(42), unit_id: 3, unit_type: ClassId::new(7) });
    for slot in Control::actions().chain(Control::researches()) {
        assert!(crate::iced_ui::hud_model::owns_control(slot));
    }
    panel.bind_command(Control::Action(0), CommandTarget::Command(Command::from_button(3)));
    panel.bind_command(Control::Research(0), unit);
    assert_eq!(panel.research_technology(Control::Action(0)), None);
    assert_eq!(panel.research_technology(Control::Research(0)), Some(TechnologyId::new(42)));
    for amount in [1, 2] {
        panel.add_queued(Control::Research(0), amount);
    }
    panel.finish_commands();
    assert_eq!(panel.command(Control::Research(0)).unwrap().queue_count, 3);
    // a mod's number is the button's until the next count, and stays when its picture changes
    panel.reset_queued(Control::Research(0));
    panel.staged_numbers.insert(Control::Research(0), 0);
    panel.finish_commands();
    panel.publish_command(Control::Research(0), unit, CommandFace { icon_id: Some(7), ..Default::default() });
    assert_eq!(panel.command(Control::Research(0)).unwrap().number, Some(0));
    panel.reset_queued(Control::Research(0));
    panel.finish_commands();
    assert_eq!(panel.command(Control::Research(0)).unwrap(), CommandFace { icon_id: Some(7), ..Default::default() });
    assert!(!panel.command_key(Control::Research(0), true));
    assert!(panel.command_key(Control::Research(0), false));
    assert!(!panel.command_key(Control::Research(0), false));
    assert!(!panel.command_key(Control::Research(0), true));
    panel.clear_commands();
    assert_eq!(panel.research_technology(Control::Research(0)), None);
    panel.bind_command(Control::Research(0), unit);
    assert!(!panel.command_key(Control::Research(0), false));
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
    let ctl = |control| db.controls.iter().find(|c| c.control == control).unwrap();
    let mut model = HudModel::default();
    // `Fill`: every icon and label hidden, then attack (icon 0) and range (icon 1) shown and bound to labels 0, 1.
    for i in 0..Control::ICONS {
        model.write_box(BoxControl::Icon(i), BoxWrite::Visible(false));
        model.write_box(BoxControl::Label(i), BoxWrite::Visible(false));
    }
    for (i, text) in [(0, "12+0"), (1, "6+0")] {
        model.write_box(BoxControl::Icon(i), BoxWrite::Visible(true));
        model.write_box(BoxControl::Icon(i), BoxWrite::CostLabel(Some(i)));
        // `Refresh`: "%ld+%ld" as the icon's cost.
        model.write_box(BoxControl::Icon(i), BoxWrite::Cost(text.into()));
    }
    let size = (1024.0, 768.0);
    for (index, text) in [(Control::Box(BoxControl::Label(0)), "12+0"), (Control::Box(BoxControl::Label(1)), "6+0")] {
        assert!(model.visible(ctl(index)), "label {index:?}");
        assert_eq!(model.label(index), Some(text));
        let [l, t, r, b] = ctl(index).layout_pixels(size);
        assert!(r - l > 10.0 && b - t > 5.0, "label {index:?}: {:?}", [l, t, r, b]);
    }
    // An unbound label stays hidden; one whose button is hidden again, or a new selection, hides it.
    assert!(!model.visible(ctl(Control::Box(BoxControl::Label(2)))));
    model.write_box(BoxControl::Icon(1), BoxWrite::Visible(false));
    assert!(!model.visible(ctl(Control::Box(BoxControl::Label(1)))));
    model.write_box(BoxControl::Icon(0), BoxWrite::Reset);
    assert!(!model.visible(ctl(Control::Box(BoxControl::Label(0)))));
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
    panel.bind_command(Control::Research(0), target);
    let count = |panel: &HudModel| panel.command(Control::Research(0)).unwrap().queue_count;
    let recount = |panel: &mut HudModel, queued: i32| {
        panel.reset_queued(Control::Research(0));
        if queued > 0 {
            panel.add_queued(Control::Research(0), queued);
        }
    };
    recount(&mut panel, 1);
    panel.finish_commands();
    assert_eq!(count(&panel), 1);
    for _ in 0..3 {
        panel.reset_queued(Control::Research(0));
        assert_eq!(count(&panel), 1, "between the reset and the add");
        panel.add_queued(Control::Research(0), 1);
        assert_eq!(count(&panel), 1);
        // the copy's face, taken before the recount, carries a stale count
        let stale = CommandFace { icon_id: Some(9), queue_count: 0, ..Default::default() };
        panel.publish_command(Control::Research(0), target, stale);
        assert_eq!(count(&panel), 1);
        panel.finish_commands();
        assert_eq!((count(&panel), panel.command(Control::Research(0)).unwrap().icon_id), (1, Some(9)));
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
    panel.bind_command(Control::Research(0), target);
    panel.finish_commands();
    assert_eq!(count(&panel), 0);
}

#[test]
fn a_command_reset_keeps_the_previous_panel_drawable_until_the_new_faces_are_ready() {
    use crate::hud::status_button::Research;
    let mut panel = HudModel::default();
    let target =
        CommandTarget::Research(Research { technology: TechnologyId::new(42), unit_id: 3, unit_type: ClassId::new(7) });
    panel.bind_command(Control::Research(0), target);
    panel.shown.insert(Control::Research(0), true);
    panel.copy_command_sprites(Control::Action(0), Control::Behavior(Behavior::StandGround));
    panel.add_queued(Control::Research(0), 1);
    panel.publish_command(Control::Research(0), target, CommandFace { icon_id: Some(7), ..Default::default() });
    panel.finish_commands();
    let check_previous = |panel: &HudModel| {
        let frame = panel.draw_snapshot();
        assert_eq!(frame.shown.get(&Control::Research(0)), Some(&true));
        assert!(!frame.shown.contains_key(&Control::Research(1)));
        assert_eq!(frame.command_sprite(Control::Action(0)), Some(Control::Behavior(Behavior::StandGround)));
        assert_eq!(frame.command_input(Control::Research(0)), Some((target, 0)));
        assert_eq!(
            frame.command(Control::Research(0)),
            Some(CommandFace { icon_id: Some(7), disabled: false, queue_count: 1, number: None })
        );
    };
    panel.clear_commands();
    assert_eq!(panel.command_input(Control::Research(0)), None);
    panel.shown.insert(Control::Research(0), false);
    panel.shown.insert(Control::Research(1), true);
    panel.shown.insert(Control::Box(BoxControl::Icon(0)), true);
    check_previous(&panel);
    assert_eq!(panel.draw_snapshot().shown.get(&Control::Box(BoxControl::Icon(0))), Some(&true));
    // A second reset in the same CopyData must not save a half-built panel.
    panel.clear_commands();
    panel.bind_command(Control::Research(0), target);
    panel.shown.insert(Control::Research(0), true);
    panel.copy_command_sprites(Control::Action(0), Control::Behavior(Behavior::Guard));
    panel.add_queued(Control::Research(0), 2);
    check_previous(&panel);
    panel.publish_command(Control::Research(0), target, CommandFace { icon_id: Some(8), ..Default::default() });
    panel.finish_commands();
    let frame = panel.draw_snapshot();
    assert_eq!(frame.command_sprite(Control::Action(0)), Some(Control::Behavior(Behavior::Guard)));
    assert_eq!(
        frame.command(Control::Research(0)),
        Some(CommandFace { icon_id: Some(8), disabled: false, queue_count: 2, number: None })
    );

    panel.add_queued(Control::Research(0), 1);
    panel.bind_command(Control::Research(0), CommandTarget::Command(Command::from_button(8)));
    panel.finish_commands();
    assert_eq!(panel.draw_snapshot().command(Control::Research(0)), Some(CommandFace::default()));
    panel.clear_commands();
    panel.finish_commands();
    assert_eq!(panel.draw_snapshot().command(Control::Research(0)), None);
}
