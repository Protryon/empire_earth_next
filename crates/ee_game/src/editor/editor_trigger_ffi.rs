//! The live scenario's triggers for the trigger page. No toolkit controls are allocated.

use ee_base::ustring::until_nul;
use ee_sim::ids::ScenarioElementId;
use ee_sim::scenario::ids::EE_SCENARIO_SM_CONDITION_OBJECT;
use ee_sim::scenario::lists::{NameList, ScenarioElementKind};
use ee_sim::scenario::store::ScenarioLists;
use ee_sim::scenario::trigger_members::TriggerList;

use crate::editor::editor_effects::ListEdit;
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_form_ffi::{current_tab, editor_snapshot, set_trigger_text};
use crate::editor::editor_groups::EditorPage;
use crate::editor::editor_hosts::trigger_command;
use crate::editor::editor_records::{Edit, RecordText};
use crate::editor::editor_scenario_lists::{display_names, edit_scenario_list, scenario_element};
use crate::editor::editor_trigger::*;
use crate::editor::editor_tscreen::{TriggerCommand, EE_SCREENS_SETS_TAB_FIRST};
use crate::editor::editor_tsubs::PageEvent;

struct Host(&'static crate::sim_world::WorldCell);

impl Host {
    fn id(&self, trigger: u32, sim_world: &ee_sim::World) -> Option<ScenarioElementId> {
        scenario_element(self.0, ScenarioElementKind::Triggers, trigger, sim_world)
    }
    fn commit(&self, trigger: u32, edit: Edit<'_>, sim_world: &mut ee_sim::World) {
        if let Some(id) = self.id(trigger, sim_world) {
            edit.commit(self.0, id, sim_world);
        }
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
    fn trigger(&mut self, trigger: u32, sim_world: &ee_sim::World) -> Option<StoredTrigger> {
        let id = self.id(trigger, sim_world)?;
        let store = sim_world.scenario();
        // an entry gone from the store reads as an empty one
        let Some(trigger) = store.element(id).and_then(|element| element.as_trigger()) else {
            return Some(StoredTrigger::default());
        };
        let fields = &trigger.mFields;
        let condition = |id| {
            store.cond_entry(id).map_or_else(Default::default, |entry| ConditionClause {
                negated: entry.mIsNot,
                condition: entry.mValue,
                operator: entry.mOperator,
            })
        };
        let effect = |id| {
            store.eff_entry(id).map_or_else(Default::default, |entry| EffectClause {
                delay: entry.mDelay as i32,
                effect: entry.mEffectIndex,
                operator: entry.mOperator,
            })
        };
        Some(StoredTrigger {
            settings: TriggerSettings {
                on: fields.mIsOn,
                duration: fields.mConditionDuration,
                looping: fields.mIsLooping,
                cinematic: fields.mIsInCinematic,
            },
            conditions: trigger.mConditions.items.iter().map(|&id| condition(id)).collect(),
            effects: trigger.mEffects.items.iter().map(|&id| effect(id)).collect(),
        })
    }
    fn show_texts(&mut self, trigger: u32, sim_world: &mut ee_sim::World) {
        trigger_command(TriggerCommand::ShowText(true), sim_world);
        let Some(id) = self.id(trigger, sim_world) else { return };
        for (description, text) in [(false, RecordText::TriggerName), (true, RecordText::TriggerText)] {
            set_trigger_text(description, &text.read(self.0, id, sim_world).unwrap_or_default());
        }
    }
    fn store_texts(&mut self, trigger: u32, sim_world: &mut ee_sim::World) {
        let draft = editor_snapshot().trigger_draft;
        self.commit(trigger, Edit::Text(RecordText::TriggerName, until_nul(&draft.name)), sim_world);
        self.commit(trigger, Edit::Text(RecordText::TriggerText, until_nul(&draft.description)), sim_world);
    }
    fn set_settings(&mut self, trigger: u32, settings: TriggerSettings, sim_world: &mut ee_sim::World) {
        self.commit(trigger, Edit::Enabled(settings.on), sim_world);
        self.commit(trigger, Edit::Duration(settings.duration), sim_world);
        self.commit(trigger, Edit::Looping(settings.looping), sim_world);
        self.commit(trigger, Edit::Cinematic(settings.cinematic), sim_world);
    }
    fn set_condition(&mut self, trigger: u32, index: usize, clause: ConditionClause, sim_world: &mut ee_sim::World) {
        let edit = Edit::Condition { index, negate: clause.negated, value: clause.condition };
        self.commit(trigger, edit, sim_world);
    }
    fn set_effect(&mut self, trigger: u32, index: usize, clause: EffectClause, sim_world: &mut ee_sim::World) {
        let edit = Edit::Effect { index, delay: clause.delay as u32, value: clause.effect };
        self.commit(trigger, edit, sim_world);
    }
    fn set_operator(
        &mut self,
        trigger: u32,
        (list, index): (TriggerList, usize),
        operator: i32,
        sim_world: &mut ee_sim::World,
    ) {
        self.commit(trigger, Edit::Operator(list, index, operator), sim_world);
    }
    fn delete_clause(&mut self, trigger: u32, (list, index): (TriggerList, usize), sim_world: &mut ee_sim::World) {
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
            StatementAction::Operator(control) => self.0.change_operator(h, selection, control, sim_world),
            StatementAction::Remove(control) => self.0.remove_entry(h, selection, control, sim_world),
            StatementAction::Step(direction) => self.0.step(h, selection, direction, sim_world),
        }
    }
}

/// `EESETriggerJump`: the page and entry a line of the trigger page's lists stands for opened ([`trigger_jump`]).
/// The entry is selected before its page is shown.
pub(crate) fn jump_to_entry(page: u32, selection: u32, sim_world: &mut ee_sim::World) {
    if crate::editor::editor_form_ffi::editor_owner(None).is_none() {
        return;
    }
    let lists = ScenarioLists::current(sim_world);
    let first_object = (0..lists.list(ScenarioElementKind::Conditions).len()).position(|index| {
        lists
            .element(ScenarioElementKind::Conditions, index)
            .and_then(|element| element.as_condition())
            .is_some_and(|condition| condition.mFields.mType == EE_SCENARIO_SM_CONDITION_OBJECT as u32)
    });
    let selection = (selection != u32::MAX).then_some(selection);
    let target = trigger_jump(page as usize, selection, first_object.map(|index| index as u32));
    let Some((page, entry)) = target else { return };
    crate::editor::editor_calls::with_trigger_pages(current_tab(EditorPage::Triggers), |pages| {
        pages.select(page, entry);
        pages.handle(TriggerCommand::ShowTab(EE_SCREENS_SETS_TAB_FIRST + page as u32), sim_world);
    });
}
