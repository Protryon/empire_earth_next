//! The combat manager's military class tests (EECPCombatManager.cpp before; lane A, round 2): what the engine and the
//! next engine's view ask of a unit class. Pure over the class's category, type and speed, read through
//! `ee_sim::world`'s view.

use crate::ids::ClassId;
use crate::unit_ids::EEUnitCategory;
use ee_data::known;

/// The categories of a military class (`EEUnitCategory`): air, naval and land fighters, priests, transports, the
/// naval building, the hero, the animals that fight, the space units
const MILITARY: [EEUnitCategory; 21] = [
    EEUnitCategory::kUnitCategoryAirplane,
    EEUnitCategory::kUnitCategoryNaval,
    EEUnitCategory::kUnitCategoryLand,
    EEUnitCategory::kUnitCategoryHelicopter,
    EEUnitCategory::kUnitCategoryLand8,
    EEUnitCategory::kUnitCategorySubmergedNaval,
    EEUnitCategory::kUnitCategoryLandPriest,
    EEUnitCategory::kUnitCategoryNavalPriest,
    EEUnitCategory::kUnitCategoryLand15,
    EEUnitCategory::kUnitCategoryLandTransport,
    EEUnitCategory::kUnitCategoryHelicopterTransport,
    EEUnitCategory::kUnitCategoryNavalTransport,
    EEUnitCategory::kUnitCategoryNavalBuilding,
    EEUnitCategory::kUnitCategoryLandMilitaryHero,
    EEUnitCategory::kUnitCategoryHelicopterPriest,
    EEUnitCategory::kUnitCategorySeaAnimal,
    EEUnitCategory::kUnitCategoryAirAnimal,
    EEUnitCategory::kUnitCategorySpaceship,
    EEUnitCategory::kUnitCategorySpaceBuilding,
    EEUnitCategory::kUnitCategorySpaceTransport,
    EEUnitCategory::kUnitCategoryPlanetSpaceship,
];

/// `IsMilitaryType`: the class's category is a military one
pub fn military_category(category: EEUnitCategory) -> bool {
    MILITARY.contains(&category)
}

/// `IsMilitaryClass`: a mobile military class (not a citizen, a building, a projectile or a naval mine)
pub fn military_class(category: EEUnitCategory, unit_type: ClassId, max_velocity: f32, projectile: bool) -> bool {
    max_velocity > 0.0
        && category != EEUnitCategory::kUnitCategoryLandCitizen
        && category != EEUnitCategory::kUnitCategoryNavalCitizen
        && !projectile
        && military_category(category)
        && unit_type != known::unit::S10_NAVAL_MINE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories() {
        // the original's switch, case by case
        let yes =
            [3, 4, 5, 7, 8, 0xa, 0xd, 0xe, 0xf, 0x10, 0x11, 0x12, 0x15, 0x17, 0x1a, 0x1b, 0x1c, 0x1f, 0x20, 0x21, 0x22];
        for k in (0..64).filter_map(EEUnitCategory::from_id) {
            assert_eq!(military_category(k), yes.contains(&(k as u32)), "{k:?}");
        }
    }

    #[test]
    fn classes() {
        assert!(military_class(EEUnitCategory::kUnitCategoryLand, ClassId::new(0x10), 2.0, false));
        assert!(!military_class(EEUnitCategory::kUnitCategoryLand, ClassId::new(0x10), 0.0, false)); // does not move
        assert!(!military_class(EEUnitCategory::kUnitCategoryLand, ClassId::new(0x10), -1.0, false));
        assert!(!military_class(EEUnitCategory::kUnitCategoryLandCitizen, ClassId::new(0x20), 2.0, false)); // a citizen
        assert!(!military_class(EEUnitCategory::kUnitCategoryNavalCitizen, ClassId::new(0x21), 2.0, false)); // a fishing boat
        assert!(!military_class(EEUnitCategory::kUnitCategoryLand, ClassId::new(0x10), 2.0, true)); // a projectile class
        assert!(!military_class(EEUnitCategory::kUnitCategorySubmergedNaval, known::unit::S10_NAVAL_MINE, 2.0, false)); // the naval mine
        assert!(military_class(EEUnitCategory::kUnitCategorySubmergedNaval, ClassId::new(0x181), 2.0, false));
        assert!(!military_class(EEUnitCategory::kUnitCategoryBuilding, ClassId::new(0x23), 2.0, false)); // a building
        assert!(!military_class(EEUnitCategory::kUnitCategoryGate, ClassId::new(0x30), 2.0, false));
        // a gate
    }
}
