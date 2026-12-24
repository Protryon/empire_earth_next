//! The classes a unit class and a unit object are: their own and their bases, as data.
//!
//! - A unit class's follow from its category: the class is built from the record's category alone, and only the
//!   constructor writes `mCategory`.
//! - A unit object's follow from `mObjectKind`. `mComplexUnit` does not tell: `Init` sets it, a reset clears it, and a
//!   load builds orphans of either class.

/// The unit classes (`EEUC*`) a class is: its own and its bases.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClassKinds(u64);

impl ClassKinds {
    /// No class: a category nothing is built for.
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

/// The unit classes the class of a category is (`EEUnitClassCategory`, `CreateUnitClasses`' switch); none for a
/// category it builds no class for.
pub const fn class_kinds_of(category: u32) -> ClassKinds {
    use ClassKinds as K;
    match category {
        0 => K::AMBIENT,
        1 => K::RESOURCE,
        2 | 0x13 => K::BUILDING,
        3 => K::AIRPLANE.or(K::LANDABLE),
        4 => K::NAVAL,
        5 | 8 | 0xf => K::LAND,
        6 => K::LAND_CITIZEN.or(K::BASIC_CITIZEN),
        7 => K::HELICOPTER,
        9 => K::PROJECTILE,
        0xa => K::SUBMERGED_NAVAL,
        0xb => K::BOMB.or(K::PROJECTILE),
        0xc => K::MISSILE,
        0xd => K::LAND_PRIEST.or(K::BASIC_PRIEST),
        0xe => K::NAVAL_PRIEST.or(K::BASIC_PRIEST),
        0x10 => K::LAND_TRANSPORT.or(K::TRANSPORT),
        0x11 => K::HELICOPTER_TRANSPORT.or(K::TRANSPORT),
        0x12 => K::NAVAL_TRANSPORT.or(K::TRANSPORT),
        0x14 => K::TORPEDO.or(K::MISSILE),
        0x15 => K::NAVAL_BUILDING.or(K::BUILDING),
        0x16 => K::NAVAL_CITIZEN.or(K::BASIC_CITIZEN),
        0x17 => K::LAND_MILITARY_HERO.or(K::LAND),
        0x18 => K::MINING_BUILDING.or(K::BUILDING),
        0x19 => K::GATE.or(K::BUILDING),
        0x1a => K::HELICOPTER_PRIEST.or(K::BASIC_PRIEST),
        0x1b => K::SEA_ANIMAL.or(K::SUBMERGED_NAVAL),
        0x1c => K::AIR_ANIMAL.or(K::AIRPLANE).or(K::LANDABLE),
        0x1d => K::FORTRESS.or(K::LAND_TRANSPORT).or(K::TRANSPORT),
        0x1e => K::BUILDING_PRIEST.or(K::BUILDING),
        0x1f => K::SPACESHIP,
        0x20 => K::SPACE_BUILDING.or(K::BUILDING),
        0x21 => K::SPACE_TRANSPORT.or(K::TRANSPORT),
        0x22 => K::PLANET_SPACESHIP.or(K::LANDABLE),
        _ => K::NONE,
    }
}

/// The unit object classes (`EEUnit`, `EEComplexUnit`).
pub const EE_OBJECT_KIND_UNIT: u32 = 0x1;
pub const EE_OBJECT_KIND_COMPLEX_UNIT: u32 = 0x2;

/// `RTSUnit::mObjectKind`'s values: an `RTSUnit` alone (only while its base part is built or destroyed), an
/// `EEUnit`, an `EEComplexUnit`.
pub const EE_OBJECT_RTS_UNIT: u8 = 0;
pub const EE_OBJECT_UNIT: u8 = 1;
pub const EE_OBJECT_COMPLEX_UNIT: u8 = 2;

/// The unit object classes of an `RTSUnit::mObjectKind` value; 0 for a value no constructor sets.
pub const fn object_kinds_of(kind: u8) -> u32 {
    match kind {
        EE_OBJECT_UNIT => EE_OBJECT_KIND_UNIT,
        EE_OBJECT_COMPLEX_UNIT => EE_OBJECT_KIND_COMPLEX_UNIT | EE_OBJECT_KIND_UNIT,
        _ => 0,
    }
}

const fn object_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = object_kinds_of(i as u8);
        i += 1;
    }
    t
}

/// The unit object classes by `RTSUnit::mObjectKind`, read by `EEUnitCast<T>` (ee/EEUnitKind.h).
pub static EE_UNIT_OBJECT_KINDS: [u32; 256] = object_table();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_object_kind_is_its_class_and_its_bases() {
        // an EEComplexUnit is an EEUnit; an EEUnit is not complex; an RTSUnit alone is neither
        assert_eq!(
            EE_UNIT_OBJECT_KINDS[EE_OBJECT_COMPLEX_UNIT as usize],
            EE_OBJECT_KIND_COMPLEX_UNIT | EE_OBJECT_KIND_UNIT
        );
        assert_eq!(EE_UNIT_OBJECT_KINDS[EE_OBJECT_UNIT as usize], EE_OBJECT_KIND_UNIT);
        assert_eq!(EE_UNIT_OBJECT_KINDS[EE_OBJECT_RTS_UNIT as usize], 0);
        for (k, kinds) in EE_UNIT_OBJECT_KINDS.iter().enumerate().skip(3) {
            assert_eq!(*kinds, 0, "{k}");
        }
        // the dynamic_cast<EEComplexUnit*> answers: only the complex objects
        let complex: Vec<u8> =
            (0..=255u8).filter(|&k| EE_UNIT_OBJECT_KINDS[k as usize] & EE_OBJECT_KIND_COMPLEX_UNIT != 0).collect();
        assert_eq!(complex, [EE_OBJECT_COMPLEX_UNIT]);
    }

    #[test]
    fn every_category_is_its_class_and_its_bases() {
        assert_eq!(class_kinds_of(0x19), ClassKinds::GATE | ClassKinds::BUILDING);
        assert_eq!(class_kinds_of(0x1d), ClassKinds::FORTRESS | ClassKinds::LAND_TRANSPORT | ClassKinds::TRANSPORT);
        assert_eq!(class_kinds_of(0x1c), ClassKinds::AIR_ANIMAL | ClassKinds::AIRPLANE | ClassKinds::LANDABLE);
        // the three categories no record has still build their classes (CreateUnitClasses' cases)
        assert_eq!(class_kinds_of(8), ClassKinds::LAND);
        assert_eq!(class_kinds_of(0xf), ClassKinds::LAND);
        assert_eq!(class_kinds_of(0x13), ClassKinds::BUILDING);
        assert_eq!(class_kinds_of(0x23), ClassKinds::NONE);
        assert_eq!(class_kinds_of(255), ClassKinds::NONE);
        // the 35 categories, each a distinct class except the land and building twins
        let distinct: std::collections::BTreeSet<ClassKinds> = (0..0x23).map(class_kinds_of).collect();
        assert_eq!(distinct.len(), 35 - 3);
        assert!((0..0x23).all(|c| class_kinds_of(c) != ClassKinds::NONE));
        // the transports: helicopter, land, naval, space, and the fortress through the land transport
        let transports = (0..0x23).filter(|&c| class_kinds_of(c).is(ClassKinds::TRANSPORT)).count();
        assert_eq!(transports, 5);
        let buildings = (0..0x23).filter(|&c| class_kinds_of(c).is(ClassKinds::BUILDING)).count();
        assert_eq!(buildings, 7); // 2, 0x13, naval, mining, gate, priest, space
    }
}
