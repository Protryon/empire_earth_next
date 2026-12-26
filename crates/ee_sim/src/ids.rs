//! Typed identifiers for simulation objects (Phase 3 object model).
//!
//! Every simulation family has its own strongly typed id newtype:
//! - [`ClassId`]: a unit type, the fixed unit-class table index (`u16`), no generation.
//! - [`TechnologyId`]: a technology by its `id` in the data.
//! - [`FamilyId`]: a family of unit types by its row in the data.
//! - [`AreaEffectId`]: an area effect by its row in the data.
//! - [`CalamityId`]: a calamity by its row in the data.
//! - [`PlayerId`]: fixed player slot (`0..17`), no generation.
//! - [`LobbySeat`]: a line of the lobby (`0..16`); [`NetSlot`]: a machine of a network game.
//! - [`TilePos`]: map tile coordinates (`x: u16, y: u16`).
//! - [`UnitId`], [`GoalId`], [`GroupId`], [`AreaId`], [`EffectId`]: generational `{ index: u32, gen: u32 }` arena keys
//!   implementing [`ArenaKey`].
//! - [`SavedUnitId`]: serialized/network unit id (`player << 24 | seq`), never reused in a game.
//!
//! Ids are `Copy`, `Clone`, `Eq`, `PartialEq`, `Ord`, `PartialOrd`, `Hash`, `Debug`, and never convert to or from raw
//! pointers.

pub use ee_base::net_slot::NetSlot;
pub use ee_data::ids::{AreaEffectId, CalamityId, CivPower, CivUpgrade, ClassId, FamilyId, TechnologyId};
pub use ee_data::keys::{IssuedKey, KeyIssuer, KeyKind};

use core::fmt;
use core::hash::Hash;

/// Trait implemented by generational arena keys (`{ index: u32, gen: u32 }`).
pub trait ArenaKey: Copy + Clone + Eq + PartialEq + Ord + PartialOrd + Hash + fmt::Debug {
    /// Construct a key from its slot index and generation counter.
    fn from_parts(index: u32, gen: u32) -> Self;
    /// Slot index inside the owning [`crate::arena::Arena`].
    fn index(self) -> u32;
    /// Generation counter for stale-key detection.
    fn gen(self) -> u32;
}

/// Unit behavior table index (`EEUnitBehavior::sTable` / `dbunitbehavior.dat`), fixed after load.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct BehaviorId(u8);

impl BehaviorId {
    /// Creates a `BehaviorId` from a table index.
    pub const fn new(index: u8) -> Self {
        Self(index)
    }

    /// Creates a `BehaviorId` from a `usize` table index if it fits in `u8`.
    pub const fn from_index(index: usize) -> Option<Self> {
        if index <= u8::MAX as usize {
            Some(Self(index as u8))
        } else {
            None
        }
    }

    /// Returns the index as `usize` for table lookup.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Returns the raw `u8` index.
    pub const fn raw(self) -> u8 {
        self.0
    }
}

/// Player slot index (`0..17`), matching `RTSWorld::mPlayers`.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct PlayerId(u8);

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

/// A player number as kept in a saved order, path or replacement trace.
/// Records can contain any 32-bit word. Validate the full word before looking up a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedPlayer(u32);

impl From<PlayerId> for RecordedPlayer {
    fn from(player: PlayerId) -> Self {
        Self(player.raw().into())
    }
}

impl RecordedPlayer {
    pub const fn from_record(number: u32) -> Self {
        Self(number)
    }

    pub const fn number(self) -> u32 {
        self.0
    }

    pub const fn slot(self) -> Option<PlayerId> {
        PlayerId::from_index(self.0 as usize)
    }
}

/// A line of the lobby, `0..16`: a place to play from before the players exist. The host sits in the first. It is
/// neither a [`PlayerId`] (Gaia is player 0) nor a [`NetSlot`] (a computer's seat has no machine).
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct LobbySeat(u8);

impl LobbySeat {
    pub const COUNT: usize = 16;
    /// The host's seat.
    pub const HOST: Self = Self(0);

    pub const fn from_index(index: usize) -> Option<Self> {
        if index < Self::COUNT {
            Some(Self(index as u8))
        } else {
            None
        }
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub const fn raw(self) -> u8 {
        self.0
    }

    /// The seat of a player of the game: player 1 has the first. Gaia has none.
    pub const fn of_player(player: PlayerId) -> Option<Self> {
        match player.raw() {
            0 => None,
            number => Some(Self(number - 1)),
        }
    }

    /// The player who sits here in a game whose players are the seats' in their order.
    pub const fn player(self) -> PlayerId {
        PlayerId(self.0 + 1)
    }

    /// Every seat, the host's first.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT as u8).map(Self)
    }

    /// A list with a value for each seat.
    pub fn by_seat<T>(mut of: impl FnMut(Self) -> T) -> [T; Self::COUNT] {
        core::array::from_fn(|index| of(Self(index as u8)))
    }
}

/// Tile coordinate on the map grid.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug, Default)]
pub struct TilePos {
    pub x: u16,
    pub y: u16,
}

impl TilePos {
    /// Creates a tile position at `(x, y)`.
    pub const fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }

    /// Row-major index into a map of `width` tiles per row.
    pub const fn linear_index(self, width: usize) -> usize {
        self.y as usize * width + self.x as usize
    }
}

/// Serialized/network unit identity (`player << 24 | seq`), never reused within a game.
///
/// The in-memory arena key is [`UnitId`]; `World` maps `SavedUnitId` <-> `UnitId` and rebuilds the map on load.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct SavedUnitId(u32);

impl SavedUnitId {
    /// Creates a `SavedUnitId` from its wire/save `u32` representation.
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    /// Builds a `SavedUnitId` from its owning player slot and 24-bit per-player sequence number.
    pub const fn from_parts(player: PlayerId, sequence: u32) -> Self {
        Self(((player.raw() as u32) << 24) | (sequence & 0x00FF_FFFF))
    }

    /// Reads a record's number, where all ones (-1) names no unit. A unit with any other number need not exist: it may
    /// have died before the record is read.
    pub const fn from_record(number: i32) -> Option<Self> {
        if number == -1 {
            None
        } else {
            Some(Self(number as u32))
        }
    }

    /// Returns the raw `u32` value.
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Writes the original 32 bits, including the all-ones value for an absent unit.
    pub const fn to_record(id: Option<Self>) -> i32 {
        match id {
            Some(id) => id.raw() as i32,
            None => -1,
        }
    }

    /// Returns the raw high byte (owning player slot).
    pub const fn player_slot(self) -> u8 {
        (self.0 >> 24) as u8
    }

    /// Returns the owning [`PlayerId`] if the high byte is a valid player slot.
    pub const fn player(self) -> Option<PlayerId> {
        PlayerId::new(self.player_slot())
    }

    /// Returns the 24-bit per-player sequence number.
    pub const fn sequence(self) -> u32 {
        self.0 & 0x00FF_FFFF
    }
}

macro_rules! define_generational_id {
    ($($(#[$meta:meta])* $name:ident;)*) => {
        $(
            $(#[$meta])*
            #[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
            pub struct $name {
                index: u32,
                gen: u32,
            }

            impl $name {
                /// Constructs a key from its slot index and generation counter.
                pub const fn from_parts(index: u32, gen: u32) -> Self {
                    Self { index, gen }
                }

                /// Slot index in the owning arena.
                pub const fn index(self) -> u32 {
                    self.index
                }

                /// Slot index as `usize`.
                pub const fn slot_index(self) -> usize {
                    self.index as usize
                }

                /// Generation counter for stale-key detection.
                pub const fn gen(self) -> u32 {
                    self.gen
                }

                /// Packs this key into a non-zero `u64` handle (`gen << 32 | index`) for transitional callers.
                pub const fn to_raw(self) -> u64 {
                    ((self.gen as u64) << 32) | (self.index as u64)
                }

                /// Unpacks a `u64` handle into a key, returning `None` when `gen == 0` (including `0`).
                pub const fn from_raw(raw: u64) -> Option<Self> {
                    let gen = (raw >> 32) as u32;
                    if gen == 0 {
                        None
                    } else {
                        Some(Self { index: raw as u32, gen })
                    }
                }
            }

            impl ArenaKey for $name {
                fn from_parts(index: u32, gen: u32) -> Self {
                    Self::from_parts(index, gen)
                }

                fn index(self) -> u32 {
                    self.index
                }

                fn gen(self) -> u32 {
                    self.gen
                }
            }
        )*
    };
}

define_generational_id! {
    /// Generational key for a unit in the world's unit arena.
    UnitId;
    /// Generational key for a unit goal in the world's goal arena.
    GoalId;
    /// Generational key for an active/selected group in the world's group arena.
    GroupId;
    /// Generational key for a patrol group in the world's patrol-group arena.
    PatrolGroupId;
    /// Generational key for a pathfinding/continent area in the world's area arena.
    AreaId;
    /// Generational key for an area/visual effect in the world's effect arena.
    EffectId;
    /// Generational key for a tech tree (`EETechTree`) in the world's tech store.
    TechTreeId;
    /// Generational key for a tech tree node or epoch in the world's tech store.
    TechNodeId;
    /// Generational key for a tech tree node's data in the world's tech store.
    TechDataId;
    /// Generational key for a scenario element (`EESMTrigger`, `EESMCondition`, `EESMArea`, `EESMObject`, `EESMEffect`).
    ScenarioElementId;
    /// Generational key for a trigger's condition wrapper (`EeScenarioTConditionWrapper`).
    ScenarioCondEntryId;
    /// Generational key for a trigger's effect wrapper (`EeScenarioTEffectWrapper`).
    ScenarioEffEntryId;
    /// Generational key for an air traffic controller (`EeUnitsAtc`).
    AtcId;
    /// Generational key for a scenario manager (`ScenarioManager`) in `ScenarioStore`.
    ScenarioManagerId;
    /// Generational key for a path request (`EEAutoPathRequest`) in the world's path-request arena.
    PathRequestId;
    /// Generational key for a doppelganger (`EEDoppelganger` / `EEComplexDoppelganger`) in the world's arena.
    DoppelgangerId;
    /// Generational key for a placement ghost (`EEGhostUnit`) in the world's arena.
    GhostId;
}

/// The number alone, for the logs of the tests' hosts.
#[cfg(test)]
impl fmt::Display for UnitHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw().fmt(f)
    }
}

/// The number in hexadecimal, for the same logs.
#[cfg(test)]
impl fmt::LowerHex for UnitHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerHex::fmt(&self.raw(), f)
    }
}

impl UnitHandle {
    /// The handles of units a test made, none of them 0.
    #[cfg(test)]
    pub(crate) fn known<const N: usize>(units: [u64; N]) -> [Self; N] {
        units.map(|unit| Self::from_u64(unit).expect("0 is no handle"))
    }
}

/// The numbers that a test host's scripted trace holds for a key.
#[cfg(test)]
macro_rules! trace_tags {
    ($($name:ident),+) => {
        $(
            impl $name {
                /// A key no arena hands out, for test hosts that never store the object. It resolves to nothing, like a
                /// stale key.
                pub(crate) const fn fixture(tag: u32) -> Self {
                    Self::from_parts(tag, u32::MAX)
                }

                /// The number a test host's trace holds for a key: the fixture's tag, 0 for no key.
                pub(crate) fn tag(key: impl Into<Option<Self>>) -> u64 {
                    key.into().map_or(0, |key| u64::from(key.index()))
                }

                /// The fixture a test trace's number stands for; 0 is no key.
                pub(crate) fn tagged(tag: u64) -> Option<Self> {
                    (tag != 0).then(|| Self::fixture(u32::try_from(tag).expect("a fixture tag has 32 bits")))
                }
            }
        )+
    };
}
#[cfg(test)]
trace_tags!(GoalId, PatrolGroupId, TechNodeId);

macro_rules! define_opaque_handle {
    ($($(#[$meta:meta])* $name:ident $(= $kind:ident)?;)*) => {
        $(
            $(#[$meta])*
            #[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
            pub struct $name(core::num::NonZeroU64);

            $(
                impl IssuedKey for $name {
                    const KIND: KeyKind = KeyKind::$kind;

                    fn from_issued(value: core::num::NonZeroU64) -> Self {
                        Self(value)
                    }
                }

                impl $name {
                    /// The handle the table's issuer gives the record of this serial. A record a test puts into a table
                    /// under a handle of its own needs one, since the table numbers its slots by the serials.
                    #[cfg(test)]
                    #[allow(dead_code)]
                    pub(crate) const fn issued(serial: u32) -> Self {
                        let kind = (KeyKind::$kind as u64) << ee_data::keys::SERIAL_BITS;
                        Self::from_raw(kind | serial as u64).expect("a kind is not zero")
                    }
                }

                impl From<$name> for core::num::NonZeroU64 {
                    fn from(key: $name) -> Self {
                        key.0
                    }
                }
            )?

            impl $name {
                /// Wraps a non-zero raw handle, returning `None` for `0`.
                #[inline]
                pub const fn from_raw(raw: u64) -> Option<Self> {
                    match core::num::NonZeroU64::new(raw) {
                        Some(nz) => Some(Self(nz)),
                        None => None,
                    }
                }

                /// Wraps a non-zero `u64` handle, returning `None` for `0`.
                #[inline]
                pub const fn from_u64(raw: u64) -> Option<Self> {
                    Self::from_raw(raw)
                }

                /// Returns the full handle, including any kind and catalog bits.
                #[inline]
                pub const fn raw(self) -> u64 {
                    self.0.get()
                }

                /// Returns the underlying non-zero handle as `u64`.
                #[inline]
                pub const fn raw_u64(self) -> u64 {
                    self.raw()
                }

                /// The handle a test's own number stands for. No table need have issued it.
                #[cfg(test)]
                #[allow(dead_code)]
                pub(crate) const fn fixture(tag: usize) -> Self {
                    Self::from_raw(tag as u64).expect("0 is no handle")
                }

                /// The small tag a test used in place of a table key, for indexing its fixture.
                #[cfg(test)]
                #[allow(dead_code)]
                pub(crate) fn fixture_tag(self) -> usize {
                    usize::try_from(self.raw()).expect("fixture tag must fit a table index")
                }

                /// Unwraps an optional handle to its raw value (`0` for `None`).
                #[inline]
                pub const fn opt_raw(opt: Option<Self>) -> u64 {
                    match opt {
                        Some(h) => h.0.get(),
                        None => 0,
                    }
                }

                /// Unwraps an optional handle to its `u64` value (`0` for `None`).
                #[inline]
                pub const fn opt_u64(opt: Option<Self>) -> u64 {
                    Self::opt_raw(opt)
                }
            }
        )*
    };
}

define_opaque_handle! {
    /// A unit, from its insertion in the arena on. Saves use [`SavedUnitId`].
    UnitHandle = Unit;
    /// A player, installed in a slot or not.
    PlayerHandle = Player;
    /// An installed map.
    MapHandle = Map;
    /// A tile of an installed map: the map's serial and the tile's index plus one.
    TileHandle;
    /// A unit class, registered or pending.
    UnitClassHandle = UnitClass;
    /// Non-zero handle to a player's unit-class upgrade record (`UnitClassUpgrade`).
    StatsHandle = Upgrade;
    /// A class's script of unit commands (`EEUnitAction::GetScript`).
    AiScriptHandle = Script;
    /// Non-zero handle to a unit's active script action (`EEUnitAction`).
    ActionHandle = ScriptAction;
    /// Retained effect in a unit or manager list.
    AreaEffectHandle = AreaEffect;
    /// A calamity cast while it is staged or active.
    CastHandle = Cast;
    /// A row of the calamity classes: the world's class record, or the row's number plus one in a session without them.
    CalamityClassHandle = CalamityClass;
    /// The calamities and contagions that a saved game brought, for the world that takes them over.
    CalamityHelperHandle = CalamityHelper;
    /// A game's weather: the world's, or the one of a game being made or loaded.
    EnvironmentHandle = Environment;
    /// The manager of the effects drawn for a game: the world's, or the one of a game being made or loaded.
    EffectManagerHandle = EffectManager;
    /// A unit set: its index in the table plus one.
    UnitSetHandle;
    /// A computer player's resource centre.
    CenterHandle = ResourceCenter;
    /// Non-zero handle to a computer-player herd (`EEHerd`).
    HerdHandle = Herd;
    /// A computer player's town.
    TownHandle = Town;
    /// A continent-manager area, sector or sub-sector.
    AreaHandle = PathingArea;
    /// The formation that a group or a herd holds, issued by its world and never twice.
    FormationHandle;
    /// Logical voice ID issued by this world, independent of the sound device.
    SoundInstanceHandle;
    /// A row of the sound table.
    SoundObjectHandle = Sound;
    /// A row of the graphic table. The key of an earlier table names no new row.
    GraphicObjectHandle = Graphic;
    /// A row of the button table.
    ButtonHandle;
    /// A row of the table of the classes' improvements.
    UpgradeDataHandle;
}

impl UnitHandle {
    /// The units of a list that a function not yet converted filled with integers.
    pub fn list(units: Vec<u64>) -> Vec<Self> {
        units.into_iter().filter_map(Self::from_u64).collect()
    }
}

/// What a player lookup takes: a handle, or a handle that may be missing.
pub trait PlayerKey: Copy {
    fn key(self) -> Option<PlayerHandle>;
}

impl PlayerKey for PlayerHandle {
    #[inline]
    fn key(self) -> Option<PlayerHandle> {
        Some(self)
    }
}

impl PlayerKey for Option<PlayerHandle> {
    #[inline]
    fn key(self) -> Option<PlayerHandle> {
        self
    }
}

/// What a unit lookup takes: a handle, or a handle that may be missing. A handle outlives its unit and then finds
/// nothing.
pub trait UnitHandleKey: Copy {
    fn key(self) -> Option<UnitHandle>;
}

impl UnitHandleKey for UnitHandle {
    #[inline]
    fn key(self) -> Option<UnitHandle> {
        Some(self)
    }
}

impl UnitHandleKey for Option<UnitHandle> {
    #[inline]
    fn key(self) -> Option<UnitHandle> {
        self
    }
}

/// What a lookup of a herd, a town, a pathing area, a map, a tile or a unit-class upgrade takes: the handle, or a handle
/// that may be missing.
pub trait HandleKey<H>: Copy {
    fn key(self) -> Option<H>;
}

macro_rules! handle_keys {
    ($($name:ident)*) => {
        $(
            impl HandleKey<$name> for $name {
                #[inline]
                fn key(self) -> Option<$name> {
                    Some(self)
                }
            }

            impl HandleKey<$name> for Option<$name> {
                #[inline]
                fn key(self) -> Option<$name> {
                    self
                }
            }

        )*
    };
}

handle_keys! { AreaHandle HerdHandle MapHandle StatsHandle TileHandle TownHandle }

/// An area of any owner: the three share their record (`EEAIArea`), and the map's serial table lists all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AreaRef {
    Pathing(AreaHandle),
    Herd(HerdHandle),
    Town(TownHandle),
}

impl AreaRef {
    pub fn pathing(self) -> Option<AreaHandle> {
        match self {
            Self::Pathing(area) => Some(area),
            _ => None,
        }
    }

    pub fn herd(self) -> Option<HerdHandle> {
        match self {
            Self::Herd(herd) => Some(herd),
            _ => None,
        }
    }

    /// The number of the handle, for interfaces that still take one.
    pub const fn raw_u64(self) -> u64 {
        match self {
            Self::Pathing(area) => area.raw_u64(),
            Self::Herd(herd) => herd.raw_u64(),
            Self::Town(town) => town.raw_u64(),
        }
    }
}

impl From<AreaHandle> for AreaRef {
    fn from(area: AreaHandle) -> Self {
        Self::Pathing(area)
    }
}

impl From<HerdHandle> for AreaRef {
    fn from(herd: HerdHandle) -> Self {
        Self::Herd(herd)
    }
}

impl From<TownHandle> for AreaRef {
    fn from(town: TownHandle) -> Self {
        Self::Town(town)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Lists sorted by a unit's handle keep the order they had as `u64`, where 0 was "no unit".
    #[test]
    fn unit_handles_sort_as_their_numbers() {
        assert_eq!(size_of::<Option<UnitHandle>>(), 8);
        assert_eq!(UnitHandle::from_raw(0), None);
        let raw = [0, 1, 2, 9, 10, 0x1000, u64::from(u32::MAX), u64::from(u32::MAX) + 1, 1 << 63, u64::MAX];
        for a in raw {
            let handle = UnitHandle::from_raw(a);
            assert_eq!(UnitHandle::opt_raw(handle), a);
            assert_eq!(handle, UnitHandle::from_u64(a));
            for b in raw {
                let [x, y] = [a, b].map(UnitHandle::from_u64);
                assert_eq!(x.cmp(&y), a.cmp(&b), "{a} and {b}");
                if let (Some(x), Some(y)) = (x, y) {
                    assert_eq!(x.cmp(&y), a.cmp(&b), "{a} and {b}");
                }
                assert_eq!(UnitHandle::opt_u64(x), a);
            }
        }
    }

    #[test]
    fn player_records_keep_unknown_words_out_of_the_slot_table() {
        for slot in 0..PlayerId::MAX_SLOTS {
            let player = PlayerId::from_index(slot).unwrap();
            let stored = RecordedPlayer::from(player);
            assert_eq!(stored.number() as usize, slot);
            assert_eq!(RecordedPlayer::from_record(stored.number()).slot(), Some(player));
        }
        for raw in [17, 256, 0x8000_0001, u32::MAX] {
            let stored = RecordedPlayer::from_record(raw);
            assert_eq!(stored.number(), raw);
            assert_eq!(stored.slot(), None);
        }
    }

    #[test]
    fn player_id_bounds_checked() {
        for slot in 0..PlayerId::MAX_SLOTS {
            let p = PlayerId::new(slot as u8).expect("valid player slot");
            assert_eq!(p.index(), slot);
            assert_eq!(p.raw(), slot as u8);
            assert_eq!(PlayerId::from_index(slot), Some(p));
        }
        assert_eq!(PlayerId::new(17), None);
        assert_eq!(PlayerId::new(255), None);
        assert_eq!(PlayerId::from_index(17), None);
    }

    #[test]
    fn tile_pos_linear_index() {
        let t = TilePos::new(3, 5);
        assert_eq!(t.linear_index(100), 503);
        assert!(TilePos::new(1, 2) < TilePos::new(1, 3));
    }

    #[test]
    fn only_all_ones_means_an_absent_unit() {
        assert_eq!(SavedUnitId::from_record(-1), None);
        for word in [0, 1, -2, i32::MAX, i32::MIN] {
            assert_eq!(SavedUnitId::from_record(word).unwrap().raw(), word as u32);
        }
        for word in [-1, 0, 1, -2, i32::MAX, i32::MIN] {
            assert_eq!(SavedUnitId::to_record(SavedUnitId::from_record(word)), word);
        }
    }

    #[test]
    fn saved_unit_id_packs_player_and_sequence() {
        let p = PlayerId::new(3).unwrap();
        let saved = SavedUnitId::from_parts(p, 0x0012_3456);
        assert_eq!(saved.raw(), 0x0312_3456);
        assert_eq!(saved.player_slot(), 3);
        assert_eq!(saved.player(), Some(p));
        assert_eq!(saved.sequence(), 0x0012_3456);

        let invalid_player = SavedUnitId::new(0xFF00_0001);
        assert_eq!(invalid_player.player(), None);
        assert_eq!(invalid_player.sequence(), 1);
    }

    #[test]
    fn admitting_a_returning_handle_keeps_the_catalog_and_advances_the_serial() {
        let mut original = KeyIssuer::<UnitHandle>::in_catalog(0xabcd);
        original.skip_to(0x8000_0000);
        let held = original.issue();
        let mut table = KeyIssuer::<UnitHandle>::in_catalog(0xabcd);
        assert_eq!(table.admit(Some(held), |_| false), held);
        assert_eq!(table.admit(Some(held), |key| key == held).raw(), held.raw() + 1);
        assert_eq!(table.catalog(), 0xabcd);
        assert_eq!(table.issue().raw(), held.raw() + 2);
    }

    #[test]
    fn generational_ids_sort_by_slot_index_first() {
        let a = UnitId::from_parts(1, 99);
        let b = UnitId::from_parts(2, 1);
        let c = UnitId::from_parts(1, 100);
        assert!(a < c);
        assert!(c < b);

        let mut set = BTreeSet::new();
        set.insert(b);
        set.insert(c);
        set.insert(a);
        assert_eq!(set.into_iter().collect::<Vec<_>>(), vec![a, c, b]);
    }

    #[test]
    fn all_generational_types_implement_arena_key() {
        fn check<K: ArenaKey>() {
            let k = K::from_parts(7, 3);
            assert_eq!(k.index(), 7);
            assert_eq!(k.gen(), 3);
        }
        check::<UnitId>();
        check::<GoalId>();
        check::<GroupId>();
        check::<PatrolGroupId>();
        check::<AreaId>();
        check::<EffectId>();
    }

    #[test]
    fn generational_ids_pack_and_unpack_raw_u64() {
        assert_eq!(GoalId::from_raw(0), None);
        assert_eq!(GoalId::from_raw(42), None); // gen == 0 is invalid
        let id = GoalId::from_parts(0x1234_5678, 7);
        let raw = id.to_raw();
        assert_ne!(raw, 0);
        assert_eq!(GoalId::from_raw(raw), Some(id));
    }
}
