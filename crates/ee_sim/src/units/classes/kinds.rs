//! The classes a unit class and a unit object are: their own and their bases, as data.
//!
//! - A unit class's follow from its category: the class is built from the record's category alone, and only the
//!   constructor writes `category`.
//! - A unit object's follow from `object_kind`. `complex_unit` does not tell: `Init` sets it, a reset clears it, and a
//!   load builds orphans of either class.

use crate::unit_ids::EEUnitCategory;

/// The unit classes (`EEUC*`) a class is: its own and its bases.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClassKinds(u64);

impl ClassKinds {
    /// No class.
    pub const NONE: Self = Self(0);
    pub const AMBIENT: Self = Self(0x1);
    pub const RESOURCE: Self = Self(0x2);
    pub const BUILDING: Self = Self(0x4);
    pub const LANDABLE: Self = Self(0x8);
    pub const AIRPLANE: Self = Self(0x10);
    pub const NAVAL: Self = Self(0x20);
    pub const LAND: Self = Self(0x40);
    pub const BASIC_CITIZEN: Self = Self(0x80);
    pub const LAND_CITIZEN: Self = Self(0x100);
    pub const NAVAL_CITIZEN: Self = Self(0x200);
    pub const HELICOPTER: Self = Self(0x400);
    pub const PROJECTILE: Self = Self(0x800);
    pub const BOMB: Self = Self(0x1000);
    pub const MISSILE: Self = Self(0x2000);
    pub const TORPEDO: Self = Self(0x4000);
    pub const BASIC_PRIEST: Self = Self(0x8000);
    pub const LAND_PRIEST: Self = Self(0x10000);
    pub const NAVAL_PRIEST: Self = Self(0x20000);
    pub const HELICOPTER_PRIEST: Self = Self(0x40000);
    pub const NAVAL_BUILDING: Self = Self(0x80000);
    pub const MINING_BUILDING: Self = Self(0x100000);
    pub const GATE: Self = Self(0x200000);
    pub const BUILDING_PRIEST: Self = Self(0x400000);
    pub const SPACE_BUILDING: Self = Self(0x800000);
    pub const SUBMERGED_NAVAL: Self = Self(0x1000000);
    pub const SEA_ANIMAL: Self = Self(0x2000000);
    pub const AIR_ANIMAL: Self = Self(0x4000000);
    pub const TRANSPORT: Self = Self(0x8000000);
    pub const LAND_TRANSPORT: Self = Self(0x10000000);
    pub const HELICOPTER_TRANSPORT: Self = Self(0x20000000);
    pub const NAVAL_TRANSPORT: Self = Self(0x40000000);
    pub const SPACE_TRANSPORT: Self = Self(0x80000000);
    pub const FORTRESS: Self = Self(0x100000000);
    pub const LAND_MILITARY_HERO: Self = Self(0x200000000);
    pub const SPACESHIP: Self = Self(0x400000000);
    pub const PLANET_SPACESHIP: Self = Self(0x800000000);

    /// Both sets together. `|` is the same, but not for a constant.
    pub const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether the class is one of `any`.
    pub const fn is(self, any: Self) -> bool {
        self.0 & any.0 != 0
    }
}

impl core::ops::BitOr for ClassKinds {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        self.or(other)
    }
}

/// The unit classes the class of a category is (`EEUnitClassCategory`, `CreateUnitClasses`' switch).
pub const fn class_kinds_of(category: EEUnitCategory) -> ClassKinds {
    use ClassKinds as K;
    use EEUnitCategory::*;
    match category {
        kUnitCategoryAmbient => K::AMBIENT,
        kUnitCategoryResource => K::RESOURCE,
        kUnitCategoryBuilding | kUnitCategoryBuilding19 => K::BUILDING,
        kUnitCategoryAirplane => K::AIRPLANE.or(K::LANDABLE),
        kUnitCategoryNaval => K::NAVAL,
        kUnitCategoryLand | kUnitCategoryLand8 | kUnitCategoryLand15 => K::LAND,
        kUnitCategoryLandCitizen => K::LAND_CITIZEN.or(K::BASIC_CITIZEN),
        kUnitCategoryHelicopter => K::HELICOPTER,
        kUnitCategoryProjectile => K::PROJECTILE,
        kUnitCategorySubmergedNaval => K::SUBMERGED_NAVAL,
        kUnitCategoryBomb => K::BOMB.or(K::PROJECTILE),
        kUnitCategoryMissile => K::MISSILE,
        kUnitCategoryLandPriest => K::LAND_PRIEST.or(K::BASIC_PRIEST),
        kUnitCategoryNavalPriest => K::NAVAL_PRIEST.or(K::BASIC_PRIEST),
        kUnitCategoryLandTransport => K::LAND_TRANSPORT.or(K::TRANSPORT),
        kUnitCategoryHelicopterTransport => K::HELICOPTER_TRANSPORT.or(K::TRANSPORT),
        kUnitCategoryNavalTransport => K::NAVAL_TRANSPORT.or(K::TRANSPORT),
        kUnitCategoryTorpedo => K::TORPEDO.or(K::MISSILE),
        kUnitCategoryNavalBuilding => K::NAVAL_BUILDING.or(K::BUILDING),
        kUnitCategoryNavalCitizen => K::NAVAL_CITIZEN.or(K::BASIC_CITIZEN),
        kUnitCategoryLandMilitaryHero => K::LAND_MILITARY_HERO.or(K::LAND),
        kUnitCategoryMiningBuilding => K::MINING_BUILDING.or(K::BUILDING),
        kUnitCategoryGate => K::GATE.or(K::BUILDING),
        kUnitCategoryHelicopterPriest => K::HELICOPTER_PRIEST.or(K::BASIC_PRIEST),
        kUnitCategorySeaAnimal => K::SEA_ANIMAL.or(K::SUBMERGED_NAVAL),
        kUnitCategoryAirAnimal => K::AIR_ANIMAL.or(K::AIRPLANE).or(K::LANDABLE),
        kUnitCategoryFortress => K::FORTRESS.or(K::LAND_TRANSPORT).or(K::TRANSPORT),
        kUnitCategoryBuildingPriest => K::BUILDING_PRIEST.or(K::BUILDING),
        kUnitCategorySpaceship => K::SPACESHIP,
        kUnitCategorySpaceBuilding => K::SPACE_BUILDING.or(K::BUILDING),
        kUnitCategorySpaceTransport => K::SPACE_TRANSPORT.or(K::TRANSPORT),
        kUnitCategoryPlanetSpaceship => K::PLANET_SPACESHIP.or(K::LANDABLE),
    }
}

/// The class of a unit object. An `RtsUnit` alone exists only while its base part is built or taken apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObjectKind {
    #[default]
    RtsUnit = 0,
    /// An `EEUnit`.
    Unit = 1,
    /// An `EEComplexUnit`, which is an `EEUnit` too.
    ComplexUnit = 2,
}

impl ObjectKind {
    /// An `EEUnit`, complex or not.
    pub const fn is_unit(self) -> bool {
        !matches!(self, Self::RtsUnit)
    }

    pub const fn is_complex(self) -> bool {
        matches!(self, Self::ComplexUnit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_object_kinds_keep_their_numbers_and_their_bases() {
        // The dumps write the number.
        let all = [ObjectKind::RtsUnit, ObjectKind::Unit, ObjectKind::ComplexUnit];
        assert_eq!(all.map(|kind| kind as u8), [0, 1, 2]);
        assert_eq!(all.map(ObjectKind::is_unit), [false, true, true]);
        assert_eq!(all.map(ObjectKind::is_complex), [false, false, true]);
        assert_eq!(ObjectKind::default(), ObjectKind::RtsUnit);
    }

    #[test]
    fn every_category_is_its_class_and_its_bases() {
        use EEUnitCategory as C;
        assert_eq!(class_kinds_of(C::kUnitCategoryGate), ClassKinds::GATE | ClassKinds::BUILDING);
        assert_eq!(
            class_kinds_of(C::kUnitCategoryFortress),
            ClassKinds::FORTRESS | ClassKinds::LAND_TRANSPORT | ClassKinds::TRANSPORT
        );
        assert_eq!(
            class_kinds_of(C::kUnitCategoryAirAnimal),
            ClassKinds::AIR_ANIMAL | ClassKinds::AIRPLANE | ClassKinds::LANDABLE
        );
        // the three categories no record has still build their classes (CreateUnitClasses' cases)
        assert_eq!(class_kinds_of(C::from_id(8).unwrap()), ClassKinds::LAND);
        assert_eq!(class_kinds_of(C::from_id(0xf).unwrap()), ClassKinds::LAND);
        assert_eq!(class_kinds_of(C::kUnitCategoryBuilding19), ClassKinds::BUILDING);
        // the 35 categories, each a distinct class except the land and building twins
        let all: Vec<C> = (0..256).filter_map(C::from_id).collect();
        assert_eq!(all.len(), 35);
        let distinct: std::collections::BTreeSet<ClassKinds> = all.iter().map(|&c| class_kinds_of(c)).collect();
        assert_eq!(distinct.len(), 35 - 3);
        assert!(all.iter().all(|&c| class_kinds_of(c) != ClassKinds::NONE));
        // the transports: helicopter, land, naval, space, and the fortress through the land transport
        let transports = all.iter().filter(|&&c| class_kinds_of(c).is(ClassKinds::TRANSPORT)).count();
        assert_eq!(transports, 5);
        let buildings = all.iter().filter(|&&c| class_kinds_of(c).is(ClassKinds::BUILDING)).count();
        assert_eq!(buildings, 7); // 2, 0x13, naval, mining, gate, priest, space
    }
}
