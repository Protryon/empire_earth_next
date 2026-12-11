//! The civilization choice form's hosts (`civ_choice.rs`): the screens' host for the game's calls, the model-backed
//! form's controls ([`crate::screens::civ_choice::FormHost`] over the iced runtime's model), and the screen's open
//! and clicks.

use crate::screens::civ_choice::{self, CivChoiceGame, CivChoiceHost, FormHost, EE_SCREENS_PDCS_OPEN};
use crate::screens::civ_whole_ffi::Host;
use crate::screens::menus_ffi::Form;

/// Form 35 (`kFormPredefinedCiv`).
const FORM_CIV_CHOICE: u32 = 35;

impl CivChoiceGame for Host {
    fn civilizations(&mut self) -> (Vec<i32>, Vec<(i32, i32)>) {
        ee_sim::tech::civ::with_tables(|tables| {
            (tables.eras.clone(), tables.civilizations.iter().map(|e| (e.mEraNameID, e.mNameID)).collect())
        })
    }
    fn loaded_upgrades(&mut self) -> Vec<u32> {
        crate::screens::civ_direct2::pdcs_loaded_upgrades()
    }
}

/// One of the form's events and its result; `None` for another form's. Its controls are the model's; the game's
/// calls go to `host` (whose form, if any, is not the choice's: it has none).
pub(crate) fn dispatch(host: &mut Form, event: u32) -> Option<i32> {
    if !civ_choice::is_civ_choice_event(event) {
        return None;
    }
    crate::iced_ui::with_civ_choice(|state| {
        let mut form = FormHost { game: host, cb: &mut Host, form: &mut state.form };
        civ_choice::dispatch(&mut form, &mut state.loads, event)
    })
}

/// The screens' host for the game's calls (no form: the choice has none).
fn game() -> Form {
    Form(core::ptr::null_mut(), core::ptr::null_mut())
}

/// The form pushed (`gUIManager->Push`): the screen on the screen stack, then its open event.
pub(crate) fn push() {
    crate::iced_ui::nav_push(FORM_CIV_CHOICE);
    dispatch(&mut game(), EE_SCREENS_PDCS_OPEN);
}

/// One of the form's events from its screen (a button).
pub(crate) fn event(event: u32) {
    dispatch(&mut game(), event);
}

/// A click on the civilization list's line `line`: its selection and button-down events.
pub(crate) fn click_line(line: u32) {
    let events = crate::iced_ui::with_civ_choice(|state| civ_choice::click_line(&mut Host, &mut state.form, line));
    for event in events {
        dispatch(&mut game(), event);
    }
}

impl CivChoiceHost for Form {
    fn call(&mut self, op: u32, a: u32, b: u32, c: u32, d: u32) -> u32 {
        self.op(op, a, b, c, d)
    }
    fn text(&mut self, which: u32, arg: u32) -> Option<Vec<u8>> {
        self.get_checked(which, arg)
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8]) -> u32 {
        self.put(which, arg, text)
    }
}
