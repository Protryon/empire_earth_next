//! The categories of dbobjects' units: which sort of unit the game makes of a row, and what the rules and the roles
//! speak of.
//! Comments identify the evidence for each name.
#![allow(non_camel_case_types, clippy::enum_variant_names, clippy::upper_case_acronyms)]

use crate::generated::rules_gen::UNIT_CATEGORY_NAMES;
use crate::with_from_id;

with_from_id! {
/// Unit class categories (dbobjects record +0x120, EEUnitClass::mCategory): EEUnitClass::CreateUnitClasses 0x6358b1 builds one EEUC* subclass per category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EEUnitCategory {
    /// CreateUnitClasses 0x6358b1: category 0 -> new EEUCAmbient (RTTI); setrilo UnitClassCode
    #[default]
    kUnitCategoryAmbient = 0,
    /// CreateUnitClasses 0x6358b1: category 1 -> new EEUCResource (RTTI); setrilo UnitClassCode
    kUnitCategoryResource = 1,
    /// CreateUnitClasses 0x6358b1: category 2 -> new EEUCBuilding (RTTI); setrilo UnitClassCode
    kUnitCategoryBuilding = 2,
    /// CreateUnitClasses 0x6358b1: category 3 -> new EEUCAirplane (RTTI); setrilo UnitClassCode
    kUnitCategoryAirplane = 3,
    /// CreateUnitClasses 0x6358b1: category 4 -> new EEUCNaval (RTTI); setrilo UnitClassCode
    kUnitCategoryNaval = 4,
    /// CreateUnitClasses 0x6358b1: category 5 -> new EEUCLand (RTTI); setrilo UnitClassCode
    kUnitCategoryLand = 5,
    /// CreateUnitClasses 0x6358b1: category 6 -> new EEUCLandCitizen (RTTI); setrilo UnitClassCode
    kUnitCategoryLandCitizen = 6,
    /// CreateUnitClasses 0x6358b1: category 7 -> new EEUCHelicopter (RTTI); setrilo UnitClassCode
    kUnitCategoryHelicopter = 7,
    /// setrilo unit_class.h UnitClassCode kLand8; CreateUnitClasses 0x6358b1 builds EEUCLand for it; no dbobjects record has it
    kUnitCategoryLand8 = 8,
    /// CreateUnitClasses 0x6358b1: category 9 -> new EEUCProjectile (RTTI); setrilo UnitClassCode
    kUnitCategoryProjectile = 9,
    /// CreateUnitClasses 0x6358b1: category 10 -> new EEUCSubmergedNaval (RTTI); setrilo UnitClassCode
    kUnitCategorySubmergedNaval = 0xa,
    /// CreateUnitClasses 0x6358b1: category 11 -> new EEUCBomb (RTTI); setrilo UnitClassCode
    kUnitCategoryBomb = 0xb,
    /// CreateUnitClasses 0x6358b1: category 12 -> new EEUCMissile (RTTI); setrilo UnitClassCode
    kUnitCategoryMissile = 0xc,
    /// CreateUnitClasses 0x6358b1: category 13 -> new EEUCLandPriest (RTTI); setrilo UnitClassCode
    kUnitCategoryLandPriest = 0xd,
    /// CreateUnitClasses 0x6358b1: category 14 -> new EEUCNavalPriest (RTTI); setrilo UnitClassCode
    kUnitCategoryNavalPriest = 0xe,
    /// setrilo unit_class.h UnitClassCode kLand15; CreateUnitClasses 0x6358b1 builds EEUCLand for it; no dbobjects record has it
    kUnitCategoryLand15 = 0xf,
    /// CreateUnitClasses 0x6358b1: category 16 -> new EEUCLandTransport (RTTI); setrilo UnitClassCode
    kUnitCategoryLandTransport = 0x10,
    /// CreateUnitClasses 0x6358b1: category 17 -> new EEUCHelicopterTransport (RTTI); setrilo UnitClassCode
    kUnitCategoryHelicopterTransport = 0x11,
    /// CreateUnitClasses 0x6358b1: category 18 -> new EEUCNavalTransport (RTTI); setrilo UnitClassCode
    kUnitCategoryNavalTransport = 0x12,
    /// setrilo unit_class.h UnitClassCode kBuilding19; CreateUnitClasses 0x6358b1 builds EEUCBuilding for it; no dbobjects record has it
    kUnitCategoryBuilding19 = 0x13,
    /// CreateUnitClasses 0x6358b1: category 20 -> new EEUCTorpedo (RTTI); setrilo UnitClassCode
    kUnitCategoryTorpedo = 0x14,
    /// CreateUnitClasses 0x6358b1: category 21 -> new EEUCNavalBuilding (RTTI); setrilo UnitClassCode
    kUnitCategoryNavalBuilding = 0x15,
    /// CreateUnitClasses 0x6358b1: category 22 -> new EEUCNavalCitizen (RTTI); setrilo UnitClassCode
    kUnitCategoryNavalCitizen = 0x16,
    /// CreateUnitClasses 0x6358b1: category 23 -> new EEUCLandMilitaryHero (RTTI); setrilo UnitClassCode
    kUnitCategoryLandMilitaryHero = 0x17,
    /// CreateUnitClasses 0x6358b1: category 24 -> new EEUCMiningBuilding (RTTI); setrilo UnitClassCode
    kUnitCategoryMiningBuilding = 0x18,
    /// CreateUnitClasses 0x6358b1: category 25 -> new EEUCGate (RTTI); setrilo UnitClassCode
    kUnitCategoryGate = 0x19,
    /// CreateUnitClasses 0x6358b1: category 26 -> new EEUCHelicopterPriest (RTTI); setrilo UnitClassCode
    kUnitCategoryHelicopterPriest = 0x1a,
    /// CreateUnitClasses 0x6358b1: category 27 -> new EEUCSeaAnimal (RTTI); setrilo UnitClassCode
    kUnitCategorySeaAnimal = 0x1b,
    /// CreateUnitClasses 0x6358b1: category 28 -> new EEUCAirAnimal (RTTI); setrilo UnitClassCode
    kUnitCategoryAirAnimal = 0x1c,
    /// CreateUnitClasses 0x6358b1: category 29 -> new EEUCFortress (RTTI); setrilo UnitClassCode
    kUnitCategoryFortress = 0x1d,
    /// CreateUnitClasses 0x6358b1: category 30 -> new EEUCBuildingPriest (RTTI); setrilo UnitClassCode
    kUnitCategoryBuildingPriest = 0x1e,
    /// CreateUnitClasses 0x6358b1: category 31 -> new EEUCSpaceship (RTTI); setrilo UnitClassCode
    kUnitCategorySpaceship = 0x1f,
    /// CreateUnitClasses 0x6358b1: category 32 -> new EEUCSpaceBuilding (RTTI); setrilo UnitClassCode
    kUnitCategorySpaceBuilding = 0x20,
    /// CreateUnitClasses 0x6358b1: category 33 -> new EEUCSpaceTransport (RTTI); setrilo UnitClassCode
    kUnitCategorySpaceTransport = 0x21,
    /// CreateUnitClasses 0x6358b1: category 34 -> new EEUCPlanetSpaceship (RTTI); setrilo UnitClassCode
    kUnitCategoryPlanetSpaceship = 0x22,
}
}

impl EEUnitCategory {
    /// The category that the rules documents call so.
    pub(crate) fn named(name: &[u8]) -> Option<Self> {
        let number = UNIT_CATEGORY_NAMES.iter().position(|known| known.as_bytes() == name)?;
        Self::from_id(number as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tables, the saves and the captures hold them.
    #[test]
    fn every_number_of_a_category_has_its_name_in_the_rules() {
        for (number, name) in UNIT_CATEGORY_NAMES.iter().enumerate() {
            let category = EEUnitCategory::from_id(number as u32).unwrap();
            assert_eq!((category as usize, EEUnitCategory::named(name.as_bytes())), (number, Some(category)));
        }
        assert_eq!(EEUnitCategory::from_id(UNIT_CATEGORY_NAMES.len() as u32), None);
        assert_eq!(EEUnitCategory::named(b"nope"), None);
        assert_eq!(EEUnitCategory::named(b"land_citizen"), Some(EEUnitCategory::kUnitCategoryLandCitizen));
    }
}
