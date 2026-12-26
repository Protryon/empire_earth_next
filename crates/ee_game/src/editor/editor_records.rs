//! Scenario editor operations shared by the form, trigger pages and script driver.
//! Each read copies only the requested fields. UI callbacks run outside the borrow.
use crate::sim_world::WorldCell;
use ee_sim::ids::ScenarioElementId;
use ee_sim::scenario::{
    area_fields::EeScenarioAreaFields,
    fields::{EeScenarioConditionFields, EeScenarioEffectFields, EeScenarioObjectFields},
    store::{ScenarioElement, ScenarioStore},
    trigger_members::{TriggerEffect, TriggerList},
};
use ee_sim::world::unit_arrays::VecMember;

/// The numbers of a scenario entry other than a trigger.
pub(crate) enum Fields {
    Condition(EeScenarioConditionFields),
    Effect(EeScenarioEffectFields),
    Area(EeScenarioAreaFields),
    Object(EeScenarioObjectFields),
}

impl Fields {
    pub(crate) fn read(_owner: &WorldCell, id: ScenarioElementId, sim_world: &ee_sim::World) -> Option<Self> {
        (|world: &ee_sim::World| {
            Some(match world.scenario().element(id)? {
                ScenarioElement::Trigger(_) => return None,
                ScenarioElement::Condition(c) => Self::Condition(c.fields),
                ScenarioElement::Effect(e) => Self::Effect(e.fields),
                ScenarioElement::Area(a) => Self::Area(a.fields),
                ScenarioElement::Object(o) => Self::Object(o.fields),
            })
        })(sim_world)
    }
    pub(crate) fn condition(self) -> Option<EeScenarioConditionFields> {
        if let Self::Condition(f) = self {
            Some(f)
        } else {
            None
        }
    }
    pub(crate) fn effect(self) -> Option<EeScenarioEffectFields> {
        if let Self::Effect(f) = self {
            Some(f)
        } else {
            None
        }
    }
    pub(crate) fn area(self) -> Option<EeScenarioAreaFields> {
        if let Self::Area(f) = self {
            Some(f)
        } else {
            None
        }
    }
    pub(crate) fn object(self) -> Option<EeScenarioObjectFields> {
        if let Self::Object(f) = self {
            Some(f)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum RecordText {
    ConditionName,
    ConditionText,
    ConditionChat,
    EffectName,
    EffectText,
    EffectMessage,
    EffectNewName,
    EffectFile,
    EffectDescription,
    TriggerName,
    TriggerText,
    ObjectName,
    AreaName,
    AreaText,
}

impl RecordText {
    pub(super) fn value(self, row: &ScenarioElement) -> Option<&ee_sim::wide_text::WideText> {
        Some(match self {
            Self::ConditionName => &row.as_condition()?.name,
            Self::ConditionText => &row.as_condition()?.text,
            Self::ConditionChat => &row.as_condition()?.chat_text,
            Self::EffectName => &row.as_effect()?.name,
            Self::EffectText => &row.as_effect()?.text,
            Self::EffectMessage => &row.as_effect()?.message,
            Self::EffectNewName => &row.as_effect()?.new_name,
            Self::EffectFile => &row.as_effect()?.file_name,
            Self::EffectDescription => &row.as_effect()?.description,
            Self::TriggerName => &row.as_trigger()?.name,
            Self::TriggerText => &row.as_trigger()?.text,
            Self::ObjectName => &row.as_object()?.name,
            Self::AreaName => &row.as_area()?.name,
            Self::AreaText => &row.as_area()?.text,
        })
    }
    pub(crate) fn read(self, _owner: &WorldCell, id: ScenarioElementId, sim_world: &ee_sim::World) -> Option<Vec<u8>> {
        (|world: &ee_sim::World| Some(self.value(world.scenario().element(id)?)?.bytes_vec()))(sim_world)
    }
    fn assign(self, row: &mut ScenarioElement, bytes: &[u8]) -> Option<()> {
        let field = match self {
            Self::ConditionName => &mut row.as_condition_mut()?.name,
            Self::ConditionText => &mut row.as_condition_mut()?.text,
            Self::ConditionChat => &mut row.as_condition_mut()?.chat_text,
            Self::EffectName => &mut row.as_effect_mut()?.name,
            Self::EffectText => &mut row.as_effect_mut()?.text,
            Self::EffectMessage => &mut row.as_effect_mut()?.message,
            Self::EffectNewName => &mut row.as_effect_mut()?.new_name,
            Self::EffectFile => &mut row.as_effect_mut()?.file_name,
            Self::EffectDescription => &mut row.as_effect_mut()?.description,
            Self::TriggerName => &mut row.as_trigger_mut()?.name,
            Self::TriggerText => &mut row.as_trigger_mut()?.text,
            Self::AreaName => &mut row.as_area_mut()?.name,
            Self::AreaText => &mut row.as_area_mut()?.text,
            // Object renames must also update generated conditions.
            Self::ObjectName => return None,
        };
        field.assign_bytes(bytes);
        Some(())
    }
}

pub(crate) enum Edit<'a> {
    Text(RecordText, &'a [u8]),
    Objects(&'a [u32]),
    Units(&'a [u32]),
    Enabled(bool),
    Looping(bool),
    Cinematic(bool),
    Duration(u32),
    Operator(TriggerList, usize, ee_sim::scenario::kinds::Join),
    Delete(TriggerList, usize),
    Condition { index: usize, negate: bool, value: u32 },
    Effect { index: usize, change: TriggerEffect },
    Rectangle([f32; 4]),
    Anchor([i32; 2]),
    SelectMode(u32),
}

impl Edit<'_> {
    pub(crate) fn commit(self, _owner: &WorldCell, id: ScenarioElementId, sim_world: &mut ee_sim::World) {
        ({
            let world = &mut *sim_world;
            if let Self::Text(RecordText::ObjectName, name) = self {
                ee_sim::scenario::entry::object_set_name_for(world, id, name);
            } else {
                let _ = self.apply(world.scenario_mut(), id);
            }
        });
    }
    pub(super) fn apply(self, store: &mut ScenarioStore, id: ScenarioElementId) -> Option<()> {
        match self {
            Self::Text(text, bytes) => text.assign(store.element_mut(id)?, bytes)?,
            Self::Objects(items) => store.element_mut(id)?.as_effect_mut()?.objects.assign(items),
            Self::Units(items) => store.element_mut(id)?.as_object_mut()?.units.assign(items),
            Self::Enabled(value) => store.element_mut(id)?.as_trigger_mut()?.fields.is_on = value,
            Self::Looping(value) => store.element_mut(id)?.as_trigger_mut()?.fields.is_looping = value,
            Self::Cinematic(value) => store.element_mut(id)?.as_trigger_mut()?.fields.is_in_cinematic = value,
            Self::Duration(value) => store.element_mut(id)?.as_trigger_mut()?.fields.condition_duration = value,
            Self::Operator(list, index, value) => {
                store.trigger_entries_at(id, list, index)?.set_operator(list, index, value)
            }
            Self::Delete(list, index) => store.trigger_entries_at(id, list, index)?.delete(list, index).then_some(())?,
            Self::Condition { index, negate, value } => {
                store.trigger_entries_at(id, TriggerList::Conditions, index)?.set_condition(index, negate, value)
            }
            Self::Effect { index, change } => {
                store.trigger_entries_at(id, TriggerList::Effects, index)?.set_effect(index, change)
            }
            Self::Rectangle(bounds) => store.element_mut(id)?.as_area_mut()?.set_rectangle(bounds),
            Self::Anchor([x, y]) => store.element_mut(id)?.as_area_mut()?.set_anchor(x, y),
            Self::SelectMode(mode) => store.element_mut(id)?.as_area_mut()?.fields.select_mode = mode,
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::scenario::lists::ScenarioElementKind::*;

    #[test]
    fn text_and_object_updates_are_scoped_to_the_selected_kind_and_generation() {
        let mut store = ScenarioStore::new();
        let effect = store.new_element(Effects);
        let object = store.new_element(Objects);
        let area = store.new_element(Areas);
        Edit::Text(RecordText::EffectMessage, b"first").apply(&mut store, effect).unwrap();
        Edit::Text(RecordText::EffectDescription, b"second").apply(&mut store, effect).unwrap();
        let row = store.element(effect).unwrap();
        assert_eq!(RecordText::EffectMessage.value(row).unwrap().bytes_vec(), b"first");
        assert_eq!(RecordText::EffectDescription.value(row).unwrap().bytes_vec(), b"second");
        assert!(Edit::Text(RecordText::AreaText, b"bad").apply(&mut store, effect).is_none());
        Edit::Units(&[7, 9]).apply(&mut store, object).unwrap();
        Edit::SelectMode(2).apply(&mut store, area).unwrap();
        assert_eq!(store.element(object).unwrap().as_object().unwrap().units.items, [7, 9]);
        assert_eq!(store.element(area).unwrap().as_area().unwrap().fields.select_mode, 2);
        store.remove_element(effect);
        let replacement = store.new_element(Effects);
        assert!(Edit::Objects(&[3]).apply(&mut store, effect).is_none());
        assert!(store.element(replacement).unwrap().as_effect().unwrap().objects.items.is_empty());
    }

    #[test]
    fn stale_clause_and_area_edits_do_not_change_replacement_records() {
        let mut store = ScenarioStore::new();
        let original = store.new_element(Triggers);
        assert!(Edit::Delete(TriggerList::Effects, 0).apply(&mut store, original).is_none());
        assert!(Edit::Condition { index: 1, negate: true, value: 7 }.apply(&mut store, original).is_none());
        assert!(Edit::Operator(TriggerList::Effects, 1, ee_sim::scenario::kinds::Join::And)
            .apply(&mut store, original)
            .is_none());
        store.remove_element(original);
        let replacement = store.new_element(Triggers);
        let area = store.new_element(Areas);
        for id in [original, area] {
            assert!(Edit::Delete(TriggerList::Conditions, 0).apply(&mut store, id).is_none());
            assert!(Edit::Effect { index: 0, change: TriggerEffect { delay: 91, effect: 7 } }
                .apply(&mut store, id)
                .is_none());
        }
        let row = store.element(replacement).unwrap().as_trigger().unwrap().effects.items[0];
        assert_eq!(store.eff_entry(row).unwrap().delay, 0);
        store.remove_element(area);
        for id in [area, replacement] {
            assert!(Edit::Rectangle([3.0; 4]).apply(&mut store, id).is_none());
            assert!(Edit::Anchor([2, 5]).apply(&mut store, id).is_none());
        }
    }

    #[test]
    fn clause_edits_modify_the_selected_trigger_entries_in_order() {
        let mut store = ScenarioStore::new();
        let trigger = store.new_element(Triggers);
        for edit in [
            Edit::Cinematic(true),
            Edit::Condition { index: 0, negate: true, value: 17 },
            Edit::Operator(TriggerList::Conditions, 0, ee_sim::scenario::kinds::Join::And),
            Edit::Effect { index: 0, change: TriggerEffect { delay: 9, effect: 11 } },
        ] {
            edit.apply(&mut store, trigger).unwrap();
        }
        let t = store.element(trigger).unwrap().as_trigger().unwrap();
        assert!(t.fields.is_in_cinematic);
        assert_eq!(t.conditions.items.len(), 2);
        let c = store.cond_entry(t.conditions.items[0]).unwrap();
        assert_eq!((c.value, c.is_not, c.operator), (17, true, ee_sim::scenario::kinds::Join::And));
        let e = store.eff_entry(t.effects.items[0]).unwrap();
        assert_eq!((e.delay, e.effect_index), (9, 11));

        Edit::Delete(TriggerList::Conditions, 1).apply(&mut store, trigger).unwrap();
        let t = store.element(trigger).unwrap().as_trigger().unwrap();
        assert_eq!(t.conditions.items.len(), 1);
        let c = store.cond_entry(t.conditions.items[0]).unwrap();
        assert_eq!((c.value, c.is_not), (17, true));
        assert_eq!(c.operator, ee_sim::scenario::kinds::Join::End);
    }
}
