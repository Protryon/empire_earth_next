//! A scenario object's unit class filter (`EESMObject::AcceptsClass`) and its choice of a class to create
//! (`PickUnitType`) over the host's reads of the unit class table and the unit sets.

use crate::ids::ClassId;
use crate::scenario::host::ScenarioRead;
use crate::scenario::host::*;
use crate::unit_ids::EEUnitCategory;

/// The unit set no scenario object takes (by category): the row `rubble_debris` of `dbunitset.csv`, a key of the table.
const EXCLUDED_SET: i32 = 0x79;

/// The object's filter (`EESMObject`'s plain members).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioObjectFilter {
    /// The one unit type the object takes; none for any that a scenario may choose.
    pub class: Option<ClassId>,
    pub family: u32,
    pub parent: u32,
}

/// Class filtering only needs catalog data. It cannot select players or
/// consume a random draw while holding a borrowed world.
pub trait ClassQuery {
    fn read_class(&mut self, op: ScenarioRead, sim_world: &crate::World) -> i64;
}

impl<H: Host> ClassQuery for H {
    fn read_class(&mut self, op: ScenarioRead, sim_world: &crate::World) -> i64 {
        self.class_query(op, sim_world)
    }
}

/// The family filter's part after the class's own tests: epoch (1..0xf), family (0x10..0x4b), AI kind
/// (0x4c..0x74), a unit set (past 0x74; `type_` is what the set must contain); `None` when the filter's value is
/// past the last set (the caller keeps its answer).
fn family_matches<H: ClassQuery>(
    host: &mut H,
    family: u32,
    class: i32,
    set_value: i32,
    sim_world: &crate::World,
) -> Option<bool> {
    if family == 0 {
        Some(true)
    } else if family <= 0xf {
        Some(family == (host.read_class(ScenarioRead::ClassEpoch(class), sim_world) as u32).wrapping_add(1))
    } else if family <= 0x4b {
        Some(family - 0x10 == host.read_class(ScenarioRead::ClassFamily(class), sim_world) as u32)
    } else if family <= 0x74 {
        Some(family - 0x4c == host.read_class(ScenarioRead::ClassAiKind(class), sim_world) as u32)
    } else if family <= (host.read_class(ScenarioRead::UnitSetCount, sim_world) as u32).wrapping_add(0x74) {
        let has = host.read_class(ScenarioRead::UnitSetHas((family - 0x75) as i32, set_value), sim_world);
        if has < 0 {
            None
        } else {
            Some(has != 0)
        }
    } else {
        None
    }
}

/// A category no scenario object takes.
fn is_shot(category: EEUnitCategory) -> bool {
    use EEUnitCategory::*;
    matches!(category, kUnitCategoryProjectile | kUnitCategoryBomb | kUnitCategoryMissile | kUnitCategoryTorpedo)
}

/// `EESMObject::AcceptsClass`: whether a unit class passes the object's filter.
pub fn accepts_class<H: ClassQuery>(
    host: &mut H,
    o: &EeScenarioObjectFilter,
    class: ClassId,
    sim_world: &crate::World,
) -> bool {
    let c = class.raw().into();
    let mut result = match o.class {
        Some(wanted) => wanted == class,
        None => host.read_class(ScenarioRead::ClassSelectable(c), sim_world) != 0,
    };
    if result && host.read_class(ScenarioRead::ClassExists(c), sim_world) != 0 {
        let category = host.read_class(ScenarioRead::ClassCategory(c), sim_world) as u32;
        if EEUnitCategory::from_id(category).is_some_and(is_shot)
            || host.read_class(ScenarioRead::CategoryInSet(category as i32, EXCLUDED_SET), sim_world) != 0
        {
            result = false;
        } else if let Some(m) = family_matches(host, o.family, c, c, sim_world) {
            result = m;
        }
    }
    result
}

/// Keep the draw outside the arena borrow. Only a nonempty family choice
/// consumes a sample, even when it contains just one class.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ClassPick {
    Fixed(Option<ClassId>),
    Draw(Vec<ClassId>),
}

impl ClassPick {
    pub(super) fn filtered(
        host: &mut impl ClassQuery,
        filter: EeScenarioObjectFilter,
        sim_world: &crate::World,
    ) -> Self {
        if filter.class.is_some() {
            return Self::Fixed(filter.class);
        }
        let classes = eligible_classes(host, filter.family, sim_world);
        if classes.is_empty() {
            Self::Fixed(None)
        } else {
            Self::Draw(classes)
        }
    }
}

/// Collect the unit types in table order. Keep duplicates, so the subsequent random draw has the original bounds and
/// weighting.
pub(super) fn eligible_classes<H: ClassQuery>(host: &mut H, family: u32, sim_world: &crate::World) -> Vec<ClassId> {
    let mut classes = Vec::new();
    let count = host.read_class(ScenarioRead::ClassCount, sim_world) as i32;
    for i in 0..count {
        if host.read_class(ScenarioRead::ClassExists(i), sim_world) == 0 {
            continue;
        }
        let category = host.read_class(ScenarioRead::ClassCategory(i), sim_world) as u32;
        if EEUnitCategory::from_id(category).is_some_and(is_shot) {
            continue;
        }
        let kind = host.read_class(ScenarioRead::ClassType(i), sim_world) as i32;
        if family_matches(host, family, i, kind, sim_world) == Some(true) {
            classes.extend(ClassId::from_record(kind));
        }
    }
    classes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Classes: (exists, selectable, category, epoch, family, AI kind, type); one unit set {3, 5}.
    struct World {
        classes: Vec<(bool, bool, u32, i32, u32, u32, i32)>,
    }

    impl Host for World {
        fn read(&mut self, op: ScenarioRead, sim_world: &mut crate::World) -> i64 {
            self.class_query(op, sim_world)
        }
        fn class_query(&mut self, op: ScenarioRead, _: &crate::World) -> i64 {
            let c = |a: i32| self.classes.get(a as usize).copied().unwrap_or((false, false, 0, 0, 0, 0, 0));
            match op {
                ScenarioRead::ClassCount => self.classes.len() as i64,
                ScenarioRead::ClassExists(a) => c(a).0 as i64,
                ScenarioRead::ClassSelectable(a) => c(a).1 as i64,
                ScenarioRead::ClassCategory(a) => c(a).2 as i64,
                ScenarioRead::ClassEpoch(a) => c(a).3 as i64,
                ScenarioRead::ClassFamily(a) => c(a).4 as i64,
                ScenarioRead::ClassAiKind(a) => c(a).5 as i64,
                ScenarioRead::ClassType(a) => c(a).6 as i64,
                ScenarioRead::CategoryInSet(a, b) => (a == 7 && b == 0x79) as i64,
                ScenarioRead::UnitSetCount => 1,
                ScenarioRead::UnitSetHas(a, b) => {
                    if a == 0 {
                        (b == 3 || b == 5) as i64
                    } else {
                        -1
                    }
                }
                _ => panic!("unexpected read {op:?}"),
            }
        }
    }

    fn world() -> World {
        World {
            classes: vec![
                (true, true, 1, 0, 2, 3, 0),   // 0
                (true, false, 1, 4, 2, 3, 1),  // 1: not selectable
                (true, true, 9, 0, 2, 3, 2),   // 2: a projectile
                (true, true, 7, 0, 2, 3, 3),   // 3: its category in set 0x79
                (false, false, 0, 0, 0, 0, 4), // 4: none
                (true, true, 1, 5, 6, 8, 5),   // 5
            ],
        }
    }

    fn f(class: u16, family: u32, parent: u32) -> EeScenarioObjectFilter {
        EeScenarioObjectFilter { class: (class != 0).then(|| ClassId::new(class)), family, parent }
    }

    #[test]
    fn accepts_class_takes_the_class_or_the_selectable_then_the_family() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        assert!(accepts_class(&mut w, &f(0, 0, 0), ClassId::new(0), sim_world));
        assert!(!accepts_class(&mut w, &f(0, 0, 0), ClassId::new(1), sim_world));
        assert!(accepts_class(&mut w, &f(1, 0, 0), ClassId::new(1), sim_world));
        assert!(!accepts_class(&mut w, &f(0, 0, 0), ClassId::new(2), sim_world));
        assert!(!accepts_class(&mut w, &f(0, 0, 0), ClassId::new(3), sim_world));
        // epoch 5 + 1, family 6 + 0x10, AI kind 8 + 0x4c, set 0 (classes 3 and 5)
        assert!(
            accepts_class(&mut w, &f(0, 6, 0), ClassId::new(5), sim_world)
                && !accepts_class(&mut w, &f(0, 5, 0), ClassId::new(5), sim_world)
        );
        assert!(
            accepts_class(&mut w, &f(0, 0x16, 0), ClassId::new(5), sim_world)
                && !accepts_class(&mut w, &f(0, 0x17, 0), ClassId::new(5), sim_world)
        );
        assert!(
            accepts_class(&mut w, &f(0, 0x54, 0), ClassId::new(5), sim_world)
                && !accepts_class(&mut w, &f(0, 0x55, 0), ClassId::new(5), sim_world)
        );
        assert!(
            accepts_class(&mut w, &f(0, 0x75, 0), ClassId::new(5), sim_world)
                && !accepts_class(&mut w, &f(0, 0x75, 0), ClassId::new(0), sim_world)
        );
        // past the sets: the class test stands
        assert!(accepts_class(&mut w, &f(0, 0x77, 0), ClassId::new(0), sim_world));
        // a class the object names but the table lacks: accepted without the family tests
        assert!(accepts_class(&mut w, &f(4, 6, 0), ClassId::new(4), sim_world));
    }

    #[test]
    fn pick_draws_once_from_matching_classes_in_table_order() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        use crate::scenario::world_views::ScenarioContext;
        let empty = ScenarioContext::default();
        assert_eq!(
            empty.choose_class(ClassPick::filtered(&mut w, f(9, 0, 0), sim_world), sim_world),
            Some(ClassId::new(9))
        );
        assert_eq!(empty.choose_class(ClassPick::filtered(&mut w, f(0, 0x30, 0), sim_world), sim_world), None);
        let shared = sim_world.shared.clone();
        let scene = ScenarioContext { shared: Some(&shared), ..empty };
        let mut reference = ee_base::random::RandomStream::default();
        for (family, choices) in [(0, vec![0, 1, 3, 5]), (0x75, vec![3, 5]), (6, vec![5])] {
            let pick = ClassPick::filtered(&mut w, f(0, family, 0), sim_world);
            let choices: Vec<ClassId> = choices.into_iter().map(ClassId::new).collect();
            let expected = choices[reference.generate_int(0, choices.len() as i32 - 1) as usize];
            assert_eq!(pick, ClassPick::Draw(choices));
            assert_eq!(scene.choose_class(pick, sim_world), Some(expected));
            assert_eq!(scene.seed(sim_world), reference.seed());
        }
    }
}
