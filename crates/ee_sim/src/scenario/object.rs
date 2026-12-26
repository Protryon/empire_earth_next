//! Check a scenario object's class filter and collect creation candidates
//! while borrowing the same catalog that supplied the unit or scenario.

use crate::app::unit_sets;
use crate::ids::{ClassId, FamilyId, UnitSetHandle};
use crate::unit_ids::{AiKind, EEUnitCategory};
use crate::world::unit_class_fields::EeUnitsUnitClassFields as Class;

/// The rubble_debris row of dbunitset.csv. The original tests the
/// category number as a unit type when consulting this set.
const EXCLUDED_SET: usize = 0x79;

/// The object's filter (`EESMObject`'s plain members).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioObjectFilter {
    /// The one unit type the object takes; none for any that a scenario may choose.
    pub class: Option<ClassId>,
    pub family: u32,
    pub parent: u32,
}

/// The family field selects several different columns. A missing set
/// preserves a direct class match but gives no candidates for a draw.
enum FamilyFilter {
    Any,
    Epoch(i32),
    Family(FamilyId),
    Ai(AiKind),
    Set(Option<UnitSetHandle>),
}

impl FamilyFilter {
    fn read(world: &crate::World, raw: u32) -> Self {
        match raw {
            0 => Self::Any,
            1..=0xf => Self::Epoch((raw - 1) as i32),
            0x10..=0x4b => Self::Family(FamilyId::new((raw - 0x10) as i32)),
            0x4c..=0x74 => Self::Ai(AiKind::new((raw - 0x4c) as i32)),
            _ => Self::Set(unit_sets::set_handle_in(world, (raw - 0x75) as usize)),
        }
    }

    fn matches(&self, world: &crate::World, row: &Class, member: ClassId) -> Option<bool> {
        Some(match *self {
            Self::Any => true,
            Self::Epoch(epoch) => row.epoch == epoch,
            Self::Family(family) => row.family == family,
            Self::Ai(kind) => row.ai_kind == kind,
            Self::Set(None) => return None,
            Self::Set(handle) => unit_sets::contains_handle_in(world, handle, member),
        })
    }
}

/// A category no scenario object takes.
fn is_shot(category: EEUnitCategory) -> bool {
    use EEUnitCategory::*;
    matches!(category, kUnitCategoryProjectile | kUnitCategoryBomb | kUnitCategoryMissile | kUnitCategoryTorpedo)
}

/// AcceptsClass tests set membership with the requested slot. A named
/// class can outlive its table entry and then skips the family checks.
pub(super) fn accepts_class(world: &crate::World, filter: &EeScenarioObjectFilter, class: ClassId) -> bool {
    if filter.class.is_some_and(|wanted| wanted != class) {
        return false;
    }
    let Some(row) = world.unit_classes().get(class).map(|class| &class.fields) else {
        return filter.class.is_some();
    };
    if (filter.class.is_none() && !row.is_scenario_selectable)
        || is_shot(row.category)
        || ClassId::from_record(row.category as i32)
            .is_some_and(|category| unit_sets::contains_in(world, EXCLUDED_SET, category))
    {
        return false;
    }
    FamilyFilter::read(world, filter.family).matches(world, row, class).unwrap_or(true)
}

/// Keep the draw outside the arena borrow. Only a nonempty family choice
/// consumes a sample, even when it contains just one class.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ClassPick {
    Fixed(Option<ClassId>),
    Draw(Vec<ClassId>),
}

impl ClassPick {
    pub(super) fn filtered(world: &crate::World, filter: EeScenarioObjectFilter) -> Self {
        if filter.class.is_some() {
            return Self::Fixed(filter.class);
        }
        let classes = eligible_classes(world, filter.family);
        if classes.is_empty() {
            Self::Fixed(None)
        } else {
            Self::Draw(classes)
        }
    }
}

/// PickUnitType uses each row's declared type for set membership and
/// the draw. Keep duplicates in table order to preserve the weighting.
pub(super) fn eligible_classes(world: &crate::World, family: u32) -> Vec<ClassId> {
    let filter = FamilyFilter::read(world, family);
    world
        .unit_classes()
        .iter()
        .filter_map(|(_, class)| {
            let row = &class.fields;
            (!is_shot(row.category) && filter.matches(world, row, row.unit_type) == Some(true)).then_some(row.unit_type)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> crate::World {
        let mut world = crate::World::new();
        for (slot, selectable, category, epoch, family, ai) in [
            (0, true, 1, 0, 2, 3),
            (1, false, 1, 4, 2, 3),
            (2, true, 9, 0, 2, 3),
            (3, true, 7, 0, 2, 3),
            (5, true, 1, 5, 6, 8),
        ] {
            let id = ClassId::new(slot);
            let mut class = crate::world::UnitClass::new();
            class.fields.unit_type = id;
            class.fields.is_scenario_selectable = selectable;
            class.fields.category = EEUnitCategory::from_id(category).unwrap();
            class.fields.epoch = epoch;
            class.fields.family = FamilyId::new(family);
            class.fields.ai_kind = AiKind::new(ai);
            world.unit_classes_mut().insert(id, class);
        }
        let mut sets: Vec<unit_sets::DbUnitSet> = (0..=EXCLUDED_SET).map(|_| Default::default()).collect();
        sets[0].id = 1;
        sets[0].unit_types[..2].copy_from_slice(&[3, 5]);
        sets[EXCLUDED_SET].id = EXCLUDED_SET as i32;
        sets[EXCLUDED_SET].unit_types[0] = 7;
        unit_sets::ReplaceSets(&sets).apply_in(&mut world);
        world
    }

    #[test]
    fn a_set_tests_the_requested_slot_or_the_declared_type_according_to_the_operation() {
        let mut w = world();
        let mut alias = crate::world::UnitClass::new();
        alias.fields.is_scenario_selectable = true;
        alias.fields.unit_type = ClassId::new(5);
        alias.fields.category = EEUnitCategory::kUnitCategoryLand;
        w.unit_classes_mut().insert(ClassId::new(6), alias);
        assert!(!accepts_class(&w, &f(0, 0x75, 0), ClassId::new(6)));
        assert_eq!(eligible_classes(&w, 0x75), [3, 5, 5].map(ClassId::new));
        for raw in [0x76, u32::MAX] {
            assert!(accepts_class(&w, &f(0, raw, 0), ClassId::new(6)));
            assert!(eligible_classes(&w, raw).is_empty());
        }
    }

    fn f(class: u16, family: u32, parent: u32) -> EeScenarioObjectFilter {
        EeScenarioObjectFilter { class: (class != 0).then(|| ClassId::new(class)), family, parent }
    }

    #[test]
    fn accepts_class_takes_the_class_or_the_selectable_then_the_family() {
        let w = world();
        assert!(accepts_class(&w, &f(0, 0, 0), ClassId::new(0)));
        assert!(!accepts_class(&w, &f(0, 0, 0), ClassId::new(1)));
        assert!(accepts_class(&w, &f(1, 0, 0), ClassId::new(1)));
        assert!(!accepts_class(&w, &f(0, 0, 0), ClassId::new(2)));
        assert!(!accepts_class(&w, &f(0, 0, 0), ClassId::new(3)));
        // epoch 5 + 1, family 6 + 0x10, AI kind 8 + 0x4c, set 0 (classes 3 and 5)
        assert!(accepts_class(&w, &f(0, 6, 0), ClassId::new(5)) && !accepts_class(&w, &f(0, 5, 0), ClassId::new(5)));
        assert!(
            accepts_class(&w, &f(0, 0x16, 0), ClassId::new(5)) && !accepts_class(&w, &f(0, 0x17, 0), ClassId::new(5))
        );
        assert!(
            accepts_class(&w, &f(0, 0x54, 0), ClassId::new(5)) && !accepts_class(&w, &f(0, 0x55, 0), ClassId::new(5))
        );
        assert!(
            accepts_class(&w, &f(0, 0x75, 0), ClassId::new(5)) && !accepts_class(&w, &f(0, 0x75, 0), ClassId::new(0))
        );
        // Empty set slot. The class test stands.
        assert!(accepts_class(&w, &f(0, 0x77, 0), ClassId::new(0)));
        // a class the object names but the table lacks: accepted without the family tests
        assert!(accepts_class(&w, &f(4, 6, 0), ClassId::new(4)));
    }

    #[test]
    fn pick_draws_once_from_matching_classes_in_table_order() {
        let mut w = world();
        use crate::scenario::world_views::ScenarioContext;
        let empty = ScenarioContext::default();
        assert_eq!(empty.choose_class(ClassPick::filtered(&w, f(9, 0, 0)), &mut w), Some(ClassId::new(9)));
        assert_eq!(empty.choose_class(ClassPick::filtered(&w, f(0, 0x30, 0)), &mut w), None);
        let shared = w.shared.clone();
        let scene = ScenarioContext { shared: Some(&shared), ..empty };
        let mut reference = ee_base::random::RandomStream::default();
        for (family, choices) in [(0, vec![0, 1, 3, 5]), (0x75, vec![3, 5]), (6, vec![5])] {
            let pick = ClassPick::filtered(&w, f(0, family, 0));
            let choices: Vec<ClassId> = choices.into_iter().map(ClassId::new).collect();
            let expected = choices[reference.generate_int(0, choices.len() as i32 - 1) as usize];
            assert_eq!(pick, ClassPick::Draw(choices));
            assert_eq!(scene.choose_class(pick, &mut w), Some(expected));
            assert_eq!(scene.seed(&w), reference.seed());
        }
    }
}
