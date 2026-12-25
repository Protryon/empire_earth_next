//! Unit-class properties resolved from the live category and kind flags.
use crate::ids::{ClassId, UnitClassHandle};
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::kinds::*;
use ee_data::known;

/// Ordinary clicks ignore ambient objects. Group selection may include a path point.
pub fn pickable(category: EEUnitCategory, unit_type: ClassId, flare: bool) -> bool {
    let kinds = class_kinds_of(category);
    !kinds.is(ClassKinds::AMBIENT) && (!kinds.is(ClassKinds::BUILDING) || (!flare && unit_type != known::unit::VOLCANO))
}

pub fn selectable(category: EEUnitCategory, unit_type: ClassId, flare: bool) -> bool {
    if class_kinds_of(category).is(ClassKinds::AMBIENT) {
        unit_type == known::unit::PATHPOINT
    } else {
        pickable(category, unit_type, flare)
    }
}

pub(crate) fn unload_message(category: EEUnitCategory) -> i32 {
    let kinds = class_kinds_of(category);
    if kinds.is(ClassKinds::FORTRESS) {
        0x7c39
    } else if kinds.is(ClassKinds::TRANSPORT) {
        0x7c38
    } else {
        0
    }
}

pub fn is_building(category: EEUnitCategory) -> bool {
    class_kinds_of(category).is(ClassKinds::BUILDING)
}

pub fn flies_over(category: EEUnitCategory, domains: Domains) -> bool {
    let k = class_kinds_of(category);
    k.is(ClassKinds::HELICOPTER_PRIEST | ClassKinds::HELICOPTER)
        || (k.is(ClassKinds::TRANSPORT) && domains.has(Domains::AIR))
}

pub fn class_flies_over(class: impl Into<Option<UnitClassHandle>>, world: &crate::World) -> bool {
    crate::world::ClassView::from_world_handle(world, class).is_some_and(|c| flies_over(c.category(), c.domains()))
}

/// Aircraft require air traffic control and exclude building classes.
pub fn is_aircraft(c: &crate::world::UnitClass) -> bool {
    use crate::unit_ids::EEUnitCategory::{kUnitCategoryNavalBuilding, kUnitCategorySpaceBuilding};
    let category = c.fields.category;
    c.fields.air_traffic_type != 0
        && category != kUnitCategoryNavalBuilding
        && category != kUnitCategorySpaceBuilding
        && !is_land_building(category)
}

pub fn class_is_land_building(class: Option<UnitClassHandle>, world: &crate::World) -> bool {
    crate::world::ClassView::from_world_handle(world, class).is_some_and(|c| is_land_building(c.category()))
}

/// Fortresses override the naval and space exclusions before the base building test.
pub fn is_land_building(category: EEUnitCategory) -> bool {
    let k = class_kinds_of(category);
    k.is(ClassKinds::FORTRESS)
        || (!k.is(ClassKinds::NAVAL_BUILDING | ClassKinds::SPACE_BUILDING) && k.is(ClassKinds::BUILDING))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_points_are_group_selectable_and_volcanoes_cannot_be_picked() {
        assert!(!pickable(EEUnitCategory::kUnitCategoryAmbient, ClassId::new(0xdf), false));
        assert!(selectable(EEUnitCategory::kUnitCategoryAmbient, ClassId::new(0xdf), false));
        assert!(!selectable(EEUnitCategory::kUnitCategoryAmbient, ClassId::new(0xde), false));
        for query in [pickable, selectable] {
            assert!(!query(EEUnitCategory::kUnitCategoryBuilding, ClassId::new(0x16e), false));
            assert!(!query(EEUnitCategory::kUnitCategoryBuilding, ClassId::new(1), true));
            assert!(query(EEUnitCategory::kUnitCategoryBuilding, ClassId::new(1), false));
            assert!(query(EEUnitCategory::kUnitCategoryLand, ClassId::new(1), true));
        }
    }
    #[test]
    fn flags_match_all_dispatch_categories() {
        for number in 0..35 {
            let category = EEUnitCategory::from_id(number).unwrap();
            let kinds = class_kinds_of(category);
            assert_eq!(is_land_building(category), matches!(number, 2 | 19 | 24 | 25 | 29 | 30));
            assert_eq!(is_building(category), matches!(number, 2 | 19 | 21 | 24 | 25 | 30 | 32));
            assert_eq!(
                crate::units::cls_condition::can_attack_move(kinds),
                matches!(number, 3 | 4 | 5 | 7 | 8 | 10 | 13 | 14 | 15 | 17 | 23 | 26 | 27 | 31 | 34)
            );
            for domains in [0, 1, 2, 3, 255].map(Domains::from_bits) {
                let expected =
                    matches!(number, 7 | 26) || (domains.has(Domains::AIR) && matches!(number, 16 | 17 | 18 | 29 | 33));
                assert_eq!(flies_over(category, domains), expected);
            }
        }
    }
}
