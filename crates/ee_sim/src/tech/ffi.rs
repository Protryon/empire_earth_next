//! Safe Rust entry points for the tech tree and `EEEvent`.

use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::tech::tree::{self, SumCostsView};

/// `EETechTreeNode::Load`: the `k`th unit class's cost table (seven costs).
pub fn class_costs(costs: &[i32; 7], k: u32, factors: &[f32; 4]) -> [i32; 7] {
    let factor = tree::class_cost_factor(k, factors);
    tree::class_costs(costs, factor)
}

/// `EETechTree::SumCosts`: adds to the seven `costs`.
pub fn sum_costs(
    view: &mut impl SumCostsView,
    id: Option<TechnologyId>,
    unit_class: Option<ClassId>,
    costs: &mut [i32; 7],
) {
    tree::sum_costs(view, id, unit_class, costs);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_ids::ResourceType;
    use crate::tech::tree::SumCostsNode;

    struct TestView {
        calls: i32,
    }

    impl SumCostsView for TestView {
        fn node(&mut self, id: TechnologyId) -> Option<SumCostsNode> {
            (id == TechnologyId::new(1000)).then_some(SumCostsNode {
                id,
                available: true,
                researched: false,
                unit_class: None,
                prerequisites: [Some(TechnologyId::new(0)); 4],
            })
        }
        fn cost(&mut self, _id: TechnologyId, resource: ResourceType, _unit_class: Option<ClassId>) -> i32 {
            self.calls += 1;
            resource.raw() * 10
        }
        fn class_technology(&mut self, _unit_class: ClassId) -> Option<TechnologyId> {
            None
        }
    }

    #[test]
    fn sum_and_class_costs_through_the_abi() {
        let mut view = TestView { calls: 0 };
        let mut costs = [1i32; 7];
        sum_costs(&mut view, Some(TechnologyId::new(1000)), Some(ClassId::new(5)), &mut costs);
        let out = class_costs(&[10, 20, 30, 40, 50, 60, 70], 2, &[2.0, 0.5, 3.0, 4.0]);
        assert_eq!(costs, [1, 1, 21, 31, 41, 51, 61]);
        assert_eq!(view.calls, 5);
        assert_eq!(out, [5, 10, 15, 20, 25, 30, 35]);
    }
}
