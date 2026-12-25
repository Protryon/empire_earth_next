use crate::ui_host::game_cpp::Cpp;
use ee_sim::ids::{TechNodeId, UnitHandle};

/// The current player's technology node for this unit's class. A unit type without a class has no technology.
pub(crate) fn node(c: &mut impl Cpp, unit: UnitHandle, sim_world: &ee_sim::World) -> Option<TechNodeId> {
    let unit_type = c.up_unit_type(unit, sim_world)?;
    if !c.up_class_exists(unit_type, sim_world) {
        return None;
    }
    let technology = c.up_class_technology(unit_type, sim_world)?;
    c.up_node(technology, sim_world)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn a_type_without_a_class_has_no_node() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = Fake::default();
        let tree_node = TechNodeId::from_parts(0x40, 1);
        f.answer("up_unit_type", &[7]).answer("up_node", &[tree_node.to_raw() as i64]);
        let unit = UnitHandle::from_raw(0x10).unwrap();
        assert_eq!(node(&mut f, unit, sim_world), None);
        assert_eq!(f.calls(), "up_unit_type(UnitHandle(16))\nup_class_exists(ClassId(7))");
        let mut f = Fake::default();
        f.answer("up_unit_type", &[7]).answer("up_class_exists", &[1]).answer("up_node", &[tree_node.to_raw() as i64]);
        assert_eq!(node(&mut f, unit, sim_world), None, "a class without a technology has no node either");
        f.answer("up_unit_type", &[7]).answer("up_class_exists", &[1]).answer("up_class_technology", &[55]);
        assert_eq!(node(&mut f, unit, sim_world), Some(tree_node));
        let mut f = Fake::default();
        f.answer("up_unit_type", &[7]).answer("up_class_exists", &[1]).answer("up_class_technology", &[55]);
        assert_eq!(node(&mut f, unit, sim_world), None);
        assert!(f.calls().ends_with("up_class_technology(ClassId(7))\nup_node(TechnologyId(55))"));
    }
}
