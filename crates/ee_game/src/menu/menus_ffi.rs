//! Live menu host and compatibility adapter for queued screen events.
//! Front-end commands apply typed effects directly. Other controllers share
//! the model adapters here.

use crate::iced_ui::custom_campaign::{CTL_CAMPAIGN_LIST, FORM_CUSTOM_CAMPAIGN};
use crate::iced_ui::nav::Model;
use crate::ui_runtime::world_form::FormKey;
use std::cell::RefCell;

use crate::menu::menu_event::MenuEvent;
use crate::menu::menus::*;
use crate::menu::single_player::EeScreensSinglePlayerSlot;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimText, Ffi};
use crate::ui_host::{game_calls, game_texts, game_view};

thread_local! {
    /// The menus' state (the UI thread's; borrowed only around its own reads and writes).
    pub(crate) static MENUS: RefCell<Menus> = const { RefCell::new(Menus {
    descriptions: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
    first_scenarios: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
}) };
}

/// Model-backed menus have no world form.
pub(crate) struct Form(pub(crate) Option<FormKey>);

/// A model-backed screen's form (`iced_ui::nav`): never created; its controls are its screen's model's.
pub(crate) fn model_backed(form: u32) -> bool {
    crate::iced_ui::nav::model_backed(form).is_some()
}

/// `f` on the model of the screen `form`; the default answer, and nothing done, while it is not open.
pub(crate) fn on_model<R: Default>(form: u32, f: impl FnOnce(&mut Model) -> R) -> R {
    crate::iced_ui::with_nav_model(form, f).unwrap_or_default()
}

/// `f` picks a line or a button on the model of the screen `form`: the event hung on it is queued for the UI thread.
pub(crate) fn pick_on_model(form: u32, f: impl FnOnce(&mut Model) -> Option<MenuEvent>) {
    if let Some(event) = on_model(form, f) {
        crate::iced_ui::queue_nav_event(event);
    }
}

/// The map picture of file `file` as the backdrop of the model-backed screen of form `form` (the picture found and
/// decoded as the toolkit's map background finds and decodes its own).
pub(crate) fn model_set_backdrop(form: u32, file: &[u8]) {
    let picture = crate::ui_host::tk_direct::map_picture(file);
    crate::iced_ui::with_nav_model(form, |m| m.set_backdrop(file, picture));
}

/// The file of the map backdrop of the model-backed screen of form `form`, if it has one.
pub(crate) fn model_backdrop_file(form: u32) -> Option<Vec<u8>> {
    crate::iced_ui::with_nav_model(form, |m| m.backdrop_file().map(<[u8]>::to_vec)).flatten()
}

impl Form {
    /// Host for menu events whose controls and state live on the navigation stack.
    pub(crate) fn model() -> Self {
        Self(None)
    }

    pub(crate) fn word(&self) -> usize {
        FormKey::word(self.0)
    }

    /// `f` on the top screen's model, for a host without a form.
    pub(crate) fn on_top(&self, f: impl FnOnce(&mut Model)) {
        if let (None, Some(form)) = (self.0, crate::iced_ui::nav_top_form()) {
            on_model(form, f);
        }
    }

    /// The text of a label of the top screen, or of the screen pushed last under a world form.
    pub(crate) fn set_label(&self, control: u32, text: &[u8]) {
        if self.0.is_some() {
            return;
        }
        if let Some(form) = crate::iced_ui::nav_top_form().or_else(crate::iced_ui::nav_event_form) {
            on_model(form, |m| m.set_label(control, text));
        }
    }
}

impl crate::menu::custom_campaign::CustomCampaignHost for Form {
    fn reset_list(&mut self) {
        crate::iced_ui::with_nav_model(FORM_CUSTOM_CAMPAIGN, |model| {
            model.set_selection_event(CTL_CAMPAIGN_LIST, crate::menu::custom_campaign::Command::SelectionChanged);
            model.list_clear(CTL_CAMPAIGN_LIST);
        });
    }
    fn files(&mut self, _: &mut ee_sim::World) -> Vec<Vec<u8>> {
        crate::ui_host::texts_calls::campaign_files(&mut Ffi)
    }
    fn extension(&mut self, _: &mut ee_sim::World) -> Vec<u8> {
        game_view::campaign_extension(&mut Ffi)
    }
    fn built_in(&mut self, name: &[u8], world: &mut ee_sim::World) -> bool {
        Ffi.tp_campaign_built_in(EeScreensShimText::of(name), world) != 0
    }
    fn append(&mut self, name: &[u8]) {
        crate::iced_ui::with_nav_model(FORM_CUSTOM_CAMPAIGN, |model| model.list_append(CTL_CAMPAIGN_LIST, name));
    }
    fn select_first(&mut self) {
        pick_on_model(FORM_CUSTOM_CAMPAIGN, |model| model.list_select(CTL_CAMPAIGN_LIST, 0, true));
    }
    fn selected(&mut self) -> Vec<u8> {
        crate::iced_ui::with_nav_model(FORM_CUSTOM_CAMPAIGN, |model| {
            let line = model.list_selection(CTL_CAMPAIGN_LIST);
            model.list_line(CTL_CAMPAIGN_LIST, line)
        })
        .unwrap_or_default()
    }
    fn load(
        &mut self,
        name: &[u8],
        world: &mut ee_sim::World,
    ) -> Result<crate::menu::custom_campaign::Campaign, Vec<u8>> {
        match self.campaign_info(name, world) {
            Some((description, first)) => {
                Ok(crate::menu::custom_campaign::Campaign { name: name.to_vec(), first, description })
            }
            None => Err(game_view::campaign_error(&mut Ffi)),
        }
    }
    fn publish(&mut self, campaign: crate::menu::custom_campaign::Campaign, world: &mut ee_sim::World) {
        self.set_campaign(CampaignField::Name, &campaign.name, world);
        self.set_campaign(CampaignField::FirstScenario, &campaign.first, world);
        self.set_campaign(CampaignField::Description, &campaign.description, world);
    }
    fn show_description(&mut self, text: &[u8]) {
        crate::iced_ui::with_nav_model(FORM_CUSTOM_CAMPAIGN, |model| {
            model.set_label(crate::menu::custom_campaign::CC_DESCRIPTION, text)
        });
    }
    fn no_campaigns(&mut self, text: &[u8], _: &mut ee_sim::World) {
        Ffi.tp_message_none_found(EeScreensShimText::of(text));
    }
    fn prepare_scenarios(&mut self, world: &mut ee_sim::World) {
        self.apply(MenuEffect::UnlockScenarios(false), world);
    }
    fn please_wait(&mut self, text: &[u8], world: &mut ee_sim::World) {
        self.message(text, false, world);
    }
    fn open_scenarios(&mut self, world: &mut ee_sim::World) {
        self.open_form(crate::iced_ui::FORM_CAMPAIGN_SCENARIO, world);
    }
    fn close_screen(&mut self, _world: &mut ee_sim::World) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }
    fn string(&mut self, id: u32, world: &mut ee_sim::World) -> Vec<u8> {
        MenuHost::string(self, id, world)
    }
    fn string_checked(&mut self, id: u32, world: &mut ee_sim::World) -> Option<Vec<u8>> {
        MenuHost::string_checked(self, id, world)
    }
}

impl MenuHost for Form {
    fn push(&mut self, form: u32, sim_world: &mut ee_sim::World) {
        crate::iced_ui::nav_push(form, sim_world);
    }
    fn pop(&mut self, sim_world: &mut ee_sim::World) {
        crate::iced_ui::nav_pop(sim_world);
    }
    fn switch_to(&mut self, form: u32, _world: &mut ee_sim::World) {
        crate::ui_runtime::ui_objects_ffi::switch_to(form);
    }
    fn set_open_event(&mut self, form: u32, event: MenuEvent, _: &mut ee_sim::World) {
        match event {
            MenuEvent::Settings(event) => crate::menu::settings_form_ffi::set_open_event(event),
            event => crate::iced_ui::set_open_event(form, event.number()),
        }
    }
    fn edit_text(&mut self, control: u32) -> Vec<u8> {
        crate::iced_ui::nav_edit_text(control)
    }
    fn set_edit_text(&mut self, control: u32, text: &[u8]) {
        crate::iced_ui::nav_set_edit_text(control, text);
    }
    // (a screen's close event is fixed in the navigation)
    fn set_close_event(&mut self, _: u32, _: MenuEvent, _: &mut ee_sim::World) {}
    fn open_form(&mut self, form: u32, sim_world: &mut ee_sim::World) {
        crate::ui_runtime::ui_objects_ffi::open_form(form, sim_world);
    }
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        game_calls::string(id)
    }
    fn string_checked(&mut self, id: u32, _: &mut ee_sim::World) -> Option<Vec<u8>> {
        crate::hud::hud_direct::resource_string(id.into()).map(|text| text.to_vec())
    }
    fn message(&mut self, text: &[u8], last: bool, _: &mut ee_sim::World) {
        Ffi.tp_message(EeScreensShimText::of(text), last);
    }
    fn text(&mut self, field: MenuText, _: &mut ee_sim::World) -> Vec<u8> {
        match field {
            MenuText::Version => game_view::game_version(&mut Ffi),
            MenuText::Player => game_view::own_name(&mut Ffi),
            MenuText::Campaign(campaign) => game_view::built_in_campaign(&mut Ffi, campaign),
        }
    }
    fn set_campaign(&mut self, field: CampaignField, text: &[u8], _sim_world: &mut ee_sim::World) {
        let text = EeScreensShimText::of(text);
        match field {
            CampaignField::Name => Ffi.tp_campaign_name(text),
            CampaignField::Description => Ffi.tp_campaign_description(text),
            CampaignField::FirstScenario => Ffi.tp_campaign_first(text),
        }
    }
    fn campaign_info(&mut self, name: &[u8], sim_world: &mut ee_sim::World) -> Option<(Vec<u8>, Vec<u8>)> {
        if !game_texts::load_campaign(&mut Ffi, name, sim_world) {
            return None;
        }
        Some((game_view::loaded_campaign_description(&mut Ffi), game_view::loaded_campaign_first(&mut Ffi)))
    }
    fn set_player_name(&mut self, name: &[u8], _: &mut ee_sim::World) {
        Ffi.tp_player(EeScreensShimText::of(name));
    }
    fn apply(&mut self, effect: MenuEffect, sim_world: &mut ee_sim::World) {
        use crate::ui_runtime::ui_objects;
        let mut game = Ffi;
        match effect {
            MenuEffect::Quit => {
                ui_objects::UiSignal::Quit.post();
            }
            MenuEffect::OpenLobby => game.rc_external_lobby(),
            MenuEffect::LeaveEditor => {
                if let Some(manager) = ui_objects::manager() {
                    manager.set_in_editor(false, sim_world);
                }
            }
            MenuEffect::Multiplayer(enabled) => game.sc_game_state_multiplayer(enabled),
            MenuEffect::DeleteEditor => {
                if let Some(manager) = game.tp_ui_manager() {
                    game.rc_delete_editor(manager, sim_world);
                }
            }
            // AoC has no EE1 service object. The historical replay host does.
            MenuEffect::DisconnectLegacyLobby => {}
            MenuEffect::CreateEditor => {
                if let Some(manager) = game.tp_ui_manager() {
                    game.rc_create_editor(manager, sim_world);
                }
            }
            MenuEffect::StartEditor => {
                if let Some(manager) = game.tp_ui_manager() {
                    game.rc_start_editor(manager, sim_world);
                }
            }
            MenuEffect::NewCivilization => game_calls::new_civilization(&mut game),
            MenuEffect::ForgetMainForm => game.rc_forget_main_form(),
            MenuEffect::BeginOptions => game_calls::begin_random_map(&mut game, sim_world),
            MenuEffect::ReleaseOptions => game.lobby_options_write_unlock(sim_world),
            MenuEffect::ShowSinglePlayer => game.rc_show_single_player(sim_world),
            MenuEffect::UnlockScenarios(all) => game.rc_campaign_all_open(all),
        }
    }
    fn lobby_fill(
        &mut self,
        slots: &[EeScreensSinglePlayerSlot; 16],
        human: &[u8],
        computer: &[u8],
        sim_world: &ee_sim::World,
    ) {
        crate::lobby::lobby_calls::fill(&mut crate::ui_host::game_cpp::Ffi, slots, human, computer, sim_world)
    }
    fn start_local_server(&mut self, human: &[u8], _: &mut ee_sim::World) {
        let owner = crate::ui_runtime::ui_objects::ui().expect("active menu interface").owner;
        game_texts::start_local_server(&mut Ffi, human, owner);
    }
}

/// Dispatch a screen event on the retained world form or a model-backed menu.
pub(crate) fn ee_screens_event(event: MenuEvent, form: Option<FormKey>, sim_world: &mut ee_sim::World) -> i32 {
    let mut host = Form(form);
    let event = match event {
        MenuEvent::Menu(command) => {
            MENUS.with(|state| execute(&mut host, state, command, sim_world));
            return 0;
        }
        MenuEvent::Options(event) => {
            return crate::menu::main_game_options_ffi::dispatch(&mut host, event, sim_world);
        }
        MenuEvent::Chat(event) => return crate::menu::chat::input_event(&mut host, event, sim_world),
        MenuEvent::ChatLog(event) => {
            crate::menu::chat::log_event(&mut host, event, sim_world);
            return 0;
        }
        MenuEvent::Diplomacy(event) => {
            crate::menu::diplomacy::dispatch(&mut host, event, sim_world);
            return 0;
        }
        MenuEvent::PostGame(event) => {
            crate::menu::post_game_ffi::dispatch(event, sim_world);
            return 0;
        }
        MenuEvent::DebugSound(command) => {
            return if crate::menu::debug_sound_ffi::execute(command, sim_world) { 0 } else { 3 };
        }
        MenuEvent::CustomCampaign(command) => {
            crate::menu::custom_campaign::execute(&mut host, command, sim_world);
            return 0;
        }
        MenuEvent::CampaignScenarios(event) => {
            crate::menu::scenario_screens_ffi::run_campaign_event(event, sim_world);
            return 0;
        }
        MenuEvent::ScenarioIntro(event) => {
            crate::menu::scenario_screens_ffi::run_intro_event(event, sim_world);
            return 0;
        }
        MenuEvent::SaveLoad(event) => {
            crate::menu::save_load_ffi::dispatch(&mut host, event, sim_world);
            return 0;
        }
        MenuEvent::CampaignEditor(event) => return crate::menu::campaign_editor_ffi::dispatch(event, sim_world),
        MenuEvent::Settings(event) => return crate::menu::settings_form_ffi::dispatch(event, sim_world),
        MenuEvent::Numbered(number) => number,
    };
    // (first: its posted loads' codes carry a slot in bits 16..23)
    if let Some(result) = crate::civilization::civ_choice_ffi::dispatch(event, sim_world) {
        return result;
    }
    if let Some(result) = crate::editor::scenario_editor_ffi::dispatch(host.word(), event, sim_world) {
        return result;
    }
    if crate::lobby::lobby_form_ffi::dispatch(event, sim_world) {
        return 0;
    }
    if let Some(result) = crate::civilization::civ_builder_ffi::dispatch(event, sim_world) {
        return result;
    }
    0
}

#[cfg(test)]
#[path = "menus_ffi_tests.rs"]
mod tests;
