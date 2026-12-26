//! The numbers of the rows that everything else names: a unit type, a technology, a calamity, a unit family
//! and a civilization power.
//!
//! They are the numbers of the data, not keys that a table issues ([`crate::keys`]), so the tables, Lua, the messages
//! and the saves write them as they are. None converts by itself from or to a plain number.

/// Player slot index (`0..17`), matching `RTSWorld::mPlayers`.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8")]
pub struct PlayerId(u8);

impl TryFrom<u8> for PlayerId {
    type Error = &'static str;
    fn try_from(slot: u8) -> Result<Self, Self::Error> {
        Self::new(slot).ok_or("Invalid player slot")
    }
}

impl PlayerId {
    /// Total number of fixed player slots in a world (`EE_WORLD_PLAYER_SLOTS`).
    pub const MAX_SLOTS: usize = 17;
    /// Nature, player 0.
    pub const GAIA: Self = Self(0);

    /// Creates a `PlayerId` if `slot < MAX_SLOTS`, otherwise `None`.
    pub const fn new(slot: u8) -> Option<Self> {
        if (slot as usize) < Self::MAX_SLOTS {
            Some(Self(slot))
        } else {
            None
        }
    }

    /// Creates a `PlayerId` from a `usize` slot index if `< MAX_SLOTS`.
    pub const fn from_index(index: usize) -> Option<Self> {
        if index < Self::MAX_SLOTS {
            Some(Self(index as u8))
        } else {
            None
        }
    }

    /// Returns the slot index as `usize`.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Returns the raw `u8` slot index.
    pub const fn raw(self) -> u8 {
        self.0
    }
}

/// A unit type: the row of dbobjects, and the place of its class in the simulation's class table. The default, 0, is
/// what a record holds before its class is read into it.
#[derive(Copy, Clone, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct ClassId(u16);

impl ClassId {
    /// Creates a `ClassId` from a table index.
    pub const fn new(index: u16) -> Self {
        Self(index)
    }

    /// Reads a record's or a message's number. One that no table can have, -1 among them, names no unit type.
    pub fn from_record(number: i32) -> Option<Self> {
        u16::try_from(number).ok().map(Self)
    }

    /// Reads the number of a saved record that always names a unit type. One that no table can have becomes the last
    /// number, which has no class either: like any other unit type that the data no longer has, it finds nothing.
    pub fn from_saved(number: i32) -> Self {
        Self::from_record(number).unwrap_or(Self(u16::MAX))
    }

    /// The number a record holds, the inverse of [`Self::from_record`]: -1 for no unit type.
    pub fn to_record(class: Option<Self>) -> i32 {
        class.map_or(-1, |class| class.0.into())
    }

    /// Returns the index as `usize` for slice indexing.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Returns the raw `u16` index.
    pub const fn raw(self) -> u16 {
        self.0
    }
}

/// A technology: its `id` in dbtechtree, which stays when a mod adds rows. Not every number has a row: a mod or an old
/// save may name one that the data no longer has, and the tech tree then finds nothing. An epoch's `id` is its place, so the
/// default, 0, is the first epoch.
#[derive(Copy, Clone, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct TechnologyId(i32);

impl TechnologyId {
    /// What records, messages and saves write for no technology (`kTechNone`).
    const NONE: i32 = 100_000;

    /// The technology with this `id`.
    pub const fn new(id: i32) -> Self {
        Self(id)
    }

    /// The technology that is the epoch in this place: the two have the same number.
    pub const fn of_epoch(epoch: i32) -> Self {
        Self(epoch)
    }

    /// Its `id` as the data writes it.
    pub const fn raw(self) -> i32 {
        self.0
    }

    /// Whether the number lies where `id`s do: 0 up to the one for no technology.
    pub const fn in_range(self) -> bool {
        0 <= self.0 && self.0 < Self::NONE
    }

    /// Reads a record's number, where 100000 names no technology. Any other number is kept, 0 and those below it too:
    /// a place that takes them for "none" has to say so itself.
    pub const fn from_record(number: i32) -> Option<Self> {
        if number == Self::NONE {
            None
        } else {
            Some(Self(number))
        }
    }

    /// The number a record holds, the inverse of [`Self::from_record`].
    pub const fn to_record(technology: Option<Self>) -> i32 {
        match technology {
            Some(technology) => technology.0,
            None => Self::NONE,
        }
    }
}

/// A family of unit types: its row in dbfamily, which says how much each kind of attack hurts it. The default, 0, is the
/// row "No Family". A mod may add rows.
#[derive(Copy, Clone, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct FamilyId(i32);

impl FamilyId {
    /// The family of this row.
    pub const fn new(row: i32) -> Self {
        Self(row)
    }

    /// Its row as the data writes it.
    pub const fn raw(self) -> i32 {
        self.0
    }
}

/// An area effect, such as healing or a rise of morale around a unit: its row in dbareaeffect. The default, 0, is the row
/// "None". The slots of a unit type, a save and the effects of events may hold any number, also -1 for none, and keep it:
/// one without a row has no template.
#[derive(Copy, Clone, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct AreaEffectId(i32);

impl AreaEffectId {
    /// The area effect of this row.
    pub const fn new(row: i32) -> Self {
        Self(row)
    }

    /// Its row as the data and the saves write it.
    pub const fn raw(self) -> i32 {
        self.0
    }
}

/// A calamity or spell: its row in dbcalamity, and the place of its class among the loaded calamity classes.
#[derive(Copy, Clone, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct CalamityId(u16);

impl CalamityId {
    /// The calamity of this row.
    pub const fn new(row: u16) -> Self {
        Self(row)
    }

    /// Its row as the data writes it.
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// Reads a number of a record, where 0 and those below it name no calamity. No table has a row past `u16`.
    pub fn from_record(number: i32) -> Option<Self> {
        u16::try_from(number).ok().filter(|&row| row > 0).map(Self)
    }

    /// The number as a record holds it: 0 for none.
    pub fn to_record(calamity: Option<Self>) -> u16 {
        calamity.map_or(0, Self::raw)
    }
}

/// A special power of a civilization. Its number is its row in dbcivpowers after the 38 other attributes that an upgrade
/// can raise. A mod may add rows, and not every number has one.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct CivPower(i32);

impl CivPower {
    /// The number of the first row.
    const FIRST: i32 = 0x26;

    /// The power with this number.
    pub const fn new(number: i32) -> Self {
        Self(number)
    }

    /// Its number, as the record, the recordings and the texts' numbers have it.
    pub const fn raw(self) -> i32 {
        self.0
    }

    /// The power of this row, as the rules write it.
    pub const fn of_row(row: i32) -> Self {
        Self(row.wrapping_add(Self::FIRST))
    }

    /// Its row in dbcivpowers.
    pub const fn row(self) -> i32 {
        self.0.wrapping_sub(Self::FIRST)
    }
}

/// An upgrade of the civilization builder: a category of bonuses and a level in it, which count from 0 and from 1. The
/// data, the messages and the saves hold any number, so neither part need exist: whoever looks one up finds nothing.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct CivUpgrade {
    category: u16,
    level: u16,
}

impl CivUpgrade {
    /// The category above these bits of the number, the level in them.
    const LEVEL_BITS: u32 = 16;
    /// The same in the original game's files, which have room for 1024 categories of 63 levels.
    const FILE_LEVEL_BITS: u32 = 6;

    /// The upgrade to this level of a category. Only the low 16 bits of each count, as in the number.
    pub const fn new(category: u32, level: u32) -> Self {
        Self { category: category as u16, level: level as u16 }
    }

    /// Its category's place among the categories.
    pub const fn category(self) -> u32 {
        self.category as u32
    }

    /// Its level: the number of the attribute that it raises.
    pub const fn level(self) -> u32 {
        self.level as u32
    }

    /// Reads the number that saves, messages and captures hold.
    pub const fn from_record(number: u32) -> Self {
        Self::new(number >> Self::LEVEL_BITS, number)
    }

    /// The number a record holds, the inverse of [`Self::from_record`].
    pub const fn to_record(self) -> u32 {
        (self.category() << Self::LEVEL_BITS) | self.level()
    }

    /// Reads the number of an original game's civilization file.
    pub const fn from_file(number: u32) -> Self {
        Self::new(number >> Self::FILE_LEVEL_BITS, number & 0x3f)
    }

    /// The number an original game's civilization file holds, which loses the high bits of a level past 63.
    pub const fn to_file(self) -> u32 {
        (self.category() << Self::FILE_LEVEL_BITS) | (self.level() & 0x3f)
    }

    /// Whether the original game's number says all of it.
    pub const fn fits_file(self) -> bool {
        self.category() < 0x400 && self.level() < 0x40
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_id_round_trips() {
        let c = ClassId::new(42);
        assert_eq!(c.raw(), 42);
        assert_eq!(c.index(), 42);
        assert!(ClassId::new(1) < ClassId::new(2));
    }

    #[test]
    fn a_number_past_every_table_names_no_unit_type() {
        for number in [i32::MIN, -1, 65_536, i32::MAX] {
            assert_eq!(ClassId::from_record(number), None, "{number}");
        }
        for number in [0, 1, 65_535] {
            assert_eq!(ClassId::from_record(number).map(|class| i32::from(class.raw())), Some(number));
        }
    }

    #[test]
    fn a_technology_without_a_calamity_names_none() {
        for number in [i32::MIN, -1, 0, 65_536, i32::MAX] {
            assert_eq!(CalamityId::from_record(number), None, "{number}");
        }
        assert_eq!(CalamityId::from_record(28).map(CalamityId::raw), Some(28));
    }

    #[test]
    fn a_civilization_power_counts_its_rows_from_38() {
        for (number, row) in [(38, 0), (60, 22), (0, -38), (i32::MIN, i32::MAX - 37)] {
            assert_eq!((CivPower::new(number).row(), CivPower::of_row(row).raw()), (row, number));
        }
    }

    #[test]
    fn a_civilization_upgrade_keeps_its_numbers() {
        for (number, category, level) in [(0, 0, 0), (1, 0, 1), (0x3_0007, 3, 7), (u32::MAX, 0xffff, 0xffff)] {
            let upgrade = CivUpgrade::from_record(number);
            assert_eq!((upgrade.category(), upgrade.level(), upgrade.to_record()), (category, level, number));
            assert_eq!(upgrade, CivUpgrade::new(category, level));
        }
        // the powers' order is the numbers' order
        assert!(CivUpgrade::new(1, 0xffff) < CivUpgrade::new(2, 1));

        assert_eq!(CivUpgrade::from_file((3 << 6) | 7), CivUpgrade::new(3, 7));
        for (category, level, file, fits) in [
            (3, 7, (3 << 6) | 7, true),
            (0x3ff, 0x3f, 0xffff, true),
            (5, 0x40, 5 << 6, false),
            (0x400, 0, 0x400 << 6, false),
        ] {
            let upgrade = CivUpgrade::new(category, level);
            assert_eq!((upgrade.to_file(), upgrade.fits_file()), (file, fits), "{upgrade:?}");
        }
    }

    #[test]
    fn a_records_technology_is_written_as_it_was_read() {
        for number in [i32::MIN, -1, 0, 1, 1004, 15_038, 99_999, 100_000, 100_001, i32::MAX] {
            let technology = TechnologyId::from_record(number);
            assert_eq!(technology.is_none(), number == 100_000, "{number}");
            assert_eq!(TechnologyId::to_record(technology), number);
        }
        assert_eq!(TechnologyId::from_record(7), Some(TechnologyId::new(7)));
        assert_eq!(TechnologyId::new(-1).raw(), -1);
        assert!(TechnologyId::new(-1) < TechnologyId::new(0));
    }
}
