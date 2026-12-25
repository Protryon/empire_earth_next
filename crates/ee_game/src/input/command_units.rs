//! Right-drag map commands in the game view and editor.

use ee_sim::unit_ids::EEUnitCategory;

pub(crate) mod gesture;

/// The drag that sets a facing, as a fraction of the window's width.
const DRAG_FRACTION: f32 = 0.02;

/// The unit categories that take a facing (naval, land, citizens, helicopters, submarines, priests, heroes,
/// transports, spaceships, naval buildings).
pub(crate) const FACING_CATEGORIES: [EEUnitCategory; 18] = [
    EEUnitCategory::kUnitCategoryNaval,
    EEUnitCategory::kUnitCategoryLand,
    EEUnitCategory::kUnitCategoryLandCitizen,
    EEUnitCategory::kUnitCategoryHelicopter,
    EEUnitCategory::kUnitCategorySubmergedNaval,
    EEUnitCategory::kUnitCategoryLandPriest,
    EEUnitCategory::kUnitCategoryNavalPriest,
    EEUnitCategory::kUnitCategoryNavalCitizen,
    EEUnitCategory::kUnitCategoryLand8,
    EEUnitCategory::kUnitCategoryLand15,
    EEUnitCategory::kUnitCategoryLandMilitaryHero,
    EEUnitCategory::kUnitCategoryLandTransport,
    EEUnitCategory::kUnitCategoryHelicopterTransport,
    EEUnitCategory::kUnitCategoryNavalTransport,
    EEUnitCategory::kUnitCategorySpaceTransport,
    EEUnitCategory::kUnitCategorySpaceship,
    EEUnitCategory::kUnitCategoryHelicopterPriest,
    EEUnitCategory::kUnitCategoryNavalBuilding,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_citizen_takes_a_facing_a_building_not() {
        assert!(FACING_CATEGORIES.contains(&EEUnitCategory::kUnitCategoryLandCitizen));
        assert!(!FACING_CATEGORIES.contains(&EEUnitCategory::kUnitCategoryBuilding));
    }
}
