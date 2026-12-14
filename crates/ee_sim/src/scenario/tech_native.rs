//! Scenario technology operations run before the general world views.
//! Tree walks and node updates use the live technology store directly.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::scenario::world_route::WorldOp;
use crate::tech::nodes::{EeTechNodeOp, EeTechTreeOp};
use crate::tech::tree_objects as to;

/// Resolve a technology operation. The effect's technology is queried only
/// for operations that need it, outside any borrow of the tree.
pub fn world(op: WorldOp, effect_tech: &mut dyn FnMut() -> i64) -> Option<i64> {
    let data_of = |n| to::with_node_data(n, |d| d.fields).expect("live node data");
    // the tree's node of an id (the statements' trees have it)
    let get = |t: usize, id| to::tree_get(t, id).expect("the tree's tech node");
    // a node statement's node (the read passes a live one)
    let node = |a0| to::from_handle(a0).expect("a live tech node");
    match op {
        WorldOp::ReadTechNode(a0, a1) => {
            let p = if (0..17).contains(&a0) { to::world_player(i64::from(a0)) } else { 0 };
            return Some(to::handle(to::tree_get(to::player_tree(p), a1)));
        }
        WorldOp::NodeMakesUnit(a0) => return Some(i64::from(data_of(node(a0 as i64)).mMakesUnit)),
        WorldOp::NodeResearched(a0) => return Some(i64::from(to::with_node(node(a0 as i64), |n| n.mIsResearched))),
        WorldOp::NodeSetResearched(a0, a1) => {
            to::with_node_mut(node(a0 as i64), |n| n.mIsResearched = a1);
            return Some(i64::from(a1));
        }
        WorldOp::ReadNodeAvailable(a0) => {
            return Some(to::walk_node(node(a0 as i64), EeTechNodeOp::IsAvailable, 0, false, 0) as i64)
        }
        WorldOp::Upgrade(a0, a1) => {
            return Some(crate::units::player_upgrades::at(a0, a1 as i32 as usize) as i64);
        }
        WorldOp::PlayerObserver(a0) => {
            let p = to::world_player(a0 as u32 as i64) as u64;
            if p == 0 {
                return Some(0);
            }
            return Some(crate::units::rec::with_player(p, |pl| i64::from(pl.rts().get().mObserverMode)).unwrap_or(0));
        }
        WorldOp::CreationTechNode(a0, a1) | WorldOp::CreationTechKind(a0, a1) => {
            let tech = crate::units::rec::with_class(a1, |c| c.unit_class().fields.mTechnology).unwrap_or(0);
            let n = to::tree_get(to::player_tree(to::world_player(a0.into())), tech);
            return Some(if matches!(op, WorldOp::CreationTechNode(..)) {
                to::handle(n)
            } else {
                data_of(n.expect("the tree's tech node")).mKind as i64
            });
        }
        _ => {}
    }
    let player = match op {
        WorldOp::TechMakesUnit(player)
        | WorldOp::TechObsolete(player)
        | WorldOp::TreeEndEpoch(player)
        | WorldOp::TreeResetRange(player)
        | WorldOp::TechMakeAvailable(player)
        | WorldOp::TechEpochZero(player)
        | WorldOp::TechObsoleteEpoch(player)
        | WorldOp::TechScenObsoleted(player)
        | WorldOp::TechSetObsolete(player)
        | WorldOp::TechMediaLoaded(player)
        | WorldOp::ApplyTechKind(player)
        | WorldOp::TreeWondersZero(player)
        | WorldOp::TechResearch(player)
        | WorldOp::TechClassExists(player) => player,
        _ => return None,
    };
    let t = to::player_tree(to::world_player(i64::from(player)));
    match op {
        WorldOp::TreeEndEpoch(..) => return Some(to::with_tree_mut(t, |tr| tr.mEndEpoch as i64)),
        WorldOp::TreeWondersZero(..) => {
            to::with_tree_mut(t, |tr| tr.mEpochsBeforeWonders = 0);
            return Some(0);
        }
        _ => {}
    }
    let tech = effect_tech() as i32;
    let n = || get(t, tech);
    Some(match op {
        WorldOp::TechMakesUnit(..) => i64::from(data_of(n()).mMakesUnit),
        WorldOp::TechObsolete(..) => {
            to::walk_tree(t, EeTechTreeOp::MakeObsolete, tech, 0, 0);
            0
        }
        WorldOp::TreeResetRange(..) => {
            let start = to::with_tree_mut(t, |tr| tr.mStartEpoch);
            to::walk_tree(t, EeTechTreeOp::ResetEpochRange, start, tech, 0);
            0
        }
        WorldOp::TechMakeAvailable(..) => {
            to::walk_node(n(), EeTechNodeOp::MakeAvailable, 0, false, 0);
            0
        }
        WorldOp::TechEpochZero(..) => {
            to::with_node_mut(n(), |nd| nd.mEpoch = 0);
            0
        }
        WorldOp::TechObsoleteEpoch(..) => {
            let count = crate::tech::tech_ids::epoch_count() as i32;
            to::with_node_mut(n(), |nd| nd.mObsoleteEpoch = count);
            count as i64
        }
        WorldOp::TechScenObsoleted(..) => {
            to::walk_node(n(), EeTechNodeOp::SetEditorObsoleted, 0, false, 0);
            0
        }
        WorldOp::TechSetObsolete(..) => {
            to::walk_node(n(), EeTechNodeOp::SetObsolete, 0, false, 0);
            0
        }
        WorldOp::TechMediaLoaded(..) => {
            to::with_node_mut(n(), |nd| nd.mIsUnitMediaLoaded = true);
            1
        }
        WorldOp::ApplyTechKind(..) => data_of(n()).mKind as i64,
        WorldOp::TechClassExists(..) => {
            let i = usize::try_from(data_of(n()).mUnitClass as i64).ok();
            i64::from(i.and_then(crate::world::unit_class::class_handle_at).is_some())
        }
        _ => {
            to::walk_tree(t, EeTechTreeOp::Research, tech, 0, 0);
            0
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::{nodes::EeTechNodeDataFields, store};

    #[test]
    fn scenario_reads_and_research_updates_use_the_live_node() {
        let data = EeTechNodeDataFields { mMakesUnit: true, ..Default::default() };
        let node = store::test_node(Default::default(), Some(data), false);
        let handle = node.to_raw();
        let ask = |op| world(op, &mut || panic!("a node query must not evaluate the effect"));
        assert_eq!(ask(WorldOp::NodeMakesUnit(handle)), Some(1));
        for researched in [true, false] {
            assert_eq!(ask(WorldOp::NodeSetResearched(handle, researched)), Some(i64::from(researched)));
            assert_eq!(ask(WorldOp::NodeResearched(handle)), Some(i64::from(researched)));
            assert_eq!(to::with_node(node, |n| n.mIsResearched), researched);
        }
        to::data_delete(node);
        to::node_free(node);
    }

    #[test]
    fn missing_player_has_no_tree_and_player_id_is_a_world_view_read() {
        let ask = |op| world(op, &mut || panic!("unexpected effect lookup"));
        assert_eq!(ask(WorldOp::ReadTechNode(-1, 4)), Some(0));
        assert_eq!(ask(WorldOp::PlayerId(0)), None);
    }
}
