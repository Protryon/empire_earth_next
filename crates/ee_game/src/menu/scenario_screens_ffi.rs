//! The campaign scenario select and scenario intro forms' host (for `scenario_screens.rs`), their state and the intro's
//! control-event table.

use ee_audio::sound::managerobj::InstanceId;
use ee_sim::World;

use crate::iced_ui::{nav::Model, ScreenId};
use crate::menu::menus_ffi::{model_backdrop_file, model_set_backdrop, on_model, pick_on_model, Form};
use crate::menu::scenario_screens::*;
use crate::ui_host::{
    game_calls,
    game_cpp::{Cpp, EeScreensShimText, Ffi, IntroFlag},
    game_texts, game_view, texts_calls,
};
use crate::ui_runtime::ui_objects_ffi;

/// An event of the campaign scenario select form.
pub(crate) fn run_campaign_event(event: CampaignEvent, world: &mut World) {
    campaign_event(&mut Form::model(), event, world);
}

/// An event of the scenario intro form.
pub(crate) fn run_intro_event(event: IntroEvent, world: &mut World) {
    // A queued sound event can outlive its screen. Never start a recording with no owner to stop it.
    if event == IntroEvent::SoundOver && !intro(|_| true) {
        return;
    }
    intro_event(&mut Form::model(), event, world);
}

/// The entry has already left the stack. Looking up ScenarioIntro here could find a different opening.
pub(crate) fn closed(mut model: Model, world: &World) {
    close_intro(&mut Form::model(), model.briefing_sound, world, |_| model.remove_backdrop());
}

/// `f` on the campaign scenario select screen's model.
fn select<R: Default>(f: impl FnOnce(&mut Model) -> R) -> R {
    on_model(ScreenId::CampaignScenario, f)
}

/// `f` on the scenario intro screen's model.
fn intro<R: Default>(f: impl FnOnce(&mut Model) -> R) -> R {
    on_model(ScreenId::ScenarioIntro, f)
}

impl CampaignView for Form {
    fn string(&mut self, id: u32, _: &mut World) -> Vec<u8> {
        game_calls::string(id)
    }
    fn difficulty(&mut self, _: &World) -> u32 {
        game_view::difficulty(&mut Ffi).cast_unsigned()
    }
    fn all_open(&mut self, _: &World) -> bool {
        game_view::all_scenarios_open(&mut Ffi)
    }
    fn scenarios(&mut self, _: &mut World) -> Vec<Vec<u8>> {
        texts_calls::campaign_scenarios(&mut Ffi)
    }
    fn completed(&mut self) -> Vec<Vec<u8>> {
        texts_calls::completed_scenarios(&mut Ffi)
    }
    fn progress(&mut self, completed: usize, scenarios: usize) -> Vec<u8> {
        texts_calls::campaign_progress(&mut Ffi, completed, scenarios)
    }
    fn description(&mut self, _: &mut World) -> Vec<u8> {
        game_view::campaign_description(&mut Ffi)
    }
}

impl CampaignHost for Form {
    fn show_difficulty(&mut self) {
        select(|m| m.set_display_mode(CampaignControl::Difficulty.number(), 1));
        select(|m| m.set_display_mode(CampaignControl::DifficultyLabel.number(), 1));
    }
    fn set_trigger(&mut self, control: CampaignControl, trigger: CampaignTrigger, event: CampaignEvent) {
        // (a button's press is the iced screen's)
        if trigger == CampaignTrigger::SelectionChanged {
            select(|m| m.set_selection_event(control.number(), event));
        }
    }
    fn clear_scenarios(&mut self) {
        select(|m| m.list_clear(CampaignControl::Scenarios.number()));
    }
    fn append_scenario(&mut self, text: &[u8]) {
        select(|m| m.list_append(CampaignControl::Scenarios.number(), text));
    }
    fn scenario_count(&mut self) -> u32 {
        select(|m| m.list_count(CampaignControl::Scenarios.number()))
    }
    fn scenario_line(&mut self, line: u32) -> Vec<u8> {
        select(|m| m.list_line(CampaignControl::Scenarios.number(), line))
    }
    fn selected_line(&mut self) -> u32 {
        select(|m| m.list_selection(CampaignControl::Scenarios.number()))
    }
    fn select_line(&mut self, line: u32) {
        pick_on_model(ScreenId::CampaignScenario, |m| m.list_select(CampaignControl::Scenarios.number(), line, true));
    }
    fn selected_campaign(&mut self) -> Vec<u8> {
        select(|m| {
            m.list_line(CampaignControl::Campaigns.number(), m.list_selection(CampaignControl::Campaigns.number()))
        })
    }
    fn clear_difficulties(&mut self) {
        select(|m| m.combo_clear(CampaignControl::Difficulty.number()));
    }
    fn append_difficulty(&mut self, text: &[u8]) {
        select(|m| m.combo_append(CampaignControl::Difficulty.number(), text));
    }
    fn selected_difficulty(&mut self) -> u32 {
        select(|m| m.combo_selection(CampaignControl::Difficulty.number()))
    }
    fn select_difficulty(&mut self, level: u32) {
        pick_on_model(ScreenId::CampaignScenario, |m| m.combo_select(CampaignControl::Difficulty.number(), level));
    }
    fn set_description(&mut self, text: &[u8]) {
        select(|m| m.set_label(CampaignControl::Description.number(), text));
    }
    fn show_progress(&mut self, text: Option<&[u8]>) {
        select(|m| m.set_display_mode(CampaignControl::Progress.number(), text.is_some().into()));
        if let Some(text) = text {
            select(|m| m.set_label(CampaignControl::Progress.number(), text));
        }
    }
    fn remove_map(&mut self) {
        select(|m| m.remove_backdrop());
    }
    fn show_map(&mut self) {
        game_calls::campaign_backdrop(&mut Ffi, |_, file| model_set_backdrop(ScreenId::CampaignScenario, file));
    }
    fn open_intro(&mut self, world: &mut World) {
        ui_objects_ffi::open_form(ScreenId::ScenarioIntro, world);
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
    fn campaign_name(&mut self, _: &mut World) -> Vec<u8> {
        game_view::campaign_name(&mut Ffi)
    }
    fn set_campaign_name(&mut self, name: &[u8]) {
        Ffi.tp_campaign_name(EeScreensShimText::of(name));
    }
    fn set_scenario_name(&mut self, name: &[u8]) {
        Ffi.tp_cs_scenario_name(EeScreensShimText::of(name));
    }
    fn campaign_extension(&mut self) -> Vec<u8> {
        game_view::campaign_extension(&mut Ffi)
    }
    fn built_in(&mut self, name: &[u8]) -> Option<u32> {
        Some(Ffi.cem_built_in(EeScreensShimText::of(name))).filter(|&checksum| checksum != 0)
    }
    fn load_campaign(&mut self, name: &[u8]) -> Result<(), Vec<u8>> {
        if game_texts::load_campaign(&mut Ffi, name) {
            Ok(())
        } else {
            Err(game_view::campaign_error(&mut Ffi))
        }
    }
    fn update_checksum(&mut self) {
        Ffi.campaign_update_checksum();
    }
    fn checksum(&mut self) -> u32 {
        game_view::campaign_checksum(&mut Ffi)
    }
    fn add_archive(&mut self, valid: bool, file: &[u8]) -> bool {
        game_texts::add_campaign_archive(&mut Ffi, valid, file)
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
    fn string(&mut self, id: u32, _: &mut World) -> Vec<u8> {
        game_calls::string(id)
    }
    fn text(&mut self, page: IntroPage, _: &mut World) -> Vec<u8> {
        game_view::intro_text(&mut Ffi, page)
    }
    fn flags(&mut self, _: &World) -> IntroFlags {
        game_view::intro_flags(&mut Ffi)
    }
    fn open_map(&mut self) -> bool {
        Ffi.intro_open_map()
    }
    fn open_sound(&mut self) -> bool {
        Ffi.intro_open_sound()
    }
}

impl IntroHost for Form {
    fn briefing_sound(&mut self) -> Option<InstanceId> {
        intro(|m| m.briefing_sound)
    }
    fn set_briefing_sound(&mut self, sound: Option<InstanceId>) {
        intro(|m| m.briefing_sound = sound);
    }
    fn show_title(&mut self, text: Option<&[u8]>) {
        if let Some(text) = text {
            intro(|m| m.set_label(IntroControl::Title.number(), text));
        }
        intro(|m| m.set_display_mode(IntroControl::Title.number(), text.is_some().into()));
    }
    fn show_button(&mut self, control: IntroControl, visible: bool) {
        intro(|m| m.set_display_mode(control.number(), visible.into()));
    }
    fn enable_buttons(&mut self) {
        intro(|m| m.set_group_enabled(0, true));
    }
    fn show_background(&mut self, background: IntroBackground, visible: bool) {
        intro(|m| m.set_background_visible(background as u32, visible));
    }
    fn set_tab_stop(&mut self, stop: u32) {
        intro(|m| m.set_tab_stop(stop));
    }
    fn set_text(&mut self, text: &[u8]) {
        intro(|m| m.set_label(IntroControl::Text.number(), text));
    }
    fn clear_text(&mut self) {
        intro(|m| m.label_clear(IntroControl::Text.number()));
    }
    fn text_lines(&mut self) -> u32 {
        intro(|m| m.label_line_count(IntroControl::Text.number()))
    }
    fn scroll_to(&mut self, line: u32) {
        intro(|m| m.set_label_start_line(IntroControl::Text.number(), line));
    }
    fn remove_map(&mut self) {
        intro(|m| m.remove_backdrop());
    }
    fn show_map(&mut self) {
        let mut c = Ffi;
        let file = game_calls::intro_map_file(&mut c);
        if model_backdrop_file(ScreenId::ScenarioIntro).as_deref() != Some(file.as_slice()) {
            intro(|m| m.remove_backdrop());
            if c.intro_open_map() {
                model_set_backdrop(ScreenId::ScenarioIntro, &file);
            }
        }
    }
    fn post_event(&mut self, event: IntroEvent, _: &mut World) {
        game_calls::post_event(&mut Ffi, event);
    }
    fn queue_event(&mut self, event: IntroEvent) {
        crate::iced_ui::queue_nav_event(event);
    }
    fn open_scenario_load(&mut self, world: &mut World) {
        ui_objects_ffi::open_form(ScreenId::ScenarioPicker, world);
    }
    fn open_main_game(&mut self) {
        ui_objects_ffi::open_main_game();
    }
    fn close_screen(&mut self) {
        ui_objects_ffi::close_form();
    }
    fn stop_blinking(&mut self) {
        game_calls::blink_briefing(&mut Ffi, false);
    }
    fn sleep(&mut self, milliseconds: u32) {
        ee_base::plat_core::time::sleep(milliseconds);
    }

    fn stop_sound(&mut self, sound: InstanceId, _: &World) {
        game_view::stop_sound(&mut Ffi, sound);
    }
    fn play_sound(&mut self) -> Option<InstanceId> {
        game_calls::si_play_sound(&mut Ffi)
    }
    fn set_sound_latency(&mut self, milliseconds: u32, _: &World) {
        game_view::set_sound_latency(&mut Ffi, milliseconds);
    }
    fn mute(&mut self, _: &World) {
        game_view::set_master_volume(&mut Ffi, 0.0);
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
