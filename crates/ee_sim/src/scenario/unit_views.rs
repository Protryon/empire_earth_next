//! Resolve attribute sources from the same World, including the upgrade's original
//! class when it differs from the current class.

use crate::scenario::attribute::UnitParts;
use crate::scenario::host::ScenarioRead;

impl<'w> UnitParts<'w> {
    fn resolve(world: &'w crate::World, id: crate::ids::UnitId) -> Option<Self> {
        let unit = world.units().get(id)?;
        let complex = unit.unit.mComplexUnit.and_then(|cid| world.units().get(cid));
        let stats = world.upgrade(crate::ids::StatsHandle::opt_raw(unit.unit.mStats) as u64);
        let class = unit.unit.mUnitClass.and_then(|cid| world.class(cid));
        let stats_class = stats.and_then(|s| s.class_id()).and_then(|cid| world.class(cid));
        Some(Self { unit, complex, stats, class, stats_class })
    }
}

/// Evaluate a native attribute without re-entering the host for each member.
pub(super) fn read_attribute(unit: u64, attribute: u32, percent: bool) -> i32 {
    crate::scenario::world_views::read_world(|world| {
        crate::scenario::world_views::unit_id_in(world, unit)
            .and_then(|id| UnitParts::resolve(world, id))
            .map_or(0, |parts| parts.attribute(attribute, percent))
    })
}

/// The read ops the world views answer (the rest are the host's): `cpp(op)` asks the host for the context's unit
/// (`ScenarioRead::ContextUnit`); None when the host must answer (a member no record holds, an index the arrays
/// do not have).
pub(super) fn read(cpp: &mut dyn FnMut(ScenarioRead) -> i64, op: ScenarioRead) -> Option<i64> {
    use crate::scenario::host::*;
    use crate::world::ClassView;
    let pack = |x: i64, y: i64| (x as u32 as i64) | (((y as u32) as u64) << 32) as i64;
    if matches!(op, ScenarioRead::UnitTile | ScenarioRead::UnitHasComplex) {
        let h = cpp(ScenarioRead::ContextUnit) as u64;
        return crate::scenario::world_views::read_world(|w| {
            let id = crate::scenario::world_views::unit_id_in(w, h)?;
            let u = w.units().get(id)?;
            Some(if op == ScenarioRead::UnitTile {
                pack(i64::from(u.rts.mTileX), i64::from(u.rts.mTileY))
            } else {
                i64::from(u.unit.mComplexUnit.is_some())
            })
        });
    }
    crate::scenario::world_views::with_read(|t| {
        let class = |a: i32| if a < 0 { None } else { ClassView::by_index(t, a as usize) };
        match op {
            ScenarioRead::ClassCount => Some(ClassView::count(t) as i64),
            ScenarioRead::ClassExists(a) => Some(class(a).is_some() as i64),
            ScenarioRead::ClassSelectable(a) => {
                Some(class(a).is_some_and(|k| k.unit_class().fields.mIsScenarioSelectable) as i64)
            }
            ScenarioRead::ClassCategory(a) => Some(class(a)?.category() as i64),
            ScenarioRead::ClassEpoch(a) => Some(class(a)?.unit_class().fields.mEpoch as i64),
            ScenarioRead::ClassFamily(a) => Some(class(a)?.family() as i64),
            ScenarioRead::ClassAiKind(a) => Some(class(a)?.ai_kind() as i64),
            ScenarioRead::ClassType(a) => Some(class(a)?.unit_type() as i32 as i64),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trigger_attribute_reads_do_not_reenter_the_registered_world() {
        use crate::ids::{ClassId, StatsHandle};

        use crate::scenario::world_views::write_world;
        use crate::world::{Unit, UnitClass, UnitClassUpgrade};

        // Carrier Strike and The Meat Grinder evaluate a unit attribute on the first tick.
        // Resolve both classes through the registered World so a second global read panics.
        let mut base = UnitClass::new();
        base.fields.mHitPoints = 90;
        let mut current = UnitClass::new();
        current.fields.mHitPoints = 60;
        let (_classes, _) = crate::world::unit_class::install_test_classes(vec![Some(base), Some(current)]);
        let (id, handle, upgrade) = write_world(|w| {
            let mut stats = UnitClassUpgrade::new(Some(ClassId::new(0)));
            stats.fields.mMaxHitPoints = 120;
            let upgrade = w.register_upgrade(stats);
            let mut unit = Box::new(Unit::new(false));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
            unit.unit.mUnitClass = Some(ClassId::new(1));
            unit.unit.mStats = StatsHandle::from_u64(upgrade);
            let (id, handle) = w.units_mut().insert(unit, false);
            (id, handle, upgrade)
        });

        assert_eq!(read_attribute(handle, 33, false), 30);
        // Attribute 33 is the upgrade bonus as a percentage of the current class.
        assert_eq!(read_attribute(handle, 33, true), 50);
        assert_eq!(read(&mut |_| handle as i64, ScenarioRead::UnitHasComplex), Some(0));

        write_world(|w| {
            w.units_mut().remove(id);
            w.remove_upgrade(upgrade);
        });
    }

    #[test]
    fn attributes_borrow_the_current_and_upgrade_classes_and_complex_owner() {
        use crate::ids::{ClassId, StatsHandle};
        use crate::world::{Unit, UnitClass, UnitClassUpgrade};
        let mut world = crate::World::new();
        let base = ClassId::new(1);
        let current = ClassId::new(2);
        for (id, hp) in [(base, 90), (current, 60)] {
            let mut class = UnitClass::new();
            class.fields.mHitPoints = hp;
            world.unit_classes_mut().insert(id, class);
        }
        let mut upgrade = UnitClassUpgrade::new(Some(base));
        upgrade.fields.mMaxHitPoints = 120;
        let stats = world.register_upgrade(upgrade);
        let mut owner = Box::new(Unit::new(true));
        owner.complex.mUnitVariables = vec![6, -3];
        owner.physical_model.scale = 2.9;
        let (cid, _) = world.units_mut().insert(owner, false);
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(cid);
        part.unit.mUnitClass = Some(current);
        part.unit.mStats = StatsHandle::from_u64(stats);
        part.unit.mHitPoints = 30;
        let (id, _) = world.units_mut().insert(part, false);
        let parts = UnitParts::resolve(&world, id).unwrap();
        assert_eq!(parts.attribute(0, true), 25);
        assert_eq!(parts.attribute(13, false), 2);
        assert_eq!(parts.attribute(18, false), -3);
        assert_eq!(parts.attribute(19, false), 0);
        assert_eq!(parts.attribute(33, false), 30);
        assert_eq!(parts.attribute(33, true), 50);
        assert!(UnitParts::resolve(&crate::World::new(), id).is_none());
        world.remove_upgrade(stats);
        assert_eq!(UnitParts::resolve(&world, id).unwrap().attribute(0, true), 30);
    }
}
