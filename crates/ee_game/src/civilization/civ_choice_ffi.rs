//! The civilization choice screen's events use its own model and the game's calls. A posted
//! civilization load can arrive while another screen is on top.

use crate::civilization::civ_choice::{self, ChoiceCalls, CivChoiceGame, FormHost, EE_SCREENS_PDCS_OPEN};
use crate::civilization::civ_whole_ffi::Host;
use crate::ui_host::game_calls;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimText, Ffi};
use ee_sim::tech::capture_rec::CivilizationFiles;
use ee_sim::tech::civ_file::Civilization;

/// Form 35 (`kFormPredefinedCiv`).
const FORM_CIV_CHOICE: u32 = 35;

impl CivChoiceGame for Host {
    fn civilizations(&mut self) -> (Vec<i32>, Vec<(i32, i32)>) {
        let tables = self.catalog_tables();
        (tables.eras.clone(), tables.civilizations.iter().map(|e| (e.mEraNameID, e.mNameID)).collect())
    }
}

/// One of the choice's events and its result, or `None` for a different screen.
pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    if !civ_choice::is_civ_choice_event(event) {
        return None;
    }
    crate::iced_ui::with_civ_choice(|state| {
        let mut form = FormHost { game: &mut Ffi, cb: &mut Host::catalog(Ffi, sim_world), form: &mut state.form };
        civ_choice::dispatch(&mut form, &mut state.loads, event, sim_world)
    })
}

/// The form pushed (`gUIManager->Push`): the screen on the screen stack, then its open event.
pub(crate) fn push(sim_world: &mut ee_sim::World) {
    crate::iced_ui::nav_push(FORM_CIV_CHOICE, sim_world);
    dispatch(EE_SCREENS_PDCS_OPEN, sim_world);
}

/// One of the form's events from its screen (a button).
pub(crate) fn event(event: u32, sim_world: &mut ee_sim::World) {
    dispatch(event, sim_world);
}

/// A click on the civilization list's line `line`: its selection and button-down events.
pub(crate) fn click_line(line: u32, sim_world: &mut ee_sim::World) {
    let events = crate::iced_ui::with_civ_choice(|state| civ_choice::click_line(&mut state.form, line));
    for event in events {
        dispatch(event, sim_world);
    }
}

impl ChoiceCalls<Host> for Ffi {
    fn string(&mut self, id: u32) -> Option<Vec<u8>> {
        Some(game_calls::string(id))
    }
    fn civilizations(&mut self, catalog: &Host) -> u32 {
        catalog.catalog_tables().civilizations.len() as u32
    }
    fn civilization_name(&mut self, catalog: &Host, i: u32) -> Option<Vec<u8>> {
        let entry = catalog.catalog_tables().civilizations.get(i as usize)?;
        Some(game_calls::string(entry.mNameID as u32))
    }
    fn civilization_file(&mut self, catalog: &Host, i: u32) -> Option<Vec<u8>> {
        let entry = catalog.catalog_tables().civilizations.get(i as usize)?;
        Some(entry.mFileName.iter().copied().take_while(|&c| c != 0).map(|c| c as u8).collect())
    }
    fn load(&mut self, file: &[u8], sim_world: &mut ee_sim::World) -> Result<Civilization, u32> {
        let files = CivilizationFiles::from_world(sim_world);
        crate::civilization::civ_load::load_premade(self, &files, file).map_err(|error| error as u32)
    }
    fn request(&mut self, civilization: &Civilization, sim_world: &mut ee_sim::World) {
        let owner = crate::ui_runtime::ui_objects::ui().expect("active menu interface").owner;
        game_calls::pdcs_request(self, civilization, sim_world, owner);
    }
    fn pause(&mut self, _: &mut ee_sim::World) {
        game_calls::pause(self);
    }
    fn post(&mut self, event: u32, _: &mut ee_sim::World) {
        game_calls::post_event(self, event);
    }
    fn close(&mut self) {
        // OK closes asynchronously after sending the civilization request.
        crate::gamecpp::msg_direct::ui_close_form();
    }
    fn pop(&mut self, sim_world: &mut ee_sim::World) {
        // Cancel pops the choice immediately.
        if crate::iced_ui::nav_top_form() == Some(FORM_CIV_CHOICE) {
            crate::iced_ui::nav_pop(sim_world);
        }
    }
    fn message(&mut self, text: &[u8], _: &mut ee_sim::World) {
        self.tp_message(EeScreensShimText::of(text), true);
    }
}
