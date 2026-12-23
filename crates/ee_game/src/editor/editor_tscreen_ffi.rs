//! Trigger tab lifetime and dispatch to the five detail pages.
//! The surrounding form owns the model shared by their iced views.

use crate::editor::editor_area::AreaMode;
use crate::editor::editor_form::FormCommand;
use crate::editor::editor_subscreens::TypeChoice;
use crate::editor::editor_trigger::StatementAction;
use crate::editor::editor_tscreen::*;
use crate::editor::editor_tsubs::*;
use crate::ui_runtime::world_form::FormKey;

struct Host<'a>(&'a TriggerPages);

use crate::editor::{
    editor_area_ffi::AreaPage,
    editor_object_ffi::ObjectPage,
    editor_subscreens_ffi::{ConditionPage, EffectPage},
    editor_trigger_ffi::TriggerPage,
};

impl TriggerHost for Host<'_> {
    fn set_view(&mut self, enter: bool, sim_world: &mut ee_sim::World) {
        use crate::ui_host::game_cpp::{Cpp as _, Ffi};
        let view = game_view(enter);
        if enter {
            let [left, top, right, bottom] = view;
            Ffi.set_game_view(left, top, right, bottom);
        }
        crate::editor::editor_calls::run_form_command(
            FormCommand::SetView { rectangle: view, hidden: false },
            sim_world,
        );
        self.0.camera.set_scene_current(false);
        self.0.camera.set_following(false);
        self.0.camera.set_lists_current(false);
        self.redraw();
    }
    fn entry_names(&mut self, page: TriggerSubScreen, sim_world: &mut ee_sim::World) -> Vec<String> {
        use ee_sim::scenario::lists::*;
        let list = match page {
            TriggerSubScreen::Triggers => NameList::Triggers,
            TriggerSubScreen::Conditions => NameList::UserConditions,
            TriggerSubScreen::Effects => NameList::UserEffects,
            TriggerSubScreen::Objects => NameList::UserObjects,
            TriggerSubScreen::Areas => NameList::UserAreas,
        };
        crate::editor::editor_scenario_lists::display_names(self.0.owner, list, sim_world)
    }

    fn page_event(&mut self, page: TriggerSubScreen, event: PageEvent, sim_world: &mut ee_sim::World) {
        self.0.page_event(page, event, sim_world);
    }
    fn selection(&mut self, page: TriggerSubScreen) -> (u32, bool) {
        self.0.sub(page)
    }
    fn set_selection(&mut self, page: TriggerSubScreen, entry: Option<u32>, valid: Option<bool>) {
        self.0.pages.get(page).set(entry, valid);
    }
    fn set_storing(&mut self, storing: bool) {
        self.0.owner.ui.showing_trigger.store(!storing, std::sync::atomic::Ordering::Release);
    }
    fn show_debug_ids(&mut self, sim_world: &ee_sim::World) -> bool {
        crate::editor::editor_world::current_manager(sim_world)
            .and_then(|manager| sim_world.scenario().manager(manager))
            .is_some_and(|manager| manager.fields.mShowDebugIDs)
    }
    fn redraw(&mut self) {
        crate::frame::request_redraw();
    }
}

/// All five detail pages live until the last dispatch has returned.
pub(crate) struct TriggerPages {
    owner: &'static crate::sim_world::WorldCell,
    camera: std::sync::Arc<ee_render::camera::GameCamera>,
    // Fields drop in declaration order. The object page releases its selection
    // actions while the area page and the parent tab are still alive.
    trigger: TriggerPage,
    condition: ConditionPage,
    effect: EffectPage,
    object: ObjectPage,
    area: AreaPage,
    tab: TriggerTab,
    pages: Subs,
}

impl TriggerPages {
    /// Reserve the logical slots and create the pages in the original order.
    pub(crate) fn new(form: FormKey, index: &mut u32, sim_world: &mut ee_sim::World) -> Self {
        let (model, owner, session) = crate::editor::editor_form_ffi::building_tab(form);
        let tab = TriggerTab::new(index, model.clone());
        let pages = Self {
            owner,
            camera: owner.camera.clone(),
            trigger: TriggerPage::new(owner, index, model.clone()),
            condition: ConditionPage::new(index, model.clone(), owner, session.graphic_effects.clone()),
            effect: EffectPage::new(index, model.clone(), owner, session.graphic_effects.clone()),
            object: ObjectPage::new(index, model.clone(), owner, sim_world),
            area: AreaPage::new(owner, index, model),
            tab,
            pages: Subs::default(),
        };
        pages.tab.finish();
        pages
    }

    /// The page `page`'s selected entry, and whether it has one.
    pub(crate) fn sub(&self, page: TriggerSubScreen) -> (u32, bool) {
        self.pages.get(page).current()
    }

    pub(crate) fn select(&self, page: TriggerSubScreen, entry: u32) {
        self.pages.get(page).set(Some(entry), None);
    }

    /// The page's selected entry: the last one when it is no longer selected.
    fn entry(&self, page: TriggerSubScreen) -> u32 {
        self.sub(page).0
    }

    pub(crate) fn page_event(&self, page: TriggerSubScreen, event: PageEvent, sim_world: &mut ee_sim::World) {
        let entry = self.entry(page);
        match page {
            TriggerSubScreen::Triggers => self.trigger.event(event, entry, sim_world),
            TriggerSubScreen::Conditions => self.condition.event(event, entry, sim_world),
            TriggerSubScreen::Effects => self.effect.event(event, entry, sim_world),
            TriggerSubScreen::Objects => self.object.event(event, entry, sim_world),
            TriggerSubScreen::Areas => self.area.event(event, entry, sim_world),
        }
    }

    // ---- the pages' own controls

    pub(crate) fn statement_action(&self, action: StatementAction, sim_world: &mut ee_sim::World) {
        self.trigger.statement_action(action, self.entry(TriggerSubScreen::Triggers), sim_world);
    }

    /// The type chosen in the shared model shown on its page.
    pub(crate) fn change_type(&self, choice: TypeChoice, sim_world: &mut ee_sim::World) {
        match choice {
            TypeChoice::Condition(_) => self.condition.change_type(self.entry(TriggerSubScreen::Conditions), sim_world),
            TypeChoice::Effect(_) => self.effect.change_type(self.entry(TriggerSubScreen::Effects), sim_world),
        }
    }

    pub(crate) fn change_effect_action(&self, sim_world: &mut ee_sim::World) {
        self.effect.change_action(self.entry(TriggerSubScreen::Effects), sim_world);
    }

    pub(crate) fn show_ai_attribute(&self, sim_world: &mut ee_sim::World) {
        self.effect.show_ai_attribute(sim_world);
    }

    pub(crate) fn choose_effect_radio(&self, index: usize, sim_world: &mut ee_sim::World) {
        self.effect.choose_radio(index, sim_world);
    }

    pub(crate) fn update_object_selection(&self, sim_world: &mut ee_sim::World) {
        self.object.update_selection(self.entry(TriggerSubScreen::Objects), sim_world);
    }

    pub(crate) fn object_on_map(&self) -> bool {
        self.object.is_select_on_map()
    }

    pub(crate) fn set_object_on_map(&self, on_map: bool, sim_world: &mut ee_sim::World) {
        self.object.set_select_on_map(on_map, sim_world);
    }

    pub(crate) fn clear_object_unit_list(&self) {
        self.object.clear_unit_list();
    }

    pub(crate) fn clear_object_unit_ids(&self) {
        self.object.clear_unit_ids();
    }

    pub(crate) fn set_area_mode(&self, mode: AreaMode) {
        self.area.set_mode(mode);
    }

    pub(crate) fn handle(&self, command: TriggerCommand, sim_world: &mut ee_sim::World) {
        let t = &self.tab;
        let h = &mut Host(self);
        match command {
            TriggerCommand::AlphaSort => t.alpha_sort(h, sim_world),
            TriggerCommand::SelectEntry => t.select_entry(h, sim_world),
            TriggerCommand::Leave => t.leave(h, sim_world),
            TriggerCommand::Update => t.update(h, sim_world),
            TriggerCommand::DecPriority => t.dec_priority(h, sim_world),
            TriggerCommand::DeleteEntry => t.delete_entry(h, sim_world),
            TriggerCommand::DuplicateEntry => t.duplicate_entry(h, sim_world),
            TriggerCommand::ShowTab(a) => t.show_tab(h, a, sim_world),
            TriggerCommand::StoreEntry => t.store_entry(h, sim_world),
            TriggerCommand::Disable => t.disable(h, sim_world),
            TriggerCommand::ShowText(show) => t.show_text(show),
            TriggerCommand::ShowAlphaSort(show) => t.show_alpha_sort(show),
            TriggerCommand::ShowSelection => t.show_selection(h, sim_world),
            TriggerCommand::IncPriority => t.inc_priority(h, sim_world),
            TriggerCommand::NewEntry => t.new_entry(h, sim_world),
            TriggerCommand::Enter => t.enter(h, sim_world),
            TriggerCommand::SelectName => t.select_name(h, sim_world),
            TriggerCommand::Enable => t.enable(h, sim_world),
            TriggerCommand::UpdateKeys => t.when_selected(h, PageEvent::UpdateKeys, sim_world),
            TriggerCommand::MouseMove(point) => t.when_selected(h, PageEvent::MouseMove(point), sim_world),
            TriggerCommand::RefreshScreen => t.when_selected(h, PageEvent::Refresh, sim_world),
            TriggerCommand::ChooseEntry(a) => t.choose_entry(h, a, sim_world),
        }
    }
}
