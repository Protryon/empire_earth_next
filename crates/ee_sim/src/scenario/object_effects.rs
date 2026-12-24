//! Scenario effects select an object by list index. Evaluating an object may
//! run additional effects, so only its generational ID crosses that boundary.

use super::fields::EeScenarioObjectFields;
use crate::ids::ClassId;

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
            Self::Members => !fields.is_select_on_map && (fields.is_dynamic || empty()),
            Self::Class => super::effect::selects(fields),
            Self::Units | Self::Task(_) => true,
        }
    }
}

pub trait ObjectEffects {
    fn prepare_object(
        &mut self,
        index: u32,
        purpose: ObjectUse,
        sim_world: &mut crate::World,
    ) -> Option<EeScenarioObjectFields>;
    fn evaluate_object(&mut self, index: u32, sim_world: &mut crate::World) -> Option<bool>;
    fn pick_object_class(&mut self, index: u32, sim_world: &mut crate::World) -> Option<ClassId>;
}

#[cfg(not(test))]
impl ObjectEffects for super::host::EeScenarioHost<'_> {
    fn prepare_object(
        &mut self,
        index: u32,
        purpose: ObjectUse,
        sim_world: &mut crate::World,
    ) -> Option<EeScenarioObjectFields> {
        let mut fields = None;
        super::entry::evaluate_selected(
            self.scene,
            false,
            |records, seed| {
                let lists = records.current_lists();
                let object = lists.object(index as usize)?;
                if let ObjectUse::Task(target) = purpose {
                    lists.object(target as usize)?;
                }
                fields = Some(object.fields);
                if !purpose.needs_scan(&object.fields, || object.units.items.is_empty()) {
                    return None;
                }
                Some((super::objeval::Start::at(&lists, index, seed)?, ()))
            },
            sim_world,
        );
        fields
    }

    fn evaluate_object(&mut self, index: u32, sim_world: &mut crate::World) -> Option<bool> {
        super::entry::evaluate_indexed(self.scene, index, false, sim_world)
    }

    fn pick_object_class(&mut self, index: u32, sim_world: &mut crate::World) -> Option<ClassId> {
        super::entry::pick_object_type(self.scene, index, sim_world)
    }
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: super::host::Host> ObjectEffects for T {
    fn prepare_object(
        &mut self,
        index: u32,
        purpose: ObjectUse,
        sim_world: &mut crate::World,
    ) -> Option<EeScenarioObjectFields> {
        let fields = self.object(index as i32)?;
        if let ObjectUse::Task(target) = purpose {
            self.object(target as i32)?;
        }
        if purpose
            .needs_scan(&fields, || self.read(super::host::ScenarioRead::ObjectUnitCount(index as i32), sim_world) == 0)
        {
            self.evaluate_object(index, sim_world);
        }
        Some(fields)
    }

    fn evaluate_object(&mut self, index: u32, _sim_world: &mut crate::World) -> Option<bool> {
        match self.record(Trace::ObjectEvaluate, &[i64::from(index)]) {
            -1 => None,
            value => Some(value == 1),
        }
    }

    fn pick_object_class(&mut self, index: u32, _sim_world: &mut crate::World) -> Option<ClassId> {
        ClassId::from_record(self.record(Trace::ObjectPick, &[i64::from(index)]) as i32)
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
    object.fields.owner = 7;
    object.units.items.push(44);
    let lists = ScenarioLists::new(&store, Some(manager));
    assert!(Start::at(&lists, u32::MAX, None).is_none());
    assert!(Start::at(&lists, 0, None).unwrap().before.is_none());
    let start = Start::at(&lists, 0, Some(43)).unwrap();
    store.remove_element(id);
    assert_ne!(store.new_element(Objects), id);
    assert_eq!(start.id, id);
    assert_eq!(start.fields.owner, 7);
    let before = start.before.unwrap();
    assert_eq!((before.count, before.seed), (1, 43));
}
