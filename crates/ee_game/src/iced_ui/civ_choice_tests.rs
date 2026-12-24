//! Unit tests (Levels 1–3) for the iced Predefined Civilization Choice screen (form 35, `predefined_civ_form`).

use super::*;
use crate::civilization::civ_list::tests::{heading, upgrade};
use iced_core::{Settings, Theme};
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

struct FakeCivChoiceHost {
    show_cancel: bool,
    loading: Option<String>,
    civs: Vec<CivilizationLine>,
    selected: Option<usize>,
    stats: Vec<UpgradeLine>,
    power_levels: Vec<u32>,
}

impl CivChoiceUiHost for FakeCivChoiceHost {
    fn string(&mut self, id: u32) -> String {
        if id == ee_base::string_ids::IDS_SPECIAL_POWERS {
            "Special Powers".into()
        } else {
            format!("S{id}")
        }
    }

    fn civ_list(&mut self) -> (Vec<CivilizationLine>, Option<usize>) {
        (self.civs.clone(), self.selected)
    }

    fn stats_list(&mut self) -> Vec<UpgradeLine> {
        self.stats.clone()
    }

    fn is_power_level(&mut self, level: u32) -> bool {
        self.power_levels.contains(&level)
    }

    fn is_visible(&mut self, control: Control) -> bool {
        match control {
            Control::Cancel => self.show_cancel,
            Control::Loading => self.loading.is_some(),
            _ => true,
        }
    }

    fn label_text(&mut self, control: Control) -> String {
        match control {
            Control::Loading => self.loading.clone().unwrap_or_default(),
            _ => String::new(),
        }
    }
}

fn sample_snapshot(selected: Option<usize>, show_cancel: bool) -> Snapshot {
    Snapshot {
        title: "Choose Your Civilization".into(),
        ok_label: "OK".into(),
        cancel_label: "Cancel".into(),
        show_cancel,
        loading_text: None,
        civs: vec![
            ListRow::Header { text: "Prehistoric to Dark Ages".into(), bold: false },
            ListRow::Item { line: 1, text: "         Ancient Greece".into() },
            ListRow::Item { line: 2, text: "         Babylon".into() },
            ListRow::Header { text: "Middle Ages to Industrial Age".into(), bold: false },
            ListRow::Item { line: 4, text: "         England".into() },
        ],
        selected,
        stats: vec![
            ListRow::Header { text: "Special Powers".into(), bold: true },
            ListRow::Item { line: 1, text: "       Flaming Arrows (Epochs: 3-7)".into() },
            ListRow::Header { text: "Cavalry - Spear (Melee)".into(), bold: false },
            ListRow::Item { line: 3, text: "       25% Attack".into() },
            ListRow::Item { line: 4, text: "       20% Hit Points".into() },
        ],
    }
}

fn simulator(s: &CivChoiceScreen) -> Simulator<'_, Message, Theme, Cpu> {
    Simulator::with_size(Settings::default(), SIZE, s.view::<Cpu>(SIZE))
}

// ---- Level 1: Logic

#[test]
fn update_dispatches_select_ok_and_cancel() {
    theme::load_test_fonts();
    let mut s = CivChoiceScreen::new(Assets::synthetic(), sample_snapshot(Some(1), true));
    assert_eq!(s.update(Message::SelectCiv(0)), None, "header line must not be selectable");
    assert_eq!(s.update(Message::SelectCiv(2)), Some(Action::SelectCiv(2)));
    assert_eq!(s.selected(), Some(2));
    assert_eq!(s.update(Message::SelectCiv(99)), None);
    assert_eq!(s.update(Message::Ok), Some(Action::Event(CivChoiceEvent::Ok)));
    assert_eq!(s.update(Message::Cancel), Some(Action::Event(CivChoiceEvent::Cancel)));
}

#[test]
fn snapshot_read_reads_civs_stats_and_optional_loading() {
    let mut host = FakeCivChoiceHost {
        show_cancel: true,
        loading: Some("Please wait...".into()),
        civs: vec![
            CivilizationLine::Era(b"Prehistoric to Dark Ages".to_vec()),
            CivilizationLine::Civilization(b"Ancient Greece".to_vec()),
            CivilizationLine::Civilization(b"Babylon".to_vec()),
        ],
        selected: Some(2),
        stats: vec![
            heading("Special Powers", 0),
            upgrade("Special Powers", "Flaming Arrows (Epochs: 3-7)", 100, 7, 0, "100%"),
            heading("Cavalry", 1),
            upgrade("Cavalry", "Attack", 25, 65538, 1, "25%"),
        ],
        power_levels: vec![7],
    };
    let snap = Snapshot::read(&mut host);
    assert_eq!(snap.title, "S31841");
    assert_eq!(snap.ok_label, "S7021");
    assert_eq!(snap.cancel_label, "S6023");
    assert!(snap.show_cancel);
    assert_eq!(snap.loading_text.as_deref(), Some("Please wait..."));
    assert_eq!(
        snap.civs,
        vec![
            ListRow::Header { text: "Prehistoric to Dark Ages".into(), bold: false },
            ListRow::Item { line: 1, text: "         Ancient Greece".into() },
            ListRow::Item { line: 2, text: "         Babylon".into() },
        ]
    );
    assert_eq!(snap.selected, Some(2));
    assert_eq!(
        snap.stats,
        vec![
            ListRow::Header { text: "Special Powers".into(), bold: true },
            ListRow::Item { line: 1, text: "       Flaming Arrows (Epochs: 3-7)".into() },
            ListRow::Header { text: "Cavalry".into(), bold: false },
            ListRow::Item { line: 3, text: "       25% Attack".into() },
        ]
    );
}

// ---- Level 2: Interaction

#[test]
fn civ_selection_buttons_and_probe_order_match_toolkit() {
    theme::load_test_fonts();
    let s = CivChoiceScreen::new(Assets::synthetic(), sample_snapshot(Some(1), true));
    let mut ui = simulator(&s);
    ui.find("Choose Your Civilization").expect("title");
    ui.find("       25% Attack").expect("stats line");
    ui.click("         Babylon").expect("civ row");
    ui.click("OK").expect("OK button");
    ui.click("Cancel").expect("Cancel button");
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(msgs, vec![Message::SelectCiv(2), Message::Ok, Message::Cancel]);

    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let found = ee_iced::probe::probe(s.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let keys: Vec<&str> = found.iter().map(|p| p.key).collect();
    assert_eq!(keys, vec!["cancel", "ok", "civ_list", "stats_list"]);
    assert_eq!(found[0].bounds, cancel_button_rect(SIZE));
    assert_eq!(found[1].bounds, ok_button_rect(SIZE));
    assert_eq!(found[2].bounds, civ_list_rect(SIZE));
}

#[test]
fn hidden_cancel_omits_cancel_from_probe() {
    theme::load_test_fonts();
    let s = CivChoiceScreen::new(Assets::synthetic(), sample_snapshot(Some(1), false));
    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let found = ee_iced::probe::probe(s.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let keys: Vec<&str> = found.iter().map(|p| p.key).collect();
    assert_eq!(keys, vec!["ok", "civ_list", "stats_list"]);
}

// ---- Level 3: Pixels

fn check(ui: &mut Simulator<'_, Message, Theme, Cpu>, name: &str) -> String {
    crate::iced_ui::golden::check(ui, name)
}

#[test]
fn pixels_default_and_with_cancel_loading() {
    theme::load_test_fonts();
    let default = {
        let s = CivChoiceScreen::new(Assets::synthetic(), sample_snapshot(Some(1), false));
        let mut ui = simulator(&s);
        check(&mut ui, "civ_choice_default")
    };
    let with_cancel = {
        let mut snap = sample_snapshot(Some(2), true);
        snap.loading_text = Some("Please wait...".into());
        let s = CivChoiceScreen::new(Assets::synthetic(), snap);
        let mut ui = simulator(&s);
        check(&mut ui, "civ_choice_cancel_loading")
    };
    assert_ne!(default, with_cancel, "different selection, cancel button and loading text should change pixels");
}

#[test]
fn emitted_events_have_the_toolkit_events_numbers() {
    let mut s = CivChoiceScreen::new(Assets::synthetic(), sample_snapshot(Some(1), true));
    assert!(matches!(s.update(Message::Ok), Some(Action::Event(ev)) if ev.number() == 0x2304));
    assert!(matches!(s.update(Message::Cancel), Some(Action::Event(ev)) if ev.number() == 0x2305));
}

#[test]
fn layout_fits_viewport_at_800x600_and_1920x1080() {
    let s = CivChoiceScreen::new(Assets::synthetic(), sample_snapshot(Some(1), false));
    crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("civ_choice", |size| s.view::<Cpu>(size));
}

#[test]
fn enter_is_ok_as_the_forms_hot_keys() {
    use iced_core::keyboard::{self, key};
    theme::load_test_fonts();
    let s = CivChoiceScreen::new(Assets::synthetic(), sample_snapshot(Some(1), false));
    let mut ui = simulator(&s);
    let press = |named: key::Named, location: keyboard::Location| {
        iced_core::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(named),
            modified_key: keyboard::Key::Named(named),
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        })
    };
    // Enter and the keypad's Enter (both Ok in the form's open event), not Escape (the form had none)
    ui.simulate([
        press(key::Named::Enter, keyboard::Location::Standard),
        press(key::Named::Enter, keyboard::Location::Numpad),
        press(key::Named::Escape, keyboard::Location::Standard),
    ]);
    assert_eq!(ui.into_messages().collect::<Vec<_>>(), vec![Message::Ok, Message::Ok]);
}
