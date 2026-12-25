//! The settings form's model: its controls behave as the toolkit's did where the form's logic relies on it.

use super::*;
use crate::menu::settings_ids::SettingsId as Id;

/// A few of form 5's controls as their rows make them: the music quality radios (27..29, the first checked) beside a
/// label, a check box, two sliders (one with a label), a combo box with three lines and a list box.
fn model() -> SettingsControls {
    let spec = |index: u32, kind: Kind| ControlSpec { index, kind, visible: true, ..ControlSpec::default() };
    let mut m = SettingsControls::default();
    m.build(vec![
        spec(26, Kind::Other),
        ControlSpec {
            checked: true,
            events: vec![(Trigger::Checked, SettingsEvent::MusicQuality)],
            ..spec(27, Kind::Radio)
        },
        ControlSpec { events: vec![(Trigger::Checked, SettingsEvent::MusicQuality)], ..spec(28, Kind::Radio) },
        ControlSpec { events: vec![(Trigger::Checked, SettingsEvent::MusicQuality)], ..spec(29, Kind::Radio) },
        spec(30, Kind::Other),
        ControlSpec {
            events: vec![
                (Trigger::Checked, SettingsEvent::DetailChanged),
                (Trigger::Unchecked, SettingsEvent::DetailChanged),
            ],
            ..spec(86, Kind::Check)
        },
        ControlSpec {
            range: 100,
            events: vec![(Trigger::Range, SettingsEvent::MusicVolume)],
            ..spec(25, Kind::Slider { min: 0, max: 100 })
        },
        ControlSpec { range: 10, ..spec(91, Kind::Slider { min: 0, max: 20 }) },
        ControlSpec { lines: vec![b"Off".to_vec()], ..spec(92, Kind::Other) },
        ControlSpec { lines: vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()], ..spec(123, Kind::Combo) },
        spec(8, Kind::List),
    ]);
    m
}

fn fired(m: &mut SettingsControls) -> Vec<(SettingsEvent, Id)> {
    m.fired.drain(..).collect()
}

#[test]
fn controls_start_as_their_rows_make_them() {
    let mut m = model();
    assert!(m.built);
    assert!(m.control(Id::ReverbOn).checked && !m.control(Id::ReverbOff).checked);
    assert_eq!(
        (m.control(Id::MusicVolume).range, m.control(Id::AutosaveMinutesLabel).text.clone()),
        (100, b"Off".to_vec())
    );
    assert_eq!(m.combo_selection(Id::Quality), None);
    assert_eq!(m.list_selection(Id::RenderingList), None);
}

#[test]
fn a_radio_unchecks_its_checked_neighbour_and_fires() {
    let mut m = model();
    m.check_radio(Id::MusicOff);
    assert!(!m.control(Id::ReverbOn).checked && m.control(Id::MusicOff).checked);
    // 27's unchecked trigger has no event; 29's checked one does
    assert_eq!(fired(&mut m), [(SettingsEvent::MusicQuality, Id::MusicOff)]);
    // checking it again: nothing
    m.check_radio(Id::MusicOff);
    assert!(m.fired.is_empty());
    // the neighbour after, not across the label at 30
    m.check_radio(Id::ReverbOff);
    assert_eq!((m.control(Id::ReverbOff).checked, m.control(Id::MusicOff).checked), (true, false));
}

#[test]
fn a_check_box_set_fires_either_way() {
    let mut m = model();
    m.set_checked(Id::Shadows, true);
    m.set_checked(Id::Shadows, true);
    m.set_checked(Id::Shadows, false);
    assert_eq!(
        fired(&mut m),
        [
            (SettingsEvent::DetailChanged, Id::Shadows),
            (SettingsEvent::DetailChanged, Id::Shadows),
            (SettingsEvent::DetailChanged, Id::Shadows)
        ]
    );
    // a person's click fires only on a change
    m.act(Id::Shadows, SettingsAct::Check(false));
    assert!(m.fired.is_empty());
}

#[test]
fn a_slider_clamps_labels_and_fires_on_a_change() {
    let mut m = model();
    m.set_range(Id::MusicVolume, 140);
    assert_eq!((m.control(Id::MusicVolume).range, fired(&mut m)), (100, vec![]));
    m.set_range(Id::MusicVolume, 40);
    assert_eq!(
        (m.control(Id::MusicVolume).range, fired(&mut m)),
        (40, vec![(SettingsEvent::MusicVolume, Id::MusicVolume)])
    );
    m.set_slider_label(Id::AutosaveMinutes, Id::AutosaveMinutesLabel, Some(b"Off".to_vec()));
    m.set_range(Id::AutosaveMinutes, 7);
    assert_eq!(m.control(Id::AutosaveMinutesLabel).text, b"7");
    m.set_range(Id::AutosaveMinutes, 0);
    assert_eq!(m.control(Id::AutosaveMinutesLabel).text, b"Off");
    // the event's entity's value
    m.entity = Some(Id::MusicVolume);
    assert_eq!(m.entity_range(), 40);
}

#[test]
fn combo_and_list_selections_as_the_toolkit() {
    let mut m = model();
    m.set_trigger(Id::Quality, Trigger::Selection, SettingsEvent::QualityPicked);
    m.pick(Id::Quality, 5);
    assert!(m.fired.is_empty());
    m.pick(Id::Quality, 1);
    m.pick(Id::Quality, 1);
    assert_eq!(
        (m.combo_selection(Id::Quality), fired(&mut m)),
        (Some(1), vec![(SettingsEvent::QualityPicked, Id::Quality), (SettingsEvent::QualityPicked, Id::Quality)])
    );
    // a list's select: past the end the last line, no event; no lines: no selection to report
    m.list_select(Id::RenderingList, 3);
    assert_eq!(m.list_selection(Id::RenderingList), None);
    m.control(Id::RenderingList).append(b"x");
    m.control(Id::RenderingList).append(b"y");
    m.list_select(Id::RenderingList, 9);
    assert_eq!((m.list_selection(Id::RenderingList), m.fired.len()), (Some(1), 0));
    // an insert before the selection keeps it on its line; clearing loses it
    m.control(Id::RenderingList).insert(0, b"w");
    assert_eq!(m.list_selection(Id::RenderingList), Some(2));
    m.clear(Id::RenderingList);
    assert_eq!(m.list_selection(Id::RenderingList), None);
}

#[test]
fn the_fixture_sees_combos_checks_and_sliders() {
    let mut m = model();
    m.pick(Id::Quality, 2);
    let view = m.fixture_view();
    assert!(view.combos.contains(&(123, Some(2), vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()])));
    assert!(view.checks.contains(&(27, true)) && view.checks.contains(&(86, false)));
    assert!(view.ranges.contains(&(25, 100)) && view.ranges.contains(&(91, 10)));
    // a button's click fires its button-up trigger
    m.set_trigger(Id::Ok, Trigger::ButtonUp, SettingsEvent::AcceptInMenu);
    m.act(Id::Ok, SettingsAct::Click);
    assert_eq!(fired(&mut m), [(SettingsEvent::AcceptInMenu, Id::Ok)]);
}

#[test]
fn row_kinds() {
    assert_eq!(kind_of(17, 1..=100), Kind::Slider { min: 1, max: 100 });
    assert_eq!((kind_of(2, 0..=0), kind_of(11, 0..=0), kind_of(4, 0..=0)), (Kind::Check, Kind::Radio, Kind::Combo));
    assert_eq!((kind_of(9, 0..=0), kind_of(15, 0..=0), kind_of(12, 0..=0)), (Kind::List, Kind::Other, Kind::Other));
}

#[test]
fn the_form_as_its_rows_and_the_port_make_it() {
    let db = crate::iced_ui::ui_db::UiDb::repo();
    let mut m = SettingsControls::default();
    m.build(specs(&db, &mut |id| format!("S{id}").into_bytes()));
    // the music quality radios (the first checked), their checked event; a slider's range and start
    assert_eq!(
        (m.control(Id::ReverbOn).kind, m.control(Id::ReverbOn).checked, m.control(Id::ReverbOff).checked),
        (Kind::Radio, true, false)
    );
    assert_eq!(m.control(Id::ReverbOn).triggers.get(&Trigger::Checked), Some(&SettingsEvent::MusicQuality));
    assert_eq!(
        (m.control(Id::SideScroll).kind, m.control(Id::SideScroll).range),
        (Kind::Slider { min: 150, max: 600 }, 200)
    );
    assert_eq!(m.control(Id::MusicVolume).triggers.get(&Trigger::Range), Some(&SettingsEvent::MusicVolume));
    // hidden rows, start checks
    assert!(!m.control(Id::AllowZoom).visible && m.control(Id::ShowBlood).checked);
    // the port's controls: a combo's lines are its strings, a slider and a check box copy their templates
    assert_eq!(m.control(Id::WindowMode).lines, [b"S33110".to_vec(), b"S33111".to_vec()]);
    assert_eq!((m.control(Id::TextureResolution).lines.len(), m.control(Id::Quality).lines.len()), (3, 6));
    assert_eq!(
        (m.control(Id::MasterVolume).kind, m.control(Id::MasterVolume).range),
        (Kind::Slider { min: 0, max: 100 }, 100)
    );
    assert_eq!((m.control(Id::MuteInBackground).kind, m.control(Id::MuteInBackground).checked), (Kind::Check, true));
    assert_eq!(m.controls[&119].text, b"S33147");
    assert!(m.control(Id::MasterVolume).triggers.is_empty());
}

#[test]
fn the_form_has_its_music_again_after_a_game_that_ended_under_it() {
    let mut m = SettingsControls { open_event: Some(SettingsEvent::OpenInGame), ..Default::default() };
    assert_eq!((m.opening(), &m.music[..]), (Some(SettingsEvent::OpenInGame), FORM_MUSIC));
    // the open event silences it in a game; neither Cancel nor OK follows
    m.music.clear();
    m.open_event = Some(SettingsEvent::OpenInMenu);
    assert_eq!((m.opening(), &m.music[..]), (Some(SettingsEvent::OpenInMenu), FORM_MUSIC));
}

#[test]
fn reopening_preserves_device_order_only_in_the_existing_model() {
    let mut settings = model();
    settings.form.output_devices = vec![b"Desk".to_vec(), b"Headset".to_vec()];
    settings.form.in_game = true;
    settings.open_event = Some(SettingsEvent::OpenInMenu);
    assert_eq!(settings.opening(), Some(SettingsEvent::OpenInMenu));
    assert_eq!(settings.form.output_devices, [b"Desk".to_vec(), b"Headset".to_vec()]);
    let fresh = model();
    assert!(!fresh.form.in_game);
    assert!(fresh.form.output_devices.is_empty());
}
