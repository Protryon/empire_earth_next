//! Scenario editor operations shared by the form, trigger pages and script driver.
//! Each read copies only the requested fields. UI callbacks run outside the borrow.
use crate::sim_world::WorldCell;
use ee_sim::ids::ScenarioElementId;
use ee_sim::scenario::{
    area_fields::EeScenarioAreaFields,
    fields::{EeScenarioConditionFields, EeScenarioEffectFields, EeScenarioObjectFields, EeScenarioTriggerFields},
    store::{ScenarioElement, ScenarioStore},
    trigger_members::TriggerList,
};
use ee_sim::world::unit_arrays::VecMember;

pub(crate) enum Fields {
    Trigger(EeScenarioTriggerFields),
    Condition(EeScenarioConditionFields),
    Effect(EeScenarioEffectFields),
    Area(EeScenarioAreaFields),
    Object(EeScenarioObjectFields),
}

impl Fields {
    pub(crate) fn read(_owner: &WorldCell, id: ScenarioElementId, sim_world: &ee_sim::World) -> Option<Self> {
        (|world: &ee_sim::World| {
            Some(match world.scenario().element(id)? {
                ScenarioElement::Trigger(t) => Self::Trigger(t.mFields),
                ScenarioElement::Condition(c) => Self::Condition(c.mFields),
                ScenarioElement::Effect(e) => Self::Effect(e.mFields),
                ScenarioElement::Area(a) => Self::Area(a.mFields),
                ScenarioElement::Object(o) => Self::Object(o.mFields),
            })
        })(sim_world)
    }
    pub(crate) fn trigger(self) -> Option<EeScenarioTriggerFields> {
        if let Self::Trigger(f) = self {
            Some(f)
        } else {
            None
        }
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
            Self::ConditionName => &row.as_condition()?.mName,
            Self::ConditionText => &row.as_condition()?.mText,
            Self::ConditionChat => &row.as_condition()?.mChatText,
            Self::EffectName => &row.as_effect()?.mName,
            Self::EffectText => &row.as_effect()?.mText,
            Self::EffectMessage => &row.as_effect()?.mMessage,
            Self::EffectNewName => &row.as_effect()?.mNewName,
            Self::EffectFile => &row.as_effect()?.mFileName,
            Self::EffectDescription => &row.as_effect()?.mDescription,
            Self::TriggerName => &row.as_trigger()?.mName,
            Self::TriggerText => &row.as_trigger()?.mText,
            Self::ObjectName => &row.as_object()?.mName,
            Self::AreaName => &row.as_area()?.mName,
            Self::AreaText => &row.as_area()?.mText,
        })
    }
    pub(crate) fn read(self, _owner: &WorldCell, id: ScenarioElementId, sim_world: &ee_sim::World) -> Option<Vec<u8>> {
        (|world: &ee_sim::World| Some(self.value(world.scenario().element(id)?)?.bytes_vec()))(sim_world)
    }
    fn assign(self, row: &mut ScenarioElement, bytes: &[u8]) -> Option<()> {
        let field = match self {
            Self::ConditionName => &mut row.as_condition_mut()?.mName,
            Self::ConditionText => &mut row.as_condition_mut()?.mText,
            Self::ConditionChat => &mut row.as_condition_mut()?.mChatText,
            Self::EffectName => &mut row.as_effect_mut()?.mName,
            Self::EffectText => &mut row.as_effect_mut()?.mText,
            Self::EffectMessage => &mut row.as_effect_mut()?.mMessage,
            Self::EffectNewName => &mut row.as_effect_mut()?.mNewName,
            Self::EffectFile => &mut row.as_effect_mut()?.mFileName,
            Self::EffectDescription => &mut row.as_effect_mut()?.mDescription,
            Self::TriggerName => &mut row.as_trigger_mut()?.mName,
            Self::TriggerText => &mut row.as_trigger_mut()?.mText,
            Self::AreaName => &mut row.as_area_mut()?.mName,
            Self::AreaText => &mut row.as_area_mut()?.mText,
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
    AddObject(u32),
    Units(&'a [u32]),
    Enabled(bool),
    Looping(bool),
    Cinematic(bool),
    Duration(u32),
    Operator(TriggerList, usize, i32),
    Delete(TriggerList, usize),
    Condition { index: usize, negate: bool, value: u32 },
    Effect { index: usize, delay: u32, value: u32 },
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
            Self::Objects(items) => store.element_mut(id)?.as_effect_mut()?.mObjects.assign(items),
            Self::AddObject(item) => store.element_mut(id)?.as_effect_mut()?.mObjects.push(item),
            Self::Units(items) => store.element_mut(id)?.as_object_mut()?.mUnits.assign(items),
            Self::Enabled(value) => store.element_mut(id)?.as_trigger_mut()?.mFields.mIsOn = value,
            Self::Looping(value) => store.element_mut(id)?.as_trigger_mut()?.mFields.mIsLooping = value,
            Self::Cinematic(value) => store.element_mut(id)?.as_trigger_mut()?.mFields.mIsInCinematic = value,
            Self::Duration(value) => store.element_mut(id)?.as_trigger_mut()?.mFields.mConditionDuration = value,
            Self::Operator(list, index, value) => store.trigger_entries(id).set_operator(list, index, value),
            Self::Delete(list, index) => store.trigger_entries(id).delete(list, index),
            Self::Condition { index, negate, value } => store.trigger_entries(id).set_condition(index, negate, value),
            Self::Effect { index, delay, value } => store.trigger_entries(id).set_effect(index, delay, value),
            Self::Rectangle(bounds) => {
                store.element_mut(id).and_then(|e| e.as_area_mut()).expect("live area").set_rectangle(bounds)
            }
            Self::Anchor([x, y]) => {
                store.element_mut(id).and_then(|e| e.as_area_mut()).expect("live area").set_anchor(x, y)
            }
            Self::SelectMode(mode) => store.element_mut(id)?.as_area_mut()?.mFields.mSelectMode = mode,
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
        assert_eq!(store.element(object).unwrap().as_object().unwrap().mUnits.items, [7, 9]);
        assert_eq!(store.element(area).unwrap().as_area().unwrap().mFields.mSelectMode, 2);
        store.remove_element(effect);
        let replacement = store.new_element(Effects);
        assert!(Edit::AddObject(3).apply(&mut store, effect).is_none());
        assert!(store.element(replacement).unwrap().as_effect().unwrap().mObjects.items.is_empty());
    }

    #[test]
    fn clause_edits_modify_the_selected_trigger_entries_in_order() {
        let mut store = ScenarioStore::new();
        let trigger = store.new_element(Triggers);
        for edit in [
            Edit::Cinematic(true),
            Edit::Condition { index: 0, negate: true, value: 17 },
            Edit::Operator(TriggerList::Conditions, 0, 1),
            Edit::Effect { index: 0, delay: 9, value: 11 },
        ] {
            edit.apply(&mut store, trigger).unwrap();
        }
        let t = store.element(trigger).unwrap().as_trigger().unwrap();
        assert!(t.mFields.mIsInCinematic);
        assert_eq!(t.mConditions.items.len(), 2);
        let c = store.cond_entry(t.mConditions.items[0]).unwrap();
        assert_eq!((c.mValue, c.mIsNot, c.mOperator), (17, true, 1));
        let e = store.eff_entry(t.mEffects.items[0]).unwrap();
        assert_eq!((e.mDelay, e.mEffectIndex), (9, 11));

        Edit::Delete(TriggerList::Conditions, 1).apply(&mut store, trigger).unwrap();
        let t = store.element(trigger).unwrap().as_trigger().unwrap();
        assert_eq!(t.mConditions.items.len(), 1);
        let c = store.cond_entry(t.mConditions.items[0]).unwrap();
        assert_eq!((c.mValue, c.mIsNot), (17, true));
        assert_eq!(c.mOperator, ee_sim::scenario::ids::EE_SCENARIO_SM_TRIGGER_OPERATOR_END);
    }
}
