//! Resolve indexed scenario elements and text tokens. A token uses a saved
//! element ID, not its position in a list. Release the store before evaluation.

use super::{
    kinds::ConditionKind,
    lists::ScenarioElementKind as Kind,
    store::{ScenarioLists, ScenarioStore},
};
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::world::unit_arrays::VecMember;

/// A text token names the first element with the requested saved ID.
fn find(lists: &ScenarioLists<'_>, kind: Kind, number: i32) -> Option<ScenarioElementId> {
    lists.list(kind).iter().copied().find(|&id| lists.by_id(id).is_some_and(|element| element.id() == number as u32))
}

pub(super) fn first_unit_id(object: Option<&super::elements::EESMObject>) -> Option<u32> {
    object?.mUnits.as_slice().first().copied()
}

fn token_object(lists: &ScenarioLists<'_>, number: i32, require_attribute: bool) -> Option<ScenarioElementId> {
    let id = find(lists, Kind::Objects, number)?;
    if require_attribute && lists.object_by_id(id)?.mFields.mHasAttributeCheck == 0 {
        return None;
    }
    Some(id)
}

/// Evaluation can replace the object's units, so count only after it returns.
fn token_count(lists: &ScenarioLists<'_>, id: ScenarioElementId) -> Option<usize> {
    Some(lists.object_by_id(id)?.mUnits.len())
}

fn token_value(lists: &ScenarioLists<'_>, number: i32) -> (u32, bool, u32) {
    let id = find(lists, Kind::Objects, number).expect("live object");
    let object = lists.object_by_id(id).expect("live object");
    (object.mFields.mAttribute, object.mFields.mIsAttributePercent, object.mUnits.as_slice()[0])
}

fn token_condition(lists: &ScenarioLists<'_>, number: i32) -> Option<(u32, u32)> {
    let id = find(lists, Kind::Conditions, number)?;
    let condition = &lists.by_id(id)?.as_condition()?.mFields;
    condition.is(ConditionKind::PlayerAttribute).then_some((condition.mPlayer, condition.mAttribute))
}

#[cfg(not(test))]
impl super::tokens::TokenHost for super::host::EeScenarioHost<'_> {
    fn object_token(&mut self, number: i32, attribute: bool, sim_world: &mut crate::World) -> Option<i64> {
        let scene = self.scene;
        let mut value = None;
        super::entry::evaluate_then(
            scene,
            false,
            |records, seed| {
                let lists = records.live_lists();
                let id = token_object(&lists, number, attribute)?;
                Some((super::objeval::Start::read(&lists, id, seed), id))
            },
            Some(|edit: super::world_views::ScenarioEdit<'_, '_>, id| {
                let records = edit.snapshot();
                let Some(count) = token_count(&records.lists(), id) else { return };
                if !attribute {
                    value = Some(count as i64);
                } else if count != 0 {
                    // Re-resolve the saved ID after evaluation, as a later token would.
                    let (attribute, percent, unit) = token_value(&records.live_lists(), number);
                    value = Some(i64::from(records.attribute(unit, attribute, percent)));
                }
            }),
            sim_world,
        )?;
        value
    }

    fn player_token(&mut self, number: i32, sim_world: &crate::World) -> Option<(u32, u32)> {
        self.scene.records(|records| token_condition(&records.live_lists(), number), sim_world)
    }
}

/// Preserve the temporary allocation and queue-copy order, including when
/// loading an old save suppresses the append. No callback runs in this borrow.
pub(super) fn pending_population(
    store: &mut ScenarioStore,
    manager: ScenarioManagerId,
    source: Option<ScenarioElementId>,
    player: u32,
    amount: u32,
) {
    let effect = store.new_element(Kind::Effects);
    if let Some((dst, src)) = source.and_then(|id| store.get2_mut(effect, id)) {
        dst.as_effect_mut().unwrap().copy_from(src.as_effect().unwrap());
    }
    let fields = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
    fields.mPlayer = player;
    fields.mPlayerAttributeMode = 0;
    fields.mPlayerAttributeAmount = amount;
    store.add_pending_copy(manager, Some(effect));
    store.remove_element(effect);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_tokens_evaluate_by_saved_id_before_reading_units() {
        let mut world = crate::World::new();
        let manager = world.scenario_mut().new_manager();
        let id = world.scenario_mut().new_element(Kind::Objects);
        world.scenario_mut().manager_mut(manager).unwrap().lists.list_mut(Kind::Objects).push(id);
        *world.scenario_mut().element_mut(id).unwrap().id_mut() = 42;
        assert!(token_object(&ScenarioLists::new(world.scenario(), Some(manager)), 0, false).is_none());
        assert!(token_object(&ScenarioLists::new(world.scenario(), Some(manager)), 42, true).is_none());
        assert_eq!(first_unit_id(None), None);
        assert_eq!(first_unit_id(world.scenario().element(id).unwrap().as_object()), None);
        world.scenario_mut().element_mut(id).unwrap().as_object_mut().unwrap().mFields.mHasAttributeCheck = 1;
        let object = token_object(&ScenarioLists::new(world.scenario(), Some(manager)), 42, true).unwrap();
        assert_eq!(object, id);
        {
            let o = world.scenario_mut().element_mut(object).unwrap().as_object_mut().unwrap();
            o.mFields.mAttribute = 12;
            o.mFields.mIsAttributePercent = true;
            o.mUnits.push(0x8000_0055);
            o.mUnits.push(9);
        }
        assert_eq!(token_count(&ScenarioLists::new(world.scenario(), Some(manager)), object), Some(2));
        assert_eq!(token_value(&ScenarioLists::new(world.scenario(), Some(manager)), 42), (12, true, 0x8000_0055));
        assert_eq!(first_unit_id(world.scenario().element(id).unwrap().as_object()), Some(0x8000_0055));
        world.scenario_mut().remove_manager(manager);
    }

    #[test]
    fn token_fields_require_a_player_attribute_condition() {
        let mut store = ScenarioStore::new();
        let manager = store.new_manager();
        let id = store.new_element(Kind::Conditions);
        store.manager_mut(manager).unwrap().lists.list_mut(Kind::Conditions).push(id);
        *store.element_mut(id).unwrap().id_mut() = 5;
        let condition = &mut store.element_mut(id).unwrap().as_condition_mut().unwrap().mFields;
        condition.mType = ConditionKind::PlayerAttribute.code();
        condition.mPlayer = 4;
        condition.mAttribute = 9;
        let lists = super::super::store::ScenarioLists::new(&store, Some(manager));
        let (source, test) = lists.condition_test(0).unwrap();
        assert_eq!(source, id);
        assert!(lists.condition_test(5).is_none());
        assert_eq!(token_condition(&ScenarioLists::new(&store, Some(manager)), 5), Some((4, 9)));
        assert_eq!(token_condition(&ScenarioLists::new(&store, Some(manager)), 0), None);
        store.element_mut(id).unwrap().as_condition_mut().unwrap().mFields.mType = 1;
        assert_eq!(token_condition(&ScenarioLists::new(&store, Some(manager)), 5), None);
        assert_eq!((test.kind, test.player, test.attribute), (Some(ConditionKind::PlayerAttribute), 4, 9));
    }

    #[test]
    fn pending_population_copies_the_effect() {
        let mut store = ScenarioStore::new();
        let manager = store.new_manager();
        let source = store.new_element(Kind::Effects);
        let effect = store.element_mut(source).unwrap().as_effect_mut().unwrap();
        effect.mFields.mPlayerAttributeMode = 3;
        effect.mObjects.push(49);
        pending_population(&mut store, manager, Some(source), 2, 150);
        let id = store.manager(manager).unwrap().lists.list(Kind::Pending)[0];
        assert_ne!(id, source);
        assert_eq!(store.element(source).unwrap().as_effect().unwrap().mFields.mPlayerAttributeMode, 3);
        store.remove_element(source);
        let queued = store.element(id).unwrap().as_effect().unwrap();
        assert_eq!(queued.mObjects.as_slice(), [49]);
        let e = &queued.mFields;
        assert_eq!((e.mPlayer, e.mPlayerAttributeMode, e.mPlayerAttributeAmount), (2, 0, 150));
        store.manager_mut(manager).unwrap().fields.mB234 = true;
        pending_population(&mut store, manager, None, 3, 10);
        assert_eq!(store.manager(manager).unwrap().lists.list(Kind::Pending).as_slice(), [id]);
    }
}
