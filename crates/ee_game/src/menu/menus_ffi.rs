//! Live menu host and compatibility adapter for queued screen events.
//! Front-end commands apply typed effects directly. Other controllers share
//! the model adapters here.

use crate::iced_ui::custom_campaign::{CTL_CAMPAIGN_LIST, FORM_CUSTOM_CAMPAIGN};
use crate::ui_runtime::world_form::FormKey;
use std::sync::Mutex;

use crate::menu::menus::*;
use crate::menu::single_player::EeScreensSinglePlayerSlot;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimText, Ffi};
use crate::ui_host::{game_calls, game_texts, game_view};

/// The menus' state (the UI thread's; locked only around its own reads and writes).
pub(crate) static MENUS: Mutex<Menus> = Mutex::new(Menus {
    descriptions: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
    first_scenarios: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
});

/// Model-backed menus have no world form.
pub(crate) struct Form(pub(crate) Option<FormKey>);

/// A model-backed screen's form (`iced_ui::nav`): never created; its controls are its screen's model's.
pub(crate) fn model_backed(form: u32) -> bool {
    crate::iced_ui::nav::model_backed(form).is_some()
}

/// A call on a control of a model-backed screen's form: what the toolkit's list, label and trigger calls did, now on
/// the screen's model (`iced_ui::nav::Model`).
pub(crate) enum ControlCall<'a> {
    ListClear,
    ListCount,
    /// `ChangeSelectionIndex(line, true, false)`: the selection-changed trigger's event fires
    ListSelect(u32),
    ListSelection,
    ListLine(u32),
    ListAppend(&'a [u8]),
    /// a text label's `DeleteArray` and `AppendText`
    SetLabel(&'a [u8]),
    /// `SetTriggerEvent(kListSelectionChanged, event)` on a list or a combo box (a button's trigger is the iced
    /// screen's own press)
    SetSelectionEvent(u32),
    /// a combo box's `DeleteAllEntries`
    ComboClear,
    ComboAppend(&'a [u8]),
    /// `SetCurrentSelection(line)`: the selection-changed trigger's event fires
    ComboSelect(u32),
    /// `SetDisplayMode(mode)`
    DisplayMode(u32),
    /// `SetTriggerEvent(trigger, event)` on a control
    Trigger(crate::iced_ui::nav::Trigger, u32),
    /// `SetStringTableID(id)`: the control's help string
    StringId(u32),
    /// the form's `AddHotKey` and `RemoveAllHotKeys`
    HotKey(crate::iced_ui::nav::HotKey),
    ClearHotKeys,
    /// a radio button's `Check` (the event hung on its check fires when it was not checked) and `GetIsChecked`
    CheckRadio,
    RadioChecked,
    /// an edit box's text (`GetText`)
    EditText,
    /// the form's map backdrop's `RemoveBackground` (background -2; the control is unused)
    RemoveBackdrop,
    /// a background's `SetVisibility` (the control is the background's id)
    BackgroundVisible(bool),
    /// an entity group's `Enable` / `Disable` (the control is the group)
    GroupEnabled(bool),
    /// the form's `SetTabStop(stop)` (the control is unused)
    TabStop(u32),
    /// a text label's `DeleteArray`, `GetLineCount` and `SetStartingDisplayLine(line)`
    LabelClear,
    LabelLineCount,
    LabelStartLine(u32),
    /// `GetCurrentSelection` as the load and save screens read it: the selection, `u32::MAX` without one
    ListSelected,
    /// a file list's `CreateEntries` (its lines found by [`crate::menu::save_load_ffi::file_lines`]) and the line
    /// equal to `select` chosen (`ChangeSelectionIndex(line, true, false)`: its selection event fires)
    FillFiles {
        lines: Vec<Vec<u8>>,
        source: crate::iced_ui::nav::FileSource,
        select: &'a [u8],
    },
    /// an edit box's `SetText`
    SetEdit(&'a [u8]),
}

/// The answer of a [`ControlCall`].
pub(crate) enum ControlAnswer {
    Value(u32),
    Text(Vec<u8>),
}

/// A call on control `control` of the model-backed screen of form `form`; a list's selection fires the event hung on
/// its trigger as the toolkit list did (queued for the UI thread).
pub(crate) fn control_call(form: u32, control: u32, call: ControlCall<'_>) -> ControlAnswer {
    let (answer, fired) =
        crate::iced_ui::with_nav_model(form, |m| apply(m, control, call)).unwrap_or((ControlAnswer::Value(0), None));
    if let Some(event) = fired {
        crate::iced_ui::queue_nav_event(event);
    }
    answer
}

/// A [`ControlCall`] on control `control` of the screen model `m` -> its answer and the event it fired, if any.
fn apply(m: &mut crate::iced_ui::nav::Model, control: u32, call: ControlCall<'_>) -> (ControlAnswer, Option<u32>) {
    use ControlAnswer::{Text, Value};
    match call {
        ControlCall::ListClear => {
            m.list_clear(control);
            (Value(0), None)
        }
        ControlCall::ListCount => (Value(m.list_count(control)), None),
        ControlCall::ListSelect(line) => (Value(0), m.list_select(control, line, true)),
        ControlCall::ListSelection => (Value(m.list_selection(control)), None),
        ControlCall::ListLine(line) => (Text(m.list_line(control, line)), None),
        ControlCall::ListAppend(text) => {
            m.list_append(control, text);
            (Value(0), None)
        }
        ControlCall::SetLabel(text) => {
            m.set_label(control, text);
            (Value(0), None)
        }
        ControlCall::SetSelectionEvent(event) => {
            m.set_selection_event(control, event);
            (Value(0), None)
        }
        ControlCall::ComboClear => {
            m.combo_clear(control);
            (Value(0), None)
        }
        ControlCall::ComboAppend(text) => {
            m.combo_append(control, text);
            (Value(0), None)
        }
        ControlCall::ComboSelect(line) => (Value(0), m.combo_select(control, line)),
        ControlCall::DisplayMode(mode) => {
            m.set_display_mode(control, mode);
            (Value(0), None)
        }
        ControlCall::Trigger(trigger, event) => {
            m.set_trigger(control, trigger, event);
            (Value(0), None)
        }
        ControlCall::StringId(id) => {
            m.set_string_id(control, id);
            (Value(0), None)
        }
        ControlCall::HotKey(hot_key) => {
            m.add_hot_key(hot_key);
            (Value(0), None)
        }
        ControlCall::ClearHotKeys => {
            m.clear_hot_keys();
            (Value(0), None)
        }
        ControlCall::CheckRadio => (Value(0), m.check_radio(control)),
        ControlCall::RadioChecked => (Value(m.radio_checked(control) as u32), None),
        ControlCall::EditText => (Text(m.edit_text(control)), None),
        ControlCall::RemoveBackdrop => {
            m.remove_backdrop();
            (Value(0), None)
        }
        ControlCall::BackgroundVisible(visible) => {
            m.set_background_visible(control, visible);
            (Value(0), None)
        }
        ControlCall::GroupEnabled(enabled) => {
            m.set_group_enabled(control, enabled);
            (Value(0), None)
        }
        ControlCall::TabStop(stop) => {
            m.set_tab_stop(stop);
            (Value(0), None)
        }
        ControlCall::LabelClear => {
            m.label_clear(control);
            (Value(0), None)
        }
        ControlCall::LabelLineCount => (Value(m.label_line_count(control)), None),
        ControlCall::LabelStartLine(line) => {
            m.set_label_start_line(control, line);
            (Value(0), None)
        }
        ControlCall::ListSelected => (Value(m.list_selection_checked(control).unwrap_or(u32::MAX)), None),
        ControlCall::FillFiles { lines, source, select } => {
            m.fill_files(control, lines, source);
            let fired = m.list_find(control, select).and_then(|line| m.list_select(control, line, true));
            (Value(0), fired)
        }
        ControlCall::SetEdit(text) => {
            m.set_edit_text(control, text);
            (Value(0), None)
        }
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

impl ControlAnswer {
    pub(crate) fn value(self) -> u32 {
        match self {
            ControlAnswer::Value(v) => v,
            ControlAnswer::Text(_) => 0,
        }
    }
    pub(crate) fn text(self) -> Vec<u8> {
        match self {
            ControlAnswer::Text(t) => t,
            ControlAnswer::Value(_) => Vec::new(),
        }
    }
}

impl Form {
    /// Host for menu events whose controls and state live on the navigation stack.
    pub(crate) fn model() -> Self {
        Self(None)
    }

    pub(crate) fn word(&self) -> usize {
        FormKey::word(self.0)
    }

    /// A call on control `control` of the top screen's model, for a host without a form.
    pub(crate) fn on_top(&self, control: u32, call: ControlCall<'_>) {
        if let (None, Some(form)) = (self.0, crate::iced_ui::nav_top_form()) {
            control_call(form, control, call);
        }
    }

    /// The text of a label of the top screen, or of the screen pushed last under a world form.
    pub(crate) fn set_label(&self, control: u32, text: &[u8]) {
        if self.0.is_some() {
            return;
        }
        if let Some(form) = crate::iced_ui::nav_top_form().or_else(crate::iced_ui::nav_event_form) {
            control_call(form, control, ControlCall::SetLabel(text));
        }
    }
}

impl crate::menu::custom_campaign::CustomCampaignHost for Form {
    fn reset_list(&mut self) {
        crate::iced_ui::with_nav_model(FORM_CUSTOM_CAMPAIGN, |model| {
            model.set_selection_event(CTL_CAMPAIGN_LIST, crate::menu::custom_campaign::EE_SCREENS_CC_SELECT);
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
        let selected =
            crate::iced_ui::with_nav_model(FORM_CUSTOM_CAMPAIGN, |model| model.list_select(CTL_CAMPAIGN_LIST, 0, true));
        if let Some(Some(event)) = selected {
            crate::iced_ui::queue_nav_event(event);
        }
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
    fn set_open_event(&mut self, form: u32, event: u32, _: &mut ee_sim::World) {
        crate::iced_ui::set_open_event(form, event);
    }
    fn edit_text(&mut self, control: u32) -> Vec<u8> {
        crate::iced_ui::nav_edit_text(control)
    }
    fn set_edit_text(&mut self, control: u32, text: &[u8]) {
        crate::iced_ui::nav_set_edit_text(control, text);
    }
    // (a screen's close event is fixed in the navigation)
    fn set_close_event(&mut self, _: u32, _: u32, _: &mut ee_sim::World) {}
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
pub(crate) fn ee_screens_event(event: u32, form: Option<FormKey>, sim_world: &mut ee_sim::World) -> i32 {
    let mut host = Form(form);
    // (first: its posted loads' codes carry a slot in bits 16..23)
    if let Some(result) = crate::civilization::civ_choice_ffi::dispatch(event, sim_world) {
        return result;
    }
    if let Some(result) = crate::menu::campaign_editor_ffi::dispatch(event, sim_world) {
        return result;
    }
    if let Some(result) = crate::editor::scenario_editor_ffi::dispatch(host.word(), event, sim_world) {
        return result;
    }
    if let Some(result) = crate::menu::splash_ffi::dispatch(&mut host, event, sim_world) {
        return result;
    }
    if let Some(result) = crate::menu::post_game_ffi::dispatch(event, sim_world) {
        return result;
    }
    if let Some(result) = crate::menu::settings_form_ffi::dispatch(event, sim_world) {
        return result;
    }
    if crate::menu::custom_campaign::dispatch(&mut host, event, sim_world) {
        return 0;
    }
    if crate::menu::save_load_ffi::dispatch(&mut host, event, sim_world) {
        return 0;
    }
    if crate::menu::scenario_screens_ffi::dispatch(&mut host, event, sim_world) {
        return 0;
    }
    if crate::lobby::lobby_form_ffi::dispatch(event, sim_world) {
        return 0;
    }
    if let Some(result) = crate::menu::main_game_options_ffi::dispatch(&mut host, event, sim_world) {
        return result;
    }
    if let Some(result) = crate::hud::main_game_ffi::dispatch(&mut host, event, sim_world) {
        return result;
    }
    if let Some(result) = crate::menu::chat_ffi::dispatch(&mut host, event, sim_world) {
        return result;
    }
    if let Some(result) = crate::input::hot_keys_ffi::dispatch(event, sim_world) {
        return result;
    }
    if let Some(result) = crate::menu::diplomacy_ffi::dispatch(&mut host, event, sim_world) {
        return result;
    }
    if let Some(result) = crate::input::camera_ffi::dispatch(event, sim_world) {
        return result;
    }
    if let Some(result) = crate::civilization::civ_builder_ffi::dispatch(event, sim_world) {
        return result;
    }
    if let Some(result) = crate::menu::debug_sound_ffi::dispatch(event, sim_world) {
        return result;
    }
    dispatch(&mut host, &MENUS, event, sim_world);
    0
}

#[cfg(test)]
#[path = "menus_ffi_tests.rs"]
mod tests;
