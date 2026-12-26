//! The live scenario's triggers for the trigger page. No toolkit controls are allocated.

use ee_base::ustring::until_nul;
use ee_sim::ids::ScenarioElementId;
use ee_sim::scenario::kinds::{ConditionKind, Join};
use ee_sim::scenario::lists::{NameList, ScenarioElementKind};
use ee_sim::scenario::store::ScenarioLists;
use ee_sim::scenario::trigger_members::{TriggerEffect, TriggerList};

use crate::editor::editor_effects::ListEdit;
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_form_ffi::{current_tab, editor_snapshot, set_trigger_text};
use crate::editor::editor_groups::EditorPage;
use crate::editor::editor_hosts::trigger_command;
use crate::editor::editor_records::{Edit, RecordText};
use crate::editor::editor_scenario_lists::{display_names, edit_scenario_list, scenario_element};
use crate::editor::editor_trigger::*;
use crate::editor::editor_tscreen::TriggerCommand;
use crate::editor::editor_tsubs::{PageEvent, TriggerSubScreen};

struct Host(&'static crate::sim_world::WorldCell);

impl Host {
    fn commit(&self, trigger: ScenarioElementId, edit: Edit<'_>, sim_world: &mut ee_sim::World) {
        edit.commit(self.0, trigger, sim_world);
    }
}

impl TriggerPageHost for Host {
    fn activate(&mut self, sim_world: &mut ee_sim::World) {
        trigger_command(TriggerCommand::ShowText(false), sim_world);
        trigger_command(TriggerCommand::ShowAlphaSort(false), sim_world);
    }
    fn edit_list(&mut self, edit: ListEdit, sim_world: &mut ee_sim::World) {
        edit_scenario_list(ScenarioElementKind::Triggers, edit, sim_world);
    }
    fn trigger_at(&self, place: u32, sim_world: &ee_sim::World) -> Option<ScenarioElementId> {
        scenario_element(self.0, ScenarioElementKind::Triggers, place, sim_world)
    }
    fn trigger(&mut self, trigger: ScenarioElementId, sim_world: &ee_sim::World) -> StoredTrigger {
        let store = sim_world.scenario();
        // an entry gone from the store reads as an empty one
        let Some(trigger) = store.element(trigger).and_then(|element| element.as_trigger()) else {
            return StoredTrigger::default();
        };
        let fields = &trigger.fields;
        let condition = |id| {
            store.cond_entry(id).map_or_else(Default::default, |entry| ConditionClause {
                negated: entry.is_not,
                condition: entry.value,
                operator: entry.operator,
            })
        };
        let effect = |id| {
            store.eff_entry(id).map_or_else(Default::default, |entry| EffectClause {
                delay: entry.delay as i32,
                effect: entry.effect_index,
                operator: entry.operator,
            })
        };
        StoredTrigger {
            settings: TriggerSettings {
                on: fields.is_on,
                duration: fields.condition_duration,
                looping: fields.is_looping,
                cinematic: fields.is_in_cinematic,
            },
            conditions: trigger.conditions.items.iter().map(|&id| condition(id)).collect(),
            effects: trigger.effects.items.iter().map(|&id| effect(id)).collect(),
        }
    }
    fn show_texts(&mut self, trigger: ScenarioElementId, sim_world: &mut ee_sim::World) {
        trigger_command(TriggerCommand::ShowText(true), sim_world);
        for (description, text) in [(false, RecordText::TriggerName), (true, RecordText::TriggerText)] {
            set_trigger_text(description, &text.read(self.0, trigger, sim_world).unwrap_or_default());
        }
    }
    fn store_texts(&mut self, trigger: ScenarioElementId, sim_world: &mut ee_sim::World) {
        let draft = editor_snapshot().trigger_draft;
        self.commit(trigger, Edit::Text(RecordText::TriggerName, until_nul(&draft.name)), sim_world);
        self.commit(trigger, Edit::Text(RecordText::TriggerText, until_nul(&draft.description)), sim_world);
    }
    fn set_settings(&mut self, trigger: ScenarioElementId, settings: TriggerSettings, sim_world: &mut ee_sim::World) {
        self.commit(trigger, Edit::Enabled(settings.on), sim_world);
        self.commit(trigger, Edit::Duration(settings.duration), sim_world);
        self.commit(trigger, Edit::Looping(settings.looping), sim_world);
        self.commit(trigger, Edit::Cinematic(settings.cinematic), sim_world);
    }
    fn set_condition(
        &mut self,
        trigger: ScenarioElementId,
        index: usize,
        clause: ConditionClause,
        sim_world: &mut ee_sim::World,
    ) {
        let edit = Edit::Condition { index, negate: clause.negated, value: clause.condition };
        self.commit(trigger, edit, sim_world);
    }
    fn set_effect(
        &mut self,
        trigger: ScenarioElementId,
        index: usize,
        clause: EffectClause,
        sim_world: &mut ee_sim::World,
    ) {
        let change = TriggerEffect { delay: clause.delay as u32, effect: clause.effect };
        let edit = Edit::Effect { index, change };
        self.commit(trigger, edit, sim_world);
    }
    fn set_operator(
        &mut self,
        trigger: ScenarioElementId,
        (list, index): (TriggerList, usize),
        operator: Join,
        sim_world: &mut ee_sim::World,
    ) {
        self.commit(trigger, Edit::Operator(list, index, operator), sim_world);
    }
    fn delete_clause(
        &mut self,
        trigger: ScenarioElementId,
        (list, index): (TriggerList, usize),
        sim_world: &mut ee_sim::World,
    ) {
        self.commit(trigger, Edit::Delete(list, index), sim_world);
    }
}

pub(super) struct TriggerPage(Trigger, &'static crate::sim_world::WorldCell);
impl TriggerPage {
    pub(crate) fn new(owner: &'static crate::sim_world::WorldCell, index: &mut u32, model: SharedEditorModel) -> Self {
        Self(Trigger::new(index, model), owner)
    }
    pub(super) fn event(&self, event: PageEvent, selection: u32, sim_world: &mut ee_sim::World) {
        let t = &self.0;
        let h = &mut Host(self.1);
        if let Some(edit) = event.list_edit(selection) {
            return t.edit_list(h, edit, sim_world);
        }
        match event {
            PageEvent::Activate => t.activate(
                h,
                display_names(self.1, NameList::Conditions, sim_world),
                display_names(self.1, NameList::Effects, sim_world),
                sim_world,
            ),
            PageEvent::Store => t.store(h, selection, sim_world),
            PageEvent::Load => t.load(h, selection, sim_world),
            PageEvent::Hide => t.show_options(false),
            PageEvent::Show => t.show_options(true),
            _ => {}
        }
    }
    pub(super) fn statement_action(&self, action: StatementAction, selection: u32, sim_world: &mut ee_sim::World) {
        let h = &mut Host(self.1);
        match action {
            StatementAction::Operator(row) => self.0.change_operator(h, selection, row, sim_world),
            StatementAction::Remove(row) => self.0.remove_entry(h, selection, row, sim_world),
            StatementAction::Step(list, to) => self.0.step(h, selection, (list, to), sim_world),
        }
    }
}

/// `EESETriggerJump`: the page and entry a line of the trigger page's lists stands for opened ([`trigger_jump`]).
/// The entry is selected before its page is shown.
pub(crate) fn jump_to_entry(page: TriggerSubScreen, selection: u32, sim_world: &mut ee_sim::World) {
    if crate::editor::editor_form_ffi::editor_owner(None).is_none() {
        return;
    }
    let lists = ScenarioLists::current(sim_world);
    let first_object = (0..lists.list(ScenarioElementKind::Conditions).len()).position(|index| {
        lists
            .element(ScenarioElementKind::Conditions, index)
            .and_then(|element| element.as_condition())
            .is_some_and(|condition| condition.fields.is(ConditionKind::Object))
    });
    let selection = (selection != u32::MAX).then_some(selection);
    let target = trigger_jump(page, selection, first_object.map(|index| index as u32));
    let Some((page, entry)) = target else { return };
    crate::editor::editor_calls::with_trigger_pages(current_tab(EditorPage::Triggers), |pages| {
        pages.select(page, entry);
        pages.handle(TriggerCommand::ShowTab(page), sim_world);
    });
}
