//! Scenario effects select an object by list index. Evaluating an object may
//! run additional effects, so only its generational ID crosses that boundary.

use super::fields::EeScenarioObjectFields;

/// Effects use the object's fields as they were before evaluation. A task
/// must find its destination before it can evaluate the source.
#[derive(Clone, Copy)]
pub enum ObjectUse {
    Members,
    Class,
    Units,
    Task(u32),
}

impl ObjectUse {
    fn needs_scan(self, fields: &EeScenarioObjectFields, empty: impl FnOnce() -> bool) -> bool {
        match self {
            Self::Members => !fields.mIsSelectOnMap && (fields.mIsDynamic || empty()),
            Self::Class => super::effect::selects(fields),
            Self::Units | Self::Task(_) => true,
        }
    }
}

pub trait ObjectEffects {
    fn prepare_object(&mut self, index: u32, purpose: ObjectUse) -> Option<EeScenarioObjectFields>;
    fn evaluate_object(&mut self, index: u32) -> Option<bool>;
    fn pick_object_class(&mut self, index: u32) -> Option<u32>;
}

#[cfg(not(test))]
impl ObjectEffects for super::host::EeScenarioHost<'_> {
    fn prepare_object(&mut self, index: u32, purpose: ObjectUse) -> Option<EeScenarioObjectFields> {
        let mut fields = None;
        super::entry::evaluate_selected(self.scene, false, |records, seed| {
            let lists = records.current_lists();
            let object = lists.object(index as usize)?;
            if let ObjectUse::Task(target) = purpose {
                lists.object(target as usize)?;
            }
            fields = Some(object.mFields);
            if !purpose.needs_scan(&object.mFields, || object.mUnits.items.is_empty()) {
                return None;
            }
            Some((super::objeval::Start::at(&lists, index, seed)?, ()))
        });
        fields
    }

    fn evaluate_object(&mut self, index: u32) -> Option<bool> {
        super::entry::evaluate_indexed(self.scene, index, false)
    }

    fn pick_object_class(&mut self, index: u32) -> Option<u32> {
        u32::try_from(super::entry::pick_object_type(self.scene, index)).ok()
    }
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: super::host::Host> ObjectEffects for T {
    fn prepare_object(&mut self, index: u32, purpose: ObjectUse) -> Option<EeScenarioObjectFields> {
        let fields = self.object(index as i32)?;
        if let ObjectUse::Task(target) = purpose {
            self.object(target as i32)?;
        }
        if purpose.needs_scan(&fields, || self.read(super::host::ScenarioRead::ObjectUnitCount(index as i32)) == 0) {
            self.evaluate_object(index);
        }
        Some(fields)
    }

    fn evaluate_object(&mut self, index: u32) -> Option<bool> {
        match self.record(Trace::ObjectEvaluate, &[i64::from(index)]) {
            -1 => None,
            value => Some(value == 1),
        }
    }

    fn pick_object_class(&mut self, index: u32) -> Option<u32> {
        self.record(Trace::ObjectPick, &[i64::from(index)]).try_into().ok()
    }
}

#[test]
fn object_start_keeps_the_selected_generation_and_unsigned_index() {
    use super::{
        lists::ScenarioElementKind::Objects,
        objeval::Start,
        store::{ScenarioLists, ScenarioStore},
    };
    let mut store = ScenarioStore::new();
    let manager = store.new_manager();
    let id = store.new_element(Objects);
    store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(id);
    let object = store.element_mut(id).unwrap().as_object_mut().unwrap();
    object.mFields.mOwner = 7;
    object.mUnits.items.push(44);
    let lists = ScenarioLists::new(&store, Some(manager));
    assert!(Start::at(&lists, u32::MAX, None).is_none());
    assert!(Start::at(&lists, 0, None).unwrap().before.is_none());
    let start = Start::at(&lists, 0, Some(43)).unwrap();
    store.remove_element(id);
    assert_ne!(store.new_element(Objects), id);
    assert_eq!(start.id, id);
    assert_eq!(start.fields.mOwner, 7);
    let before = start.before.unwrap();
    assert_eq!((before.mCount, before.mSeed), (1, 43));
}
