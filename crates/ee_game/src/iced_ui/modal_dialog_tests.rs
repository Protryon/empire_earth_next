//! The iced generic modal dialog (`EEUIFError`): all 5 modes (Message, Question, YesNoCancel, Password, Cancel),
//! keyboard Enter routing, headless simulator interaction, fixture probe order, layout
//! scaling, and pixel goldens in `crates/ee_game/snapshots/`.

use super::*;
use iced_core::{Settings, Theme};
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

fn question_snapshot() -> Snapshot {
    Snapshot {
        mode: DialogMode::Question,
        message: "Are you sure you want to resign?".into(),
        align: TextAlign::Center,
        ok_label: "Yes".into(),
        no_label: "No".into(),
        cancel_label: String::new(),
        edit_text: String::new(),
        is_password: false,
    }
}

fn message_snapshot(show_ok: bool) -> Snapshot {
    Snapshot {
        mode: DialogMode::Message { show_ok },
        message: "You must enter a file name.".into(),
        align: TextAlign::Center,
        ok_label: "OK".into(),
        no_label: String::new(),
        cancel_label: String::new(),
        edit_text: String::new(),
        is_password: false,
    }
}

fn yes_no_cancel_snapshot() -> Snapshot {
    Snapshot {
        mode: DialogMode::YesNoCancel,
        message: "Save changes to the scenario before exiting?".into(),
        align: TextAlign::Center,
        ok_label: "Yes".into(),
        no_label: "No".into(),
        cancel_label: "Cancel".into(),
        edit_text: String::new(),
        is_password: false,
    }
}

fn password_snapshot(is_password: bool) -> Snapshot {
    Snapshot {
        mode: DialogMode::Password,
        message: "Enter game password:".into(),
        align: TextAlign::Center,
        ok_label: "OK".into(),
        no_label: String::new(),
        cancel_label: String::new(),
        edit_text: "secret".into(),
        is_password,
    }
}

fn cancel_snapshot() -> Snapshot {
    Snapshot {
        mode: DialogMode::Cancel,
        message: "Connecting to host...".into(),
        align: TextAlign::Center,
        ok_label: String::new(),
        no_label: String::new(),
        cancel_label: "Cancel".into(),
        edit_text: String::new(),
        is_password: false,
    }
}

fn screen(snap: Snapshot) -> ModalDialogScreen {
    theme::load_test_fonts();
    ModalDialogScreen::new(Assets::synthetic(), snap)
}

fn simulator(s: &ModalDialogScreen) -> Simulator<'_, Message, Theme, Cpu> {
    Simulator::with_size(Settings::default(), SIZE, s.view::<Cpu>(SIZE))
}

// ---- Level 1: logic & host reading

#[test]
fn update_routes_buttons_edit_and_enter() {
    let mut q = screen(question_snapshot());
    assert_eq!(q.update(Message::PressOk), vec![Action::TriggerButton(DialogButton::Ok)]);
    assert_eq!(q.update(Message::PressNo), vec![Action::TriggerButton(DialogButton::No)]);
    assert!(q.update(Message::PressCancel).is_empty());
    assert_eq!(q.update(Message::Submit), vec![Action::TriggerButton(DialogButton::Ok)]);

    let mut ync = screen(yes_no_cancel_snapshot());
    assert_eq!(ync.update(Message::PressCancel), vec![Action::TriggerButton(DialogButton::Cancel)]);

    let mut pw = screen(password_snapshot(true));
    assert_eq!(pw.update(Message::EditChanged("hunter2".into())), vec![Action::SetEditText("hunter2".into())]);
    assert_eq!(pw.edit_text(), "hunter2");
    assert_eq!(
        pw.update(Message::Submit),
        vec![Action::SetEditText("hunter2".into()), Action::TriggerButton(DialogButton::Ok)]
    );

    let mut c = screen(cancel_snapshot());
    assert_eq!(c.update(Message::PressCancel), vec![Action::TriggerButton(DialogButton::Cancel)]);
    assert!(c.update(Message::PressOk).is_empty());

    let mut m = screen(message_snapshot(false));
    assert!(m.update(Message::PressOk).is_empty());
}

// ---- Level 2: interaction & probe order

#[test]
fn question_buttons_click_to_expected_messages() {
    let s = screen(question_snapshot());
    for (label, expected) in [("Yes", Message::PressOk), ("No", Message::PressNo)] {
        let mut ui = simulator(&s);
        ui.click(label).unwrap_or_else(|e| panic!("{label}: {e:?}"));
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert_eq!(msgs, vec![expected]);
    }
}

#[test]
fn yes_no_cancel_buttons_click_to_expected_messages() {
    let s = screen(yes_no_cancel_snapshot());
    for (label, expected) in [("Yes", Message::PressOk), ("No", Message::PressNo), ("Cancel", Message::PressCancel)] {
        let mut ui = simulator(&s);
        ui.click(label).unwrap_or_else(|e| panic!("{label}: {e:?}"));
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert_eq!(msgs, vec![expected]);
    }
}

#[test]
fn fixture_probes_controls_for_each_mode() {
    let probe = |snap: Snapshot| -> Vec<&'static str> {
        let s = screen(snap);
        let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
        ee_iced::probe::probe(s.view::<Cpu>(SIZE), SIZE, &mut renderer).into_iter().map(|p| p.key).collect()
    };
    assert_eq!(probe(question_snapshot()), ["ok", "no"]);
    assert_eq!(probe(yes_no_cancel_snapshot()), ["ok", "no", "cancel"]);
    assert_eq!(probe(message_snapshot(true)), ["ok"]);
    assert!(probe(message_snapshot(false)).is_empty());
    assert_eq!(probe(password_snapshot(true)), ["input", "ok"]);
    assert_eq!(probe(cancel_snapshot()), ["cancel"]);
}

// ---- Level 3: pixels & layout

fn check(ui: &mut Simulator<'_, Message, Theme, Cpu>, name: &str) -> String {
    crate::iced_ui::golden::check(ui, name)
}

#[test]
fn pixels_modal_dialog_modes() {
    let q = {
        let s = screen(question_snapshot());
        let mut ui = simulator(&s);
        check(&mut ui, "modal_dialog_question")
    };
    let msg = {
        let s = screen(message_snapshot(true));
        let mut ui = simulator(&s);
        check(&mut ui, "modal_dialog_message")
    };
    let ync = {
        let s = screen(yes_no_cancel_snapshot());
        let mut ui = simulator(&s);
        check(&mut ui, "modal_dialog_yes_no_cancel")
    };
    let pw = {
        let s = screen(password_snapshot(true));
        let mut ui = simulator(&s);
        check(&mut ui, "modal_dialog_password")
    };
    let cancel = {
        let s = screen(cancel_snapshot());
        let mut ui = simulator(&s);
        check(&mut ui, "modal_dialog_cancel")
    };
    assert_ne!(q, msg);
    assert_ne!(q, ync);
    assert_ne!(q, pw);
    assert_ne!(q, cancel);
}

#[test]
fn layout_fits_viewport_at_800x600_and_1920x1080() {
    let s1 = screen(question_snapshot());
    crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("modal_dialog_question", |sz| s1.view::<Cpu>(sz));
    let s2 = screen(yes_no_cancel_snapshot());
    crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("modal_dialog_ync", |sz| s2.view::<Cpu>(sz));
    let s3 = screen(password_snapshot(true));
    crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("modal_dialog_password", |sz| s3.view::<Cpu>(sz));
}
