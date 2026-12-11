use super::*;

const MAIN: u32 = 12;
const CIV_BUILDER: u32 = 7;
const EDITOR: u32 = u32::MAX;

#[test]
fn the_model_backed_forms() {
    assert_eq!(model_backed(FORM_GAME_TOOLS), Some(ScreenId::GameTools));
    assert_eq!(model_backed(FORM_CIV_CHOICE), Some(ScreenId::CivChoice));
    let builder = [FORM_CIV_BUILDER, FORM_CIV_NAME, FORM_CIV_SAVE, FORM_CIV_LOAD].map(model_backed);
    assert_eq!(builder, [ScreenId::CivBuilder, ScreenId::CivName, ScreenId::CivSave, ScreenId::CivLoad].map(Some));
    assert_eq!(model_backed(MAIN), None);
    assert_eq!(model_backed(EDITOR), None);
}

#[test]
fn a_pushed_screen_is_up_over_its_forms() {
    let mut nav = Nav::default();
    assert_eq!(nav, Nav::default());
    nav.push(ScreenId::GameTools, &[MAIN]);
    assert_eq!(nav.up(&[MAIN]), vec![ScreenId::GameTools]);
    assert_eq!(nav.top(&[MAIN]), Some(ScreenId::GameTools));
    assert_eq!(nav.merged(&[MAIN]), vec![MAIN, FORM_GAME_TOOLS]);
}

#[test]
fn a_form_pushed_over_the_screen_covers_it_until_it_closes() {
    // the game tools' civilization builder (the toolkit's stack was 12, 9, 7 while game tools was a form)
    let mut nav = Nav::default();
    nav.push(ScreenId::GameTools, &[MAIN]);
    let covered = [MAIN, CIV_BUILDER];
    assert!(nav.up(&covered).is_empty());
    assert_eq!(nav.top(&covered), None);
    assert_eq!(nav.merged(&covered), vec![MAIN, FORM_GAME_TOOLS, CIV_BUILDER]);
    // a pop with the builder on top is the toolkit's
    assert_eq!(nav.pop(&covered), None);
    // the builder closed: game tools is up again
    assert_eq!(nav.top(&[MAIN]), Some(ScreenId::GameTools));
    assert_eq!(nav.merged(&[MAIN, EDITOR]), vec![MAIN, FORM_GAME_TOOLS, EDITOR]);
}

#[test]
fn a_pop_closes_the_top_screen() {
    let mut nav = Nav::default();
    nav.push(ScreenId::GameTools, &[MAIN]);
    assert_eq!(nav.pop(&[MAIN]), Some(ScreenId::GameTools));
    assert_eq!(nav, Nav::default());
    assert_eq!(nav.pop(&[MAIN]), None);
    assert_eq!(nav.merged(&[MAIN]), vec![MAIN]);
}

#[test]
fn the_screen_goes_with_a_form_under_it() {
    let mut nav = Nav::default();
    nav.push(ScreenId::GameTools, &[MAIN]);
    // the main menu closed (a game started from elsewhere): the stack no longer starts with it
    assert_eq!(nav.merged(&[6, 11]), vec![6, 11]);
    nav.prune(&[]);
    assert_eq!(nav, Nav::default());
    // and a later main menu does not bring it back
    assert_eq!(nav.top(&[MAIN]), None);
}

#[test]
fn screens_pushed_over_one_another_pop_in_turn() {
    let mut nav = Nav::default();
    nav.push(ScreenId::GameTools, &[MAIN]);
    nav.push(ScreenId::GameTools, &[MAIN, CIV_BUILDER]);
    assert_eq!(nav.merged(&[MAIN, CIV_BUILDER]), vec![MAIN, FORM_GAME_TOOLS, CIV_BUILDER, FORM_GAME_TOOLS]);
    assert_eq!(nav.top(&[MAIN, CIV_BUILDER]), Some(ScreenId::GameTools));
    assert_eq!(nav.pop(&[MAIN, CIV_BUILDER]), Some(ScreenId::GameTools));
    assert_eq!(nav.merged(&[MAIN, CIV_BUILDER]), vec![MAIN, FORM_GAME_TOOLS, CIV_BUILDER]);
    assert_eq!(nav.pop(&[MAIN]), Some(ScreenId::GameTools));
    assert_eq!(nav, Nav::default());
}
