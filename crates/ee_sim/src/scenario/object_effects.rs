//! Scenario effects select an object by list index. Evaluating an object may
//! run additional effects, so only its generational ID crosses that boundary.

pub trait ObjectEffects {
    fn evaluate_object(&mut self, index: u32) -> Option<bool>;
    fn pick_object_class(&mut self, index: u32) -> Option<u32>;
}

#[cfg(not(test))]
impl<G: super::entry::ScenarioGame> ObjectEffects for super::host::EeScenarioHost<'_, G> {
    fn evaluate_object(&mut self, index: u32) -> Option<bool> {
        super::entry::evaluate_indexed::<G>(self.scene, index, false)
    }

    fn pick_object_class(&mut self, index: u32) -> Option<u32> {
        u32::try_from(super::entry::pick_object_type::<G>(self.scene, index)).ok()
    }
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: super::host::Host> ObjectEffects for T {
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
