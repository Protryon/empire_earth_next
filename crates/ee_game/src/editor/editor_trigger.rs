//! The trigger detail page shares its visible statement, entry choices and draft values with iced.
//! The scenario receives edits on store, including before stepping or changing an operator.
//!
//! A host call can come back into the screen (an operator combo's selection changes the operator): it is only used
//! through `&self`; the rows' first indexes are atomic.

use std::sync::atomic::{AtomicI32, Ordering};

use ee_sim::scenario::kinds::Join;
use ee_sim::scenario::trigger_members::TriggerList;

use crate::editor::editor_effects::ListEdit;
use crate::editor::editor_tsubs::TriggerSubScreen;

/// The trigger's own choices as the scenario holds them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TriggerSettings {
    pub on: bool,
    /// How long the conditions must hold, in seconds (0: no timer).
    pub duration: u32,
    pub looping: bool,
    pub cinematic: bool,
}

/// One of a trigger's conditions: the scenario's condition `condition`, or its opposite.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConditionClause {
    pub negated: bool,
    pub condition: u32,
    pub operator: Join,
}

/// One of a trigger's effects: the scenario's effect `effect` after `delay` seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectClause {
    pub delay: i32,
    pub effect: u32,
    pub operator: Join,
}

/// A trigger as the scenario holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredTrigger {
    pub settings: TriggerSettings,
    pub conditions: Vec<ConditionClause>,
    pub effects: Vec<EffectClause>,
}

impl StoredTrigger {
    fn count(&self, list: TriggerList) -> u32 {
        match list {
            TriggerList::Conditions => self.conditions.len() as u32,
            TriggerList::Effects => self.effects.len() as u32,
        }
    }
}

/// The scenario's triggers, each named by its place in the scenario's list, and the trigger tab's text boxes.
/// Nothing happens for a trigger that is not there.
pub trait TriggerPageHost {
    /// The trigger tab's text box and alphabetical sort hidden.
    fn activate(&mut self, sim_world: &mut ee_sim::World);
    fn edit_list(&mut self, edit: ListEdit, sim_world: &mut ee_sim::World);
    fn trigger(&mut self, trigger: u32, sim_world: &ee_sim::World) -> Option<StoredTrigger>;
    /// The trigger's name and text shown on the trigger tab / taken from it.
    fn show_texts(&mut self, trigger: u32, sim_world: &mut ee_sim::World);
    fn store_texts(&mut self, trigger: u32, sim_world: &mut ee_sim::World);
    fn set_settings(&mut self, trigger: u32, settings: TriggerSettings, sim_world: &mut ee_sim::World);
    /// The clause `index`'s condition / effect; its operator is kept.
    fn set_condition(&mut self, trigger: u32, index: usize, clause: ConditionClause, sim_world: &mut ee_sim::World);
    fn set_effect(&mut self, trigger: u32, index: usize, clause: EffectClause, sim_world: &mut ee_sim::World);
    /// An operator on the last clause adds the next one.
    fn set_operator(
        &mut self,
        trigger: u32,
        clause: (TriggerList, usize),
        operator: Join,
        sim_world: &mut ee_sim::World,
    );
    fn delete_clause(&mut self, trigger: u32, clause: (TriggerList, usize), sim_world: &mut ee_sim::World);
}

// ---- the language's strings (`ee/EEStringIDs.h`; the host `static_assert`s them)

pub const EE_SCREENS_SETR_IDS_SE_REMOVE: u32 = 20539;
pub const EE_SCREENS_SETR_IDS_CONDITION: u32 = 30300;
pub const EE_SCREENS_SETR_IDS_EFFECT: u32 = 30301;
pub const EE_SCREENS_SETR_IDS_SECONDS: u32 = 30379;
/// If, Then, not, Delay, And, Or, Trigger Statement, Trigger Is On, Conditions True For, Looping: 30386..30395.
pub const EE_SCREENS_SETR_IDS_IF: u32 = 30386;
pub const EE_SCREENS_SETR_IDS_INCLUDE_IN_CINEMATIC: u32 = 31701;

/// One of the two rows the page shows of a trigger's conditions or effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClauseRow {
    pub list: TriggerList,
    /// 0 or 1.
    pub slot: usize,
}

impl ClauseRow {
    /// The two lists' rows have their controls one after the other from `conditions` and `effects` on.
    fn from_control(id: u32, conditions: u32, effects: u32) -> Option<Self> {
        let row = |list, first| {
            let slot = id.checked_sub(first).filter(|&slot| slot < 2)? as usize;
            Some(ClauseRow { list, slot })
        };
        row(TriggerList::Conditions, conditions).or_else(|| row(TriggerList::Effects, effects))
    }
}

/// Where a list's shown rows go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepTo {
    Back,
    On,
}

/// One visible condition or effect.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TriggerRow {
    pub negated: bool,
    pub delay: std::sync::Arc<str>,
    pub target: u32,
    pub operator: Join,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TriggerRows {
    pub conditions: [TriggerRow; 2],
    pub effects: [TriggerRow; 2],
    pub condition_names: std::sync::Arc<[String]>,
    pub effect_names: std::sync::Arc<[String]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClauseEdit {
    Negate(usize, bool),
    Delay(usize, String),
    /// The condition or effect of the line.
    Target(ClauseRow, u32),
    Operator(ClauseRow, Join),
}

impl ClauseEdit {
    /// A line picked in a row's combo box; the operators' have And and Or.
    pub fn from_combo(id: u32, line: u32) -> Option<Self> {
        if let Some(row) = ClauseRow::from_control(id, 0x9ce, 0x9d4) {
            return Some(Self::Target(row, line));
        }
        let row = ClauseRow::from_control(id, 0x9d0, 0x9d6)?;
        Some(Self::Operator(row, *[Join::And, Join::Or].get(line as usize)?))
    }
}

impl TriggerRows {
    fn row_mut(&mut self, row: ClauseRow) -> Option<&mut TriggerRow> {
        match row.list {
            TriggerList::Conditions => self.conditions.get_mut(row.slot),
            TriggerList::Effects => self.effects.get_mut(row.slot),
        }
    }

    /// The entry lists include the scenario's default "Always True" and "Do Nothing" rows.
    /// Ignore out-of-range choices, just as the original combo did.
    pub fn edit(&mut self, edit: ClauseEdit) -> Option<StatementAction> {
        match edit {
            ClauseEdit::Negate(slot, value) => self.conditions.get_mut(slot)?.negated = value,
            ClauseEdit::Delay(slot, text) => self.effects.get_mut(slot)?.delay = text.into(),
            ClauseEdit::Operator(row, operator) => {
                self.row_mut(row)?.operator = operator;
                return Some(StatementAction::Operator(row));
            }
            ClauseEdit::Target(row, line) => {
                let names = match row.list {
                    TriggerList::Conditions => &self.condition_names,
                    TriggerList::Effects => &self.effect_names,
                };
                if (line as usize) < names.len() {
                    self.row_mut(row)?.target = line;
                }
            }
        }
        None
    }
}

/// At most two consecutive clauses are shown for each side of a statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClauseWindow {
    pub first: u32,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TriggerStatement {
    pub conditions: ClauseWindow,
    pub effects: ClauseWindow,
}

/// A button on the trigger statement. Both the scripted editor and iced use these commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementAction {
    Operator(ClauseRow),
    Remove(ClauseRow),
    Step(TriggerList, StepTo),
}

impl StatementAction {
    pub fn from_control(id: u32) -> Option<Self> {
        use TriggerList::{Conditions, Effects};
        match id {
            0x9dc => Some(Self::Step(Conditions, StepTo::Back)),
            0x9dd => Some(Self::Step(Conditions, StepTo::On)),
            0x9de => Some(Self::Step(Effects, StepTo::Back)),
            0x9df => Some(Self::Step(Effects, StepTo::On)),
            _ => ClauseRow::from_control(id, 0x9d8, 0x9da).map(Self::Remove),
        }
    }
}

/// Trigger-level choices, shared with iced and the scripted editor. The duration remains
/// editable as text until Store so an empty input can be shown while typing.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TriggerOptions {
    pub on: bool,
    pub timer: bool,
    pub duration: std::sync::Arc<str>,
    pub looping: bool,
    pub cinematic: bool,
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerFlag {
    On,
    Timer,
    Looping,
    Cinematic,
}

impl TriggerOptions {
    pub fn flag(&mut self, flag: TriggerFlag) -> &mut bool {
        match flag {
            TriggerFlag::On => &mut self.on,
            TriggerFlag::Timer => &mut self.timer,
            TriggerFlag::Looping => &mut self.looping,
            TriggerFlag::Cinematic => &mut self.cinematic,
        }
    }

    pub fn seconds(&self) -> i32 {
        crate::campaign::atoi(self.duration.as_bytes())
    }
}

/// The trigger screen (`EESETSTrigger`).
#[derive(Debug, Default)]
pub struct Trigger {
    model: crate::editor::editor_form::SharedEditorModel,
    /// the first condition and effect the rows show
    pub first_condition: AtomicI32,
    pub first_effect: AtomicI32,
}

impl Trigger {
    pub(crate) fn new(index: &mut u32, model: crate::editor::editor_form::SharedEditorModel) -> Trigger {
        *index += 37; // later pages still use the original logical indices
        Trigger { model, ..Default::default() }
    }

    /// The first condition or effect the rows show.
    fn first(&self, list: TriggerList) -> &AtomicI32 {
        match list {
            TriggerList::Conditions => &self.first_condition,
            TriggerList::Effects => &self.first_effect,
        }
    }

    /// The scenario's trigger list changed; deleting, duplicating and adding show the rows from the start.
    pub fn edit_list<H: TriggerPageHost + ?Sized>(&self, h: &mut H, edit: ListEdit, sim_world: &mut ee_sim::World) {
        if matches!(edit, ListEdit::Delete(_) | ListEdit::Duplicate(_) | ListEdit::New) {
            self.first_condition.store(0, Ordering::Relaxed);
            self.first_effect.store(0, Ordering::Relaxed);
        }
        h.edit_list(edit, sim_world);
    }

    pub fn activate<H: TriggerPageHost + ?Sized>(
        &self,
        h: &mut H,
        conditions: Vec<String>,
        effects: Vec<String>,
        sim_world: &mut ee_sim::World,
    ) {
        let rows =
            TriggerRows { condition_names: conditions.into(), effect_names: effects.into(), ..Default::default() };
        self.model.lock().trigger_rows = rows;
        h.activate(sim_world);
    }

    /// Write the draft, flags and visible rows to the scenario. A disabled timer stores zero.
    pub fn store<H: TriggerPageHost + ?Sized>(&self, h: &mut H, selection: u32, sim_world: &mut ee_sim::World) {
        let Some(stored) = h.trigger(selection, sim_world) else { return };
        h.store_texts(selection, sim_world);
        let options = self.model.lock().trigger_options.clone();
        let settings = TriggerSettings {
            on: options.on,
            duration: if options.timer { options.seconds() as u32 } else { 0 },
            looping: options.looping,
            cinematic: options.cinematic,
        };
        h.set_settings(selection, settings, sim_world);
        let rows = self.model.lock().trigger_rows.clone();
        // a row past the last clause has nothing to write to
        let clause = |list, slot: usize| {
            let index = self.first(list).load(Ordering::Relaxed) + slot as i32;
            ((index as u32) < stored.count(list)).then_some(index as usize)
        };
        for (slot, row) in rows.conditions.iter().enumerate() {
            if let Some(index) = clause(TriggerList::Conditions, slot) {
                let clause = ConditionClause { negated: row.negated, condition: row.target, ..Default::default() };
                h.set_condition(selection, index, clause, sim_world);
            }
        }
        for (slot, row) in rows.effects.iter().enumerate() {
            if let Some(index) = clause(TriggerList::Effects, slot) {
                let delay = crate::campaign::atoi(row.delay.as_bytes());
                let clause = EffectClause { delay, effect: row.target, ..Default::default() };
                h.set_effect(selection, index, clause, sim_world);
            }
        }
    }

    /// `ChangeOperator`: the trigger stored, the changed row's operator set (the combo box's line + 1; a second
    /// row's change shows the rows one on), the trigger loaded.
    pub fn change_operator<H: TriggerPageHost + ?Sized>(
        &self,
        h: &mut H,
        selection: u32,
        row: ClauseRow,
        sim_world: &mut ee_sim::World,
    ) {
        self.store(h, selection, sim_world);
        let operator = self.model.lock().trigger_rows.row_mut(row).map(|shown| shown.operator);
        let Some(operator) = operator else {
            self.load(h, selection, sim_world);
            return;
        };
        let first = self.first(row.list);
        let index = first.load(Ordering::Relaxed) + row.slot as i32;
        h.set_operator(selection, (row.list, index as u32 as usize), operator, sim_world);
        if row.slot == 1 {
            first.store(first.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
        }
        self.load(h, selection, sim_world);
    }

    /// The rows' steps (`EESEETriggerChangeIndex`): stored, stepped, loaded.
    pub fn step<H: TriggerPageHost + ?Sized>(
        &self,
        h: &mut H,
        selection: u32,
        (list, to): (TriggerList, StepTo),
        sim_world: &mut ee_sim::World,
    ) {
        self.store(h, selection, sim_world);
        let step = match to {
            StepTo::Back => -1,
            StepTo::On => 1,
        };
        let first = self.first(list);
        first.store(first.load(Ordering::Relaxed) + step, Ordering::Relaxed);
        self.load(h, selection, sim_world);
    }

    pub fn show_options(&self, visible: bool) {
        self.model.lock().trigger_options.visible = visible;
    }

    /// Reload both visible row pairs, resetting the window when it extends past the final clause.
    pub fn load<H: TriggerPageHost + ?Sized>(&self, h: &mut H, selection: u32, sim_world: &mut ee_sim::World) {
        // Read the whole trigger before locking. Host calls may re-enter the editor.
        let Some(stored) = h.trigger(selection, sim_world) else { return };
        h.show_texts(selection, sim_world);
        {
            let mut model = self.model.lock();
            let settings = stored.settings;
            model.trigger_options = TriggerOptions {
                on: settings.on,
                timer: settings.duration != 0,
                duration: (settings.duration as i32).to_string().into(),
                looping: settings.looping,
                cinematic: settings.cinematic,
                visible: model.trigger_options.visible,
            };
        }
        let window = |list| {
            let (first, count) = (self.first(list), stored.count(list));
            if first.load(Ordering::Relaxed) as u32 >= count.wrapping_sub(1) {
                first.store(0, Ordering::Relaxed);
            }
            ClauseWindow { first: first.load(Ordering::Relaxed) as u32, count }
        };
        let (conditions, effects) = (window(TriggerList::Conditions), window(TriggerList::Effects));
        let mut rows = self.model.lock().trigger_rows.clone();
        for (slot, row) in rows.conditions.iter_mut().enumerate() {
            match stored.conditions.get(conditions.first as usize + slot) {
                Some(clause) => {
                    row.negated = clause.negated;
                    row.target = clause.condition;
                    row.operator = clause.operator;
                }
                None => *row = TriggerRow::default(),
            }
        }
        for (slot, row) in rows.effects.iter_mut().enumerate() {
            match stored.effects.get(effects.first as usize + slot) {
                Some(clause) => {
                    row.delay = clause.delay.to_string().into();
                    row.target = clause.effect;
                    row.operator = clause.operator;
                }
                None => *row = TriggerRow::default(),
            }
        }
        let mut model = self.model.lock();
        model.trigger_rows = rows;
        model.trigger_statement = Some(TriggerStatement { conditions, effects });
    }

    /// `RemoveEntry`: the trigger stored, the removed button's condition or effect deleted, the rows one back
    /// when the pair ran past the end, the trigger loaded.
    pub fn remove_entry<H: TriggerPageHost + ?Sized>(
        &self,
        h: &mut H,
        selection: u32,
        row: ClauseRow,
        sim_world: &mut ee_sim::World,
    ) {
        self.store(h, selection, sim_world);
        let list = row.list;
        let first = self.first(list);
        let clause = (first.load(Ordering::Relaxed) + row.slot as i32) as u32 as usize;
        h.delete_clause(selection, (list, clause), sim_world);
        let count = h.trigger(selection, sim_world).map_or(0, |trigger| trigger.count(list));
        let index = first.load(Ordering::Relaxed) as u32;
        if index.wrapping_add(1) == count && index > 0 {
            first.store(index as i32 - 1, Ordering::Relaxed);
        }
        self.load(h, selection, sim_world);
    }
}

// ---- the combo boxes' right click (`EESETSTriggerUIComboBox::MouseRButtonUp`, EESETSEScenarioComboBox's)

/// The page a combo box of the trigger screen opens on a right click and the entry it selects there: `page` the
/// combo's own page, `selection` its selected line, `first_object` the index of the scenario's first object
/// condition. The condition list starts with a leading line, the area list with two; object conditions (from the
/// first object condition on) open the object page. None when nothing opens.
pub fn trigger_jump(
    page: TriggerSubScreen,
    selection: Option<u32>,
    first_object: Option<u32>,
) -> Option<(TriggerSubScreen, u32)> {
    use TriggerSubScreen::{Areas, Conditions, Effects, Objects, Triggers};
    let selection = selection?;
    match (page, first_object) {
        (Triggers, _) => Some((Triggers, selection)),
        (Conditions, Some(first)) if first != 0 && selection >= first => Some((Objects, selection - first)),
        (Conditions | Effects | Objects, _) => Some((page, selection.checked_sub(1)?)),
        (Areas, _) => Some((Areas, selection.checked_sub(2)?)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_combo_boxes_right_click_opens_the_entrys_tab() {
        use super::trigger_jump;
        use crate::editor::editor_tsubs::TriggerSubScreen::{Areas, Conditions, Effects, Objects, Triggers};
        assert_eq!(trigger_jump(Triggers, None, None), None);
        assert_eq!(trigger_jump(Triggers, Some(0), None), Some((Triggers, 0)));
        assert_eq!(trigger_jump(Triggers, Some(7), None), Some((Triggers, 7)));
        // conditions: the leading line, then the object conditions from the first one on
        assert_eq!(trigger_jump(Conditions, Some(0), Some(3)), None);
        assert_eq!(trigger_jump(Conditions, Some(2), Some(3)), Some((Conditions, 1)));
        assert_eq!(trigger_jump(Conditions, Some(3), Some(3)), Some((Objects, 0)));
        assert_eq!(trigger_jump(Conditions, Some(4), Some(3)), Some((Objects, 1)));
        assert_eq!(trigger_jump(Conditions, Some(4), Some(0)), Some((Conditions, 3)));
        assert_eq!(trigger_jump(Conditions, Some(4), None), Some((Conditions, 3)));
        assert_eq!(trigger_jump(Effects, Some(0), None), None);
        assert_eq!(trigger_jump(Effects, Some(1), None), Some((Effects, 0)));
        assert_eq!(trigger_jump(Objects, Some(2), None), Some((Objects, 1)));
        assert_eq!(trigger_jump(Areas, Some(1), None), None);
        assert_eq!(trigger_jump(Areas, Some(3), None), Some((Areas, 1)));
    }

    use super::*;

    /// A scenario with one trigger, without any control handles.
    #[derive(Default)]
    struct Rec {
        stored: StoredTrigger,
        edits: Vec<ListEdit>,
        shown: usize,
    }

    impl TriggerPageHost for Rec {
        fn activate(&mut self, _: &mut ee_sim::World) {}
        fn edit_list(&mut self, edit: ListEdit, _: &mut ee_sim::World) {
            self.edits.push(edit);
        }
        fn trigger(&mut self, trigger: u32, _: &ee_sim::World) -> Option<StoredTrigger> {
            (trigger == 0).then(|| self.stored.clone())
        }
        fn show_texts(&mut self, _: u32, _: &mut ee_sim::World) {
            self.shown += 1;
        }
        fn store_texts(&mut self, _: u32, _: &mut ee_sim::World) {}
        fn set_settings(&mut self, _: u32, settings: TriggerSettings, _: &mut ee_sim::World) {
            self.stored.settings = settings;
        }
        fn set_condition(&mut self, _: u32, index: usize, clause: ConditionClause, _: &mut ee_sim::World) {
            let operator = self.stored.conditions[index].operator;
            self.stored.conditions[index] = ConditionClause { operator, ..clause };
        }
        fn set_effect(&mut self, _: u32, index: usize, clause: EffectClause, _: &mut ee_sim::World) {
            let operator = self.stored.effects[index].operator;
            self.stored.effects[index] = EffectClause { operator, ..clause };
        }
        fn set_operator(&mut self, _: u32, (list, index): (TriggerList, usize), operator: Join, _: &mut ee_sim::World) {
            assert_eq!(list, TriggerList::Conditions);
            let list = &mut self.stored.conditions;
            list[index].operator = operator;
            if index + 1 == list.len() && operator != Join::End {
                list.push(ConditionClause::default());
            }
        }
        fn delete_clause(&mut self, _: u32, (list, index): (TriggerList, usize), _: &mut ee_sim::World) {
            match list {
                TriggerList::Conditions => {
                    self.stored.conditions.remove(index);
                }
                TriggerList::Effects => {
                    self.stored.effects.remove(index);
                }
            }
        }
    }

    fn condition(negated: bool, condition: u32, operator: Join) -> ConditionClause {
        ConditionClause { negated, condition, operator }
    }

    fn effect(delay: i32, effect: u32, operator: Join) -> EffectClause {
        EffectClause { delay, effect, operator }
    }

    fn made() -> (Rec, Trigger, u32) {
        let h = Rec::default();
        let mut index = 114;
        let t = Trigger::new(&mut index, Default::default());
        (h, t, index)
    }

    #[test]
    fn the_page_reserves_the_original_indices_and_validates_choices() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, t, index) = made();
        assert_eq!(index, 151);
        t.activate(&mut h, vec!["Always True".into(), "A".into()], vec!["Do Nothing".into()], sim_world);
        let mut model = t.model.lock();
        let rows = &mut model.trigger_rows;
        rows.edit(ClauseEdit::from_combo(0x9ce, 1).unwrap());
        rows.edit(ClauseEdit::from_combo(0x9ce, 9).unwrap());
        assert_eq!(rows.conditions[0].target, 1);
        let second = ClauseRow { list: TriggerList::Effects, slot: 1 };
        let or = ClauseEdit::from_combo(0x9d7, 1).unwrap();
        assert_eq!(rows.edit(or), Some(StatementAction::Operator(second)));
        assert_eq!(rows.effects[1].operator, Join::Or);
    }

    #[test]
    fn a_control_names_its_row() {
        use TriggerList::{Conditions, Effects};
        for (first, list) in [(0x9ce, Conditions), (0x9d4, Effects)] {
            for slot in 0..2 {
                let row = ClauseRow { list, slot };
                let id = first + slot as u32;
                assert_eq!(ClauseEdit::from_combo(id, 7), Some(ClauseEdit::Target(row, 7)));
                assert_eq!(ClauseEdit::from_combo(id + 2, 0), Some(ClauseEdit::Operator(row, Join::And)));
                assert_eq!(ClauseEdit::from_combo(id + 2, 1), Some(ClauseEdit::Operator(row, Join::Or)));
                assert_eq!(ClauseEdit::from_combo(id + 2, 2), None);
            }
        }
        for id in [0x9cd, 0x9d2, 0x9d3, 0x9d8] {
            assert_eq!(ClauseEdit::from_combo(id, 0), None);
        }
        let remove = |list, slot| Some(StatementAction::Remove(ClauseRow { list, slot }));
        let step = |list, to| Some(StatementAction::Step(list, to));
        let actions: Vec<_> = (0x9d7..=0x9e0).map(StatementAction::from_control).collect();
        assert_eq!(
            actions,
            [
                None,
                remove(Conditions, 0),
                remove(Conditions, 1),
                remove(Effects, 0),
                remove(Effects, 1),
                step(Conditions, StepTo::Back),
                step(Conditions, StepTo::On),
                step(Effects, StepTo::Back),
                step(Effects, StepTo::On),
                None,
            ]
        );
    }

    #[test]
    fn timer_preserves_the_original_edit_integer_conversion() {
        let mut options = TriggerOptions::default();
        for (value, seconds) in [("", 0), (" +42s", 42), ("-1", -1), ("4294967296", 0)] {
            options.duration = value.into();
            assert_eq!(options.seconds(), seconds);
        }
    }

    #[test]
    fn load_shows_the_rows_and_store_writes_them_back() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, t, _) = made();
        h.stored.conditions = vec![condition(true, 4, Join::And), condition(false, 2, Join::End)];
        h.stored.effects = vec![effect(30, 7, Join::End)];
        h.stored.settings.duration = 12;
        t.load(&mut h, 0, sim_world);
        let rows = t.model.lock().trigger_rows.clone();
        assert!(rows.conditions[0].negated);
        assert_eq!(rows.conditions[0].target, 4);
        assert_eq!(rows.conditions[0].operator, Join::And);
        assert_eq!(rows.conditions[1].operator, Join::End);
        assert_eq!(&*rows.effects[0].delay, "30");
        assert!(t.model.lock().trigger_options.timer);
        assert_eq!(t.model.lock().trigger_options.seconds(), 12);
        let statement = t.model.lock().trigger_statement.unwrap();
        assert_eq!(statement.conditions, ClauseWindow { first: 0, count: 2 });
        assert_eq!(statement.effects, ClauseWindow { first: 0, count: 1 });
        t.model.lock().trigger_rows.conditions[1].target = 9;
        t.model.lock().trigger_rows.edit(ClauseEdit::Negate(1, true));
        t.model.lock().trigger_rows.edit(ClauseEdit::Delay(0, "45".into()));
        t.model.lock().trigger_options.timer = false;
        t.model.lock().trigger_options.cinematic = true;
        t.store(&mut h, 0, sim_world);
        assert_eq!(h.stored.conditions[1], condition(true, 9, Join::End));
        assert_eq!(h.stored.effects[0], effect(45, 7, Join::End));
        assert_eq!(h.stored.settings, TriggerSettings { cinematic: true, ..Default::default() });
    }

    #[test]
    fn a_missing_trigger_is_neither_loaded_nor_stored() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, t, _) = made();
        t.model.lock().trigger_options.on = true;
        t.store(&mut h, 1, sim_world);
        t.load(&mut h, 1, sim_world);
        assert_eq!((h.stored, h.shown), (StoredTrigger::default(), 0));
        assert_eq!(t.model.lock().trigger_statement, None);
    }

    #[test]
    fn a_second_rows_operator_steps_on_and_a_removal_steps_back() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, t, _) = made();
        h.stored.conditions = vec![condition(false, 1, Join::And), condition(false, 2, Join::End)];
        h.stored.effects = vec![effect(0, 3, Join::End)];
        t.load(&mut h, 0, sim_world);
        let second = ClauseRow { list: TriggerList::Conditions, slot: 1 };
        t.model.lock().trigger_rows.edit(ClauseEdit::Operator(second, Join::Or));
        t.change_operator(&mut h, 0, second, sim_world);
        assert_eq!(h.stored.conditions.len(), 3);
        assert_eq!(h.stored.conditions[1].operator, Join::Or);
        assert_eq!(t.first_condition.load(Ordering::Relaxed), 1);
        assert_eq!(t.model.lock().trigger_statement.unwrap().conditions, ClauseWindow { first: 1, count: 3 });
        t.remove_entry(&mut h, 0, second, sim_world);
        assert_eq!(h.stored.conditions.len(), 2);
        assert_eq!(t.first_condition.load(Ordering::Relaxed), 0);
        t.step(&mut h, 0, (TriggerList::Effects, StepTo::On), sim_world);
        assert_eq!(t.first_effect.load(Ordering::Relaxed), 0); // a single effect: back at the start on the load
        t.first_condition.store(1, Ordering::Relaxed);
        t.edit_list(&mut h, ListEdit::MoveUp(3), sim_world);
        assert_eq!(t.first_condition.load(Ordering::Relaxed), 1);
        t.edit_list(&mut h, ListEdit::New, sim_world);
        assert_eq!(t.first_condition.load(Ordering::Relaxed), 0);
        assert_eq!(h.edits, [ListEdit::MoveUp(3), ListEdit::New]);
    }
}
