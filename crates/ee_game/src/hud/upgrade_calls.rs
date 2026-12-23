use crate::ui_host::game_cpp::Cpp;
use ee_sim::ids::{TechNodeId, UnitHandle};

/// The technology of a unit type without a class.
const UP_NO_TECHNOLOGY: i64 = 100000;

/// The current player's technology node for this unit's class.
pub(crate) fn node(c: &mut impl Cpp, unit: UnitHandle, sim_world: &ee_sim::World) -> Option<TechNodeId> {
    let unit_type = c.up_unit_type(unit, sim_world);
    let technology = if c.up_class_exists(unit_type, sim_world) {
        c.up_class_technology(unit_type, sim_world)
    } else {
        UP_NO_TECHNOLOGY
    };
    c.up_node(technology, sim_world)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn the_node_falls_back_to_no_technology() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = Fake::default();
        let tree_node = TechNodeId::from_parts(0x40, 1);
        f.answer("up_unit_type", &[7]).answer("up_node", &[tree_node.to_raw() as i64]);
        let unit = UnitHandle::from_raw(0x10).unwrap();
        assert_eq!(node(&mut f, unit, sim_world), Some(tree_node));
        assert_eq!(f.calls(), "up_unit_type(UnitHandle(16))\nup_class_exists(7)\nup_node(100000)");
        let mut f = Fake::default();
        f.answer("up_class_exists", &[1]).answer("up_class_technology", &[55]);
        assert_eq!(node(&mut f, unit, sim_world), None);
        assert!(f.calls().ends_with("up_class_technology(0)\nup_node(55)"));
    }
}
