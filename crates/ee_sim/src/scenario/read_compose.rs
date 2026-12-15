//! Resolve indexed scenario elements and text tokens. A token uses a saved
//! element ID, not its position in a list. Release the store before evaluation.

use super::{
    lists::ScenarioElementKind as Kind,
    store::{self, ScenarioStore},
};
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::world::unit_arrays::VecMember;

/// A text token names the first element with the requested saved ID.
fn find(store: &ScenarioStore, manager: ScenarioManagerId, kind: Kind, number: i32) -> Option<ScenarioElementId> {
    store
        .manager(manager)?
        .lists
        .list(kind)
        .iter()
        .copied()
        .find(|&id| store.element(id).is_some_and(|element| element.id() == number as u32))
}

fn first_unit_type(object: Option<ScenarioElementId>, resolve: impl FnOnce(u32) -> Option<i32>) -> i32 {
    let id = object.and_then(|id| store::with_object(id, |o| o.mUnits.as_slice().first().copied())).flatten();
    id.and_then(resolve).unwrap_or(-1)
}

fn token_object(
    store: &ScenarioStore,
    manager: ScenarioManagerId,
    number: i32,
    require_attribute: bool,
) -> Option<ScenarioElementId> {
    let id = find(store, manager, Kind::Objects, number)?;
    if require_attribute && store.element(id)?.as_object()?.mFields.mHasAttributeCheck == 0 {
        return None;
    }
    Some(id)
}

/// Evaluation can replace the object's units, so count only after it returns.
fn token_count(id: Option<ScenarioElementId>, evaluate: impl FnOnce(ScenarioElementId) -> bool) -> Option<usize> {
    let id = id?;
    evaluate(id);
    store::with_object(id, |o| o.mUnits.len())
}

fn token_value(store: &ScenarioStore, manager: ScenarioManagerId, number: i32) -> (u32, bool, u32) {
    let id = find(store, manager, Kind::Objects, number).expect("live object");
    let object = store.element(id).and_then(|e| e.as_object()).expect("live object");
    (object.mFields.mAttribute, object.mFields.mIsAttributePercent, object.mUnits.as_slice()[0])
}

fn token_condition(store: &ScenarioStore, manager: ScenarioManagerId, number: i32, attribute: bool) -> Option<u32> {
    const PLAYER_ATTRIBUTE: u32 = 2;
    let id = find(store, manager, Kind::Conditions, number)?;
    let condition = &store.element(id)?.as_condition()?.mFields;
    (condition.mType == PLAYER_ATTRIBUTE).then_some(if attribute { condition.mAttribute } else { condition.mPlayer })
}

#[cfg(not(test))]
pub(super) fn compose<G: super::entry::ScenarioGame>(
    scene: super::world_views::ScenarioContext<'_>,
    op: super::host::ScenarioRead,
    difficulty: i32,
) -> Option<i64> {
    use super::{entry, host::ScenarioRead, object_effects};
    let manager = |world: &crate::World| entry::current_manager_in(world).expect("live manager");
    Some(match op {
        ScenarioRead::Object(index) => object_effects::evaluate_indexed(index as u32, entry::current_element, |id| {
            object_effects::evaluate::<G>(scene, id)
        })
        .map_or(-1, i64::from),
        ScenarioRead::ObjectFirstUnitType(index) => {
            let id = entry::current_element(Kind::Objects, index as u32 as usize);
            i64::from(first_unit_type(id, |id| {
                let unit = entry::unit_by_id(i64::from(id));
                if unit == 0 {
                    return None;
                }
                Some(super::world_views::read_world(|w| {
                    crate::world::UnitView::from_world_handle(w, unit)
                        .and_then(|u| u.class_in(w))
                        .map_or(0, |k| k.unit_type() as i32)
                }))
            }))
        }
        ScenarioRead::TokenObject(number, check) => {
            let id = super::world_views::read_world(|w| token_object(w.scenario(), manager(w), number, check != 0));
            token_count(id, |id| object_effects::evaluate::<G>(scene, id)).map_or(-1, |n| n as i64)
        }
        ScenarioRead::TokenValue(number) => {
            let (attribute, percent, id) =
                super::world_views::read_world(|w| token_value(w.scenario(), manager(w), number));
            let unit = entry::unit_by_id(i64::from(id));
            if unit == 0 {
                0
            } else {
                i64::from(super::unit_views::read_attribute(unit, attribute, percent))
            }
        }
        ScenarioRead::TokenCondition(number, field) => {
            super::world_views::read_world(|w| token_condition(w.scenario(), manager(w), number, field != 0))
                .map_or(-1, i64::from)
        }
        ScenarioRead::Condition(index) => entry::current_element(Kind::Conditions, index as u32 as usize)
            .map_or(-1, |id| {
                i64::from(entry::ee_scenario_en_condition_evaluate::<G>(scene, entry::elem_ptr(id), difficulty))
            }),
        _ => return None,
    })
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
        let manager = store::new_manager();
        let id = store::new_element(Kind::Objects);
        store::with_manager_mut(manager, |m| m.lists.list_mut(Kind::Objects).push(id));
        store::set_element_id(id, 42);
        let lookup = |number, check| {
            crate::scenario::world_views::read_world(|world| token_object(world.scenario(), manager, number, check))
        };
        assert_eq!(token_count(lookup(0, false), |_| unreachable!()), None);
        assert_eq!(token_count(lookup(42, true), |_| unreachable!()), None);
        assert_eq!(first_unit_type(None, |_| unreachable!()), -1);
        assert_eq!(first_unit_type(Some(id), |_| unreachable!()), -1);
        store::with_object_mut(id, |o| o.mFields.mHasAttributeCheck = 1);
        let count = token_count(lookup(42, true), |object| {
            assert_eq!(object, id);
            store::with_object_mut(object, |o| {
                o.mFields.mAttribute = 12;
                o.mFields.mIsAttributePercent = true;
                o.mUnits.push(0x8000_0055);
                o.mUnits.push(9);
            });
            false
        });
        assert_eq!(count, Some(2));
        assert_eq!(
            crate::scenario::world_views::read_world(|world| token_value(world.scenario(), manager, 42)),
            (12, true, 0x8000_0055)
        );
        assert_eq!(
            first_unit_type(Some(id), |unit| {
                assert_eq!(unit, 0x8000_0055);
                Some(17)
            }),
            17
        );
        assert_eq!(first_unit_type(Some(id), |_| None), -1);
        store::remove_manager(manager);
    }

    #[test]
    fn token_fields_require_a_player_attribute_condition() {
        let mut store = ScenarioStore::new();
        let manager = store.new_manager();
        let id = store.new_element(Kind::Conditions);
        store.manager_mut(manager).unwrap().lists.list_mut(Kind::Conditions).push(id);
        *store.element_mut(id).unwrap().id_mut() = 5;
        let condition = &mut store.element_mut(id).unwrap().as_condition_mut().unwrap().mFields;
        condition.mType = 2;
        condition.mPlayer = 4;
        condition.mAttribute = 9;
        assert_eq!(token_condition(&store, manager, 5, false), Some(4));
        assert_eq!(token_condition(&store, manager, 5, true), Some(9));
        assert_eq!(token_condition(&store, manager, 0, false), None);
        store.element_mut(id).unwrap().as_condition_mut().unwrap().mFields.mType = 1;
        assert_eq!(token_condition(&store, manager, 5, false), None);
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
