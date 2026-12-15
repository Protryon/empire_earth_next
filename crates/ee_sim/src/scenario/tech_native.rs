//! Scenario technology prerequisites.
//! Tree walks and node updates use the live technology store directly.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::tech::nodes::EeTechNodeOp;
use crate::tech::tree_objects as to;

/// Test a technology prerequisite against the player's current tree.
pub(super) fn technology_available(player: i32, technology: i32) -> bool {
    if !(0..17).contains(&player) {
        return false;
    }
    use crate::units::{player::PlayerQuery, player_units::Roster};
    crate::tech::nodes::PlayerTechnology(technology).query(Roster::Slot(player as usize)).is_some_and(|node| {
        available_without_research(node, |node| to::walk_node(node, EeTechNodeOp::IsAvailable, 0, false, 0) != 0)
    })
}

/// Unit-producing nodes need no research. For other nodes, require research
/// first, then evaluate the prerequisites as if the node were unresearched.
/// The tree walk can reenter the store, so release each borrow before it.
fn available_without_research(
    node: crate::ids::TechNodeId,
    check: impl FnOnce(crate::ids::TechNodeId) -> bool,
) -> bool {
    let makes_unit = to::with_node_data(node, |d| d.fields.mMakesUnit).expect("live node data");
    let researched = to::with_node(node, |n| n.mIsResearched);
    if !makes_unit && !researched {
        return false;
    }
    to::with_node_mut(node, |n| n.mIsResearched = false);
    let result = check(node);
    to::with_node_mut(node, |n| n.mIsResearched = researched);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::{nodes::EeTechNodeDataFields, store};

    #[test]
    fn scenario_reads_and_research_updates_use_the_live_node() {
        for makes_unit in [false, true] {
            let data = EeTechNodeDataFields { mMakesUnit: makes_unit, ..Default::default() };
            let node = store::test_node(Default::default(), Some(data), false);
            for researched in [true, false] {
                for allowed in [true, false] {
                    to::with_node_mut(node, |n| n.mIsResearched = researched);
                    let mut walked = false;
                    let available = available_without_research(node, |id| {
                        assert_eq!(id, node);
                        assert!(!to::with_node(id, |n| n.mIsResearched));
                        walked = true;
                        allowed
                    });
                    assert_eq!(walked, makes_unit || researched);
                    assert_eq!(available, walked && allowed);
                    assert_eq!(to::with_node(node, |n| n.mIsResearched), researched);
                }
            }
            to::data_delete(node);
            to::node_free(node);
        }
    }

    #[test]
    fn missing_player_has_no_tree() {
        assert!(!technology_available(-1, 4));
    }
}
