//! The builder's forms' model: the four forms' controls answer as the toolkit's did.

use super::*;

#[test]
fn the_forms_start_as_their_table_rows() {
    let m = CivBuilderForms::default();
    assert!(!m.is_shown(FORM_BUILDER, 197) && m.is_shown(FORM_BUILDER, CTL_ACCEPT));
    assert!(m.available.upgrades_only && m.bought.sort && !m.available.tabable);
    assert_eq!(m.music, b"none");
}

#[test]
fn labels_edits_and_display_modes() {
    let mut m = CivBuilderForms::default();
    assert!(m.set_label(FORM_BUILDER, CTL_NAME_TITLE, b"Greeks"));
    assert_eq!(m.text(FORM_BUILDER, CTL_NAME_TITLE), b"Greeks");
    // not a label, not an edit box: refused, as the toolkit's casts failed
    assert!(!m.set_label(FORM_BUILDER, 203, b"x"));
    assert!(!m.set_label(11, CTL_NAME_TITLE, b"x"));
    assert!(!m.set_edit_text(FORM_SAVE, CTL_SAVE_LIST, b"x"));
    assert!(m.set_edit_text(FORM_NAME, CTL_NEW_NAME, b"Mine"));
    assert_eq!(m.text(FORM_NAME, CTL_NEW_NAME), b"Mine");
    assert_eq!((m.labels.len(), m.edits.len()), (1, 1));
    m.set_shown(FORM_BUILDER, CTL_POINTS_LEFT, false);
    m.set_shown(FORM_BUILDER, CTL_ACCEPT, false);
    m.set_shown(FORM_BUILDER, 197, true);
    assert!(!m.is_shown(FORM_BUILDER, CTL_POINTS_LEFT) && !m.is_shown(FORM_BUILDER, CTL_ACCEPT));
    assert!(m.is_shown(FORM_BUILDER, 197));
}

#[test]
fn the_open_events_buttons_are_the_form_tables_controls() {
    use crate::civilization::civ_builder::BuilderButton::*;
    // (the table's rows 17, 16, 2 and 15: the ids run from 196, the accept button's is its own)
    assert_eq!([Accept, Exit, Load, Save].map(|b| b.control()), [CTL_ACCEPT, 196 + 16, 196 + 2, 196 + 15]);
}

#[test]
fn the_forms_by_id_and_their_lists() {
    let mut m = CivBuilderForms::default();
    assert!(BUILDER_FORMS.iter().all(|&form| is_builder_form(form)));
    assert!(!is_builder_form(FORM_CHOICE) && !is_builder_form(11));
    assert_eq!(FileDialog::of_form(FORM_LOAD), Some(FileDialog::Load));
    assert_eq!(FileDialog::of_form(FORM_SAVE), Some(FileDialog::Save));
    assert_eq!(FileDialog::of_form(FORM_BUILDER), None);
    // the upgrade lists by name and by control id, no other control
    m.upgrades(UpgradeList::Available).lines.push(b"a/b/c/1/2/3/4".to_vec());
    assert_eq!(m.upgrade_list(LIST_AVAILABLE as usize).unwrap().lines.len(), 1);
    assert_eq!(m.upgrade_list(LIST_BOUGHT as usize).unwrap().lines.len(), 0);
    assert!(m.upgrade_list(0x1000_0000).is_none());
    assert!(m.list(FORM_SAVE, LIST_BOUGHT).is_none());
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
    assert_eq!(m.file_list(FORM_LOAD, CTL_LOAD_LIST).unwrap().current_line(), Some(b"b".to_vec()));
    // a form without that list
    assert!(m.file_list(FORM_NAME, CTL_LOAD_LIST).is_none());
}
