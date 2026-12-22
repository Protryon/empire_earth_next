//! The campaign scenario select and scenario intro forms' host over the C++ calls (`scenario_screens.rs`;
//! `UI Events/EEScreens.cpp`), their state and the intro's control-event table.

use std::sync::Mutex;

use ee_sim::World;

use crate::menu::custom_campaign::{EE_SCREENS_TEXT_CAMPAIGN_ERROR, EE_SCREENS_TEXT_CAMPAIGN_EXTENSION};
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::menus_ffi::{control_call, model_backdrop_file, model_set_backdrop, ControlAnswer, ControlCall, Form};
use crate::menu::scenario_screens::*;
use crate::menu::settings_form::EE_SCREENS_GAME_MASTER_VOLUME;
use crate::ui_host::{
    game_calls,
    game_cpp::{Cpp, EeScreensShimText, Ffi, IntroFlag},
    game_texts, texts_calls,
};
use crate::ui_runtime::ui_objects_ffi;

/// The intro's briefing sound (the UI thread's; locked only around its own reads and writes).
static SCENARIO_SCREENS: Mutex<ScenarioScreens> = Mutex::new(ScenarioScreens::new());

/// One of the two forms' events; false for another form's.
pub(crate) fn dispatch(_host: &mut Form, event: u32, world: &mut World) -> bool {
    is_scenario_event(event)
        && crate::menu::scenario_screens::dispatch(&mut Form::model(), &SCENARIO_SCREENS, event, world)
}

/// A call on a control of the campaign scenario select screen's model.
fn select(control: u32, call: ControlCall<'_>) -> ControlAnswer {
    control_call(SC_FORM_SELECT, control, call)
}

/// A call on a control of the scenario intro screen's model.
fn intro(control: u32, call: ControlCall<'_>) -> ControlAnswer {
    control_call(SC_FORM_INTRO, control, call)
}

/// The toolkit's display modes.
fn mode(visible: bool) -> ControlCall<'static> {
    ControlCall::DisplayMode(visible.into())
}

impl CampaignView for Form {
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, world)
    }
    fn difficulty(&mut self, world: &World) -> u32 {
        self.view(EE_SCREENS_GAME_DIFFICULTY, 0, 0, world).unwrap_or(0)
    }
    fn all_open(&mut self, world: &World) -> bool {
        self.view_flag(EE_SCREENS_GAME_CAMPAIGN_ALL_OPEN_GET, 0, world)
    }
    fn scenarios(&mut self, _: &mut World) -> Vec<Vec<u8>> {
        texts_calls::campaign_scenarios(&mut Ffi)
    }
    fn completed(&mut self, world: &mut World) -> Vec<Vec<u8>> {
        texts_calls::completed_scenarios(&mut Ffi, world)
    }
    fn progress(&mut self, completed: usize, scenarios: usize) -> Vec<u8> {
        texts_calls::campaign_progress(&mut Ffi, completed, scenarios)
    }
    fn description(&mut self, world: &mut World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_CS_DESCRIPTION, 0, world)
    }
}

impl CampaignHost for Form {
    fn show_difficulty(&mut self) {
        select(SC_CS_DIFFICULTY, mode(true));
        select(SC_CS_DIFFICULTY_LABEL, mode(true));
    }
    fn set_trigger(&mut self, control: u32, trigger: CampaignTrigger, event: u32) {
        // (a button's press is the iced screen's)
        if trigger == CampaignTrigger::SelectionChanged {
            select(control, ControlCall::SetSelectionEvent(event));
        }
    }
    fn clear_scenarios(&mut self) {
        select(SC_CS_SCENARIOS, ControlCall::ListClear);
    }
    fn append_scenario(&mut self, text: &[u8]) {
        select(SC_CS_SCENARIOS, ControlCall::ListAppend(text));
    }
    fn scenario_count(&mut self) -> u32 {
        select(SC_CS_SCENARIOS, ControlCall::ListCount).value()
    }
    fn scenario_line(&mut self, line: u32) -> Vec<u8> {
        select(SC_CS_SCENARIOS, ControlCall::ListLine(line)).text()
    }
    fn selected_line(&mut self) -> u32 {
        select(SC_CS_SCENARIOS, ControlCall::ListSelection).value()
    }
    fn select_line(&mut self, line: u32) {
        select(SC_CS_SCENARIOS, ControlCall::ListSelect(line));
    }
    fn selected_campaign(&mut self) -> Vec<u8> {
        let line = select(SC_CS_CAMPAIGNS, ControlCall::ListSelection).value();
        select(SC_CS_CAMPAIGNS, ControlCall::ListLine(line)).text()
    }
    fn clear_difficulties(&mut self) {
        select(SC_CS_DIFFICULTY, ControlCall::ComboClear);
    }
    fn append_difficulty(&mut self, text: &[u8]) {
        select(SC_CS_DIFFICULTY, ControlCall::ComboAppend(text));
    }
    fn selected_difficulty(&mut self) -> u32 {
        crate::iced_ui::with_nav_model(SC_FORM_SELECT, |model| model.combo_selection(SC_CS_DIFFICULTY)).unwrap_or(0)
    }
    fn select_difficulty(&mut self, level: u32) {
        select(SC_CS_DIFFICULTY, ControlCall::ComboSelect(level));
    }
    fn set_description(&mut self, text: &[u8]) {
        select(SC_CS_DESCRIPTION, ControlCall::SetLabel(text));
    }
    fn show_progress(&mut self, text: Option<&[u8]>) {
        select(SC_CS_PROGRESS, mode(text.is_some()));
        if let Some(text) = text {
            select(SC_CS_PROGRESS, ControlCall::SetLabel(text));
        }
    }
    fn remove_map(&mut self) {
        select(0, ControlCall::RemoveBackdrop);
    }
    fn show_map(&mut self) {
        game_calls::campaign_backdrop(&mut Ffi, |_, file| model_set_backdrop(SC_FORM_SELECT, file));
    }
    fn open_intro(&mut self, world: &mut World) {
        ui_objects_ffi::open_form(SC_FORM_INTRO, world);
    }
    fn close_screen(&mut self) {
        ui_objects_ffi::close_form();
    }
    fn report_and_close(&mut self, text: &[u8]) {
        Ffi.tp_message_close_campaign(EeScreensShimText::of(text));
    }

    fn show_single_player(&mut self, world: &mut World) {
        game_calls::show_single_player(&mut Ffi, world);
    }
    fn campaign_name(&mut self, world: &mut World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_CS_CAMPAIGN_NAME, 0, world)
    }
    fn set_campaign_name(&mut self, name: &[u8]) {
        Ffi.tp_campaign_name(EeScreensShimText::of(name));
    }
    fn set_scenario_name(&mut self, name: &[u8]) {
        Ffi.tp_cs_scenario_name(EeScreensShimText::of(name));
    }
    fn campaign_extension(&mut self, world: &mut World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_CAMPAIGN_EXTENSION, 0, world)
    }
    fn built_in(&mut self, name: &[u8], world: &mut World) -> Option<u32> {
        Some(Ffi.tp_campaign_built_in(EeScreensShimText::of(name), world)).filter(|&checksum| checksum != 0)
    }
    fn load_campaign(&mut self, name: &[u8], world: &mut World) -> Result<(), Vec<u8>> {
        if game_texts::load_campaign(&mut Ffi, name, world) {
            Ok(())
        } else {
            Err(self.get(EE_SCREENS_TEXT_CAMPAIGN_ERROR, 0, world))
        }
    }
    fn update_checksum(&mut self, world: &mut World) {
        game_calls::campaign_update_checksum(&mut Ffi, world);
    }
    fn checksum(&mut self, world: &World) -> u32 {
        self.view(EE_SCREENS_GAME_CAMPAIGN_CHECKSUM, 0, 0, world).unwrap_or(0)
    }
    fn add_archive(&mut self, valid: bool, file: &[u8], world: &mut World) -> bool {
        game_texts::add_campaign_archive(&mut Ffi, valid, file, world)
    }
    fn set_difficulty(&mut self, level: i32, world: &mut World) {
        game_calls::cs_set_difficulty(&mut Ffi, level, world);
    }
    fn scenario_loads(&mut self, name: &[u8], world: &mut World) -> bool {
        game_texts::campaign_scenario_loads(&mut Ffi, name, world)
    }
    fn prepare_intro(&mut self, name: &[u8], world: &mut World) -> bool {
        game_texts::prepare_campaign_intro(&mut Ffi, name, world)
    }
}

impl IntroView for Form {
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, world)
    }
    fn text(&mut self, page: IntroPage, world: &mut World) -> Vec<u8> {
        let which = match page {
            IntroPage::Briefing => EE_SCREENS_TEXT_SI_BRIEFING,
            IntroPage::Hints => EE_SCREENS_TEXT_SI_HINTS,
            IntroPage::History => EE_SCREENS_TEXT_SI_HISTORY,
        };
        self.get(which, 0, world)
    }
    fn flags(&mut self, world: &World) -> IntroFlags {
        let flags = self.view(EE_SCREENS_GAME_SI_FLAGS, 0, 0, world).unwrap_or(0);
        IntroFlags {
            in_game: flags & EE_SCREENS_SI_FLAG_IN_GAME != 0,
            loading: flags & EE_SCREENS_SI_FLAG_LOADING != 0,
            campaign: flags & EE_SCREENS_SI_FLAG_CAMPAIGN != 0,
            scroll_to_end: flags & EE_SCREENS_SI_FLAG_SCROLL != 0,
        }
    }
    fn open_map(&mut self) -> bool {
        game_calls::si_open_map(&mut Ffi) != 0
    }
    fn open_sound(&mut self) -> bool {
        game_calls::si_open_sound(&mut Ffi) != 0
    }
}

impl IntroHost for Form {
    fn show_title(&mut self, text: Option<&[u8]>) {
        if let Some(text) = text {
            intro(SC_SI_TITLE, ControlCall::SetLabel(text));
        }
        intro(SC_SI_TITLE, mode(text.is_some()));
    }
    fn show_button(&mut self, control: u32, visible: bool) {
        intro(control, mode(visible));
    }
    fn enable_buttons(&mut self) {
        intro(0, ControlCall::GroupEnabled(true));
    }
    fn show_background(&mut self, id: u32, visible: bool) {
        intro(id, ControlCall::BackgroundVisible(visible));
    }
    fn set_tab_stop(&mut self, stop: u32) {
        intro(0, ControlCall::TabStop(stop));
    }
    fn set_text(&mut self, text: &[u8]) {
        intro(SC_SI_TEXT, ControlCall::SetLabel(text));
    }
    fn clear_text(&mut self) {
        intro(SC_SI_TEXT, ControlCall::LabelClear);
    }
    fn text_lines(&mut self) -> u32 {
        intro(SC_SI_TEXT, ControlCall::LabelLineCount).value()
    }
    fn scroll_to(&mut self, line: u32) {
        intro(SC_SI_TEXT, ControlCall::LabelStartLine(line));
    }
    fn remove_map(&mut self) {
        intro(0, ControlCall::RemoveBackdrop);
    }
    fn show_map(&mut self) {
        let mut c = Ffi;
        let file = game_calls::intro_map_file(&mut c);
        if model_backdrop_file(SC_FORM_INTRO).as_deref() != Some(file.as_slice()) {
            intro(0, ControlCall::RemoveBackdrop);
            if c.intro_open_map() {
                model_set_backdrop(SC_FORM_INTRO, &file);
            }
        }
    }
    fn post_event(&mut self, event: u32, _: &mut World) {
        game_calls::post_event(&mut Ffi, event);
    }
    fn queue_event(&mut self, event: u32) {
        crate::iced_ui::queue_nav_event(event);
    }
    fn open_scenario_load(&mut self, world: &mut World) {
        ui_objects_ffi::open_form(SC_FORM_SCENARIO_LOAD, world);
    }
    fn open_main_game(&mut self) {
        ui_objects_ffi::open_main_game();
    }
    fn close_screen(&mut self) {
        ui_objects_ffi::close_form();
    }
    fn stop_blinking(&mut self) {
        game_calls::si_blink_off(&mut Ffi);
    }
    fn sleep(&mut self, milliseconds: u32) {
        ee_base::plat_core::time::sleep(milliseconds);
    }

    fn stop_sound(&mut self, sound: u32, world: &World) {
        self.view(EE_SCREENS_GAME_SOUND_STOP, sound, 0, world);
    }
    fn play_sound(&mut self, last: Option<u32>) -> Option<u32> {
        game_calls::si_play_sound(&mut Ffi, last)
    }
    fn set_sound_latency(&mut self, milliseconds: u32, world: &World) {
        self.view(EE_SCREENS_GAME_SOUND_LATENCY, milliseconds, 0, world);
    }
    fn mute(&mut self, world: &World) {
        self.view(EE_SCREENS_GAME_MASTER_VOLUME, 0f32.to_bits(), 0, world);
    }

    fn set_scroll_to_end(&mut self, enabled: bool) {
        game_calls::si_set_flag(&mut Ffi, IntroFlag::ScrollToEnd, enabled);
    }
    fn clear_in_game(&mut self) {
        game_calls::si_set_flag(&mut Ffi, IntroFlag::InGame, false);
    }
    fn clear_loading(&mut self) {
        game_calls::si_set_flag(&mut Ffi, IntroFlag::LoadingFromGame, false);
    }
    fn take_scenario(&mut self) -> bool {
        game_calls::si_get_scenario(&mut Ffi) != 0
    }
    fn post_load(&mut self) {
        game_calls::si_post_load(&mut Ffi);
    }
    fn start_game(&mut self, campaign: bool, world: &mut World) {
        let owner = crate::ui_runtime::ui_objects::ui().expect("active menu interface").owner;
        game_calls::si_start_game(&mut Ffi, campaign, world, owner);
    }
}
