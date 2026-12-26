//! The builder's forms' model.

use super::*;
use crate::iced_ui::ScreenId;

#[test]
fn the_forms_start_as_their_table_rows() {
    let m = CivBuilderForms::default();
    assert_eq!(m.shown, OpenButtons { accept: true, exit: true, load: true, save: true, hide_points: false });
    assert!(m.available.upgrades_only && m.bought.sort && !m.available.tabable);
    assert_eq!(m.music, b"none");
}

#[test]
fn a_box_keeps_its_own_text_and_a_button_its_own_state() {
    let mut m = CivBuilderForms::default();
    *m.typed(NameField::Civilization) = b"Mine".to_vec();
    *m.typed(NameField::File) = b"mine2".to_vec();
    assert_eq!((&m.typed_name[..], &m.typed_file[..]), (&b"Mine"[..], &b"mine2"[..]));
    let all = m.shown;
    for (button, shown) in [
        (BuilderButton::Accept, OpenButtons { accept: false, ..all }),
        (BuilderButton::Exit, OpenButtons { exit: false, ..all }),
        (BuilderButton::Load, OpenButtons { load: false, ..all }),
        (BuilderButton::Save, OpenButtons { save: false, ..all }),
    ] {
        m.show_button(button, false);
        assert_eq!(m.shown, shown);
        m.show_button(button, true);
    }
}

#[test]
fn the_forms_screens_and_their_lists() {
    for form in [BuilderForm::Builder, BuilderForm::Name, BuilderForm::Save, BuilderForm::Load] {
        assert_eq!(BuilderForm::of_screen(form.screen()), Some(form));
    }
    assert_eq!([ScreenId::CivChoice, ScreenId::Hud].map(BuilderForm::of_screen), [None; 2]);
    assert_eq!([FileDialog::Save, FileDialog::Load].map(FileDialog::form), [BuilderForm::Save, BuilderForm::Load]);
    let mut m = CivBuilderForms::default();
    m.upgrades(UpgradeList::Available).lines.push(UpgradeLine::Category { name: Vec::new(), cost: 0 });
    assert_eq!((m.available.lines.len(), m.bought.lines.len()), (1, 0));
}

#[test]
fn the_file_lists() {
    let mut m = CivBuilderForms::default();
    m.files(FileDialog::Load).lines = civilization_file_lines(
        [&b"zulus.civ"[..], b"Aztecs.civ", b"notes.txt", b"b.civ", b".civ", b"ab"].iter().map(|n| n.to_vec()).collect(),
    );
    let names: Vec<&[u8]> = m.load_files.lines.iter().map(Vec::as_slice).collect();
    assert_eq!(names, [&b""[..], b"Aztecs", b"b", b"zulus"]);
    assert_eq!(m.load_files.current_line(), None);
    m.load_files.select(2, false);
    assert_eq!(m.files(FileDialog::Load).current_line(), Some(&b"b".to_vec()));
    assert_eq!(m.files(FileDialog::Save).current_line(), None);
}
