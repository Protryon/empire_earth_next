//! The heads of the simulation's classes whose record bases follow only a vtable pointer, records and such heads
//! (ee_base::record_head; docs/progress/headers.md "Record bases"): a record's offset in its class is its field's
//! `offset_of!` here, a constant. `EEWorldLayoutRegister` checks every head once at start-up
//! ([`ee_world_record_bases_check`]), so a view may read a record at its head's offset instead of a layout entry.

use ee_base::record_head::{
    self, EeRecordBase, FSPersistentHead, NESynchronousCommunicationsHead, RecordBase, TSLockableHead,
    UReferenceCounterHead, VTablePointer,
};

use crate::app::options_fields::{EeAppOptionsFields, EeAppOptionsPlayerFields};
use crate::cp::fields::EeCpFields;
use crate::cp::objects::EeCpObjects;
use crate::records::{EeClientFields, EeEnvironmentFields, EeGameStateFields, EeServerFields};
use crate::tech::calamity_record::{EeCalamityFields, EeCalamityLinks};
use ee_data::tables::EeDataTerrainFields;

use crate::tech::area_effect::{
    EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks,
};
use crate::tech::nodes::{EeTechNodeFields, EeTechTreeFields};
use crate::units::player_civ::EeGameCivFields;
use crate::units::player_events::EeUnitsPlayerEventList;
use crate::units::player_kind::EeUnitsPlayerKind;
use crate::units::player_objects::{EePlayerUnitBuckets, EeUnitsPlayerNames, EeUnitsPlayerObjects};
use crate::units::player_stats::EeUnitsPlayerStatistics;
use crate::world::map_fields::{EeUnitsMapFields, EeUnitsRtsMapFields};
use crate::world::player_fields::{EeUnitsPlayerFields, EeUnitsPlayerSaved, EeUnitsRtsPlayerFields};
use crate::world::stats_fields::{EeUnitsUnitClassUpgradeFields, EeUnitsUnitClassUpgradeLinks};
use crate::world::unit_class_fields::{EeUnitsUnitClassFields, EeUnitsUnitClassLinks};
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

ee_base::record_head! {
    /// `RTSUnit : UReferenceCounter, EeUnitsRtsUnitFields`.
    pub struct RtsUnitHead for "RTSUnit" {
        head { counter: UReferenceCounterHead }
        records { fields: EeUnitsRtsUnitFields }
    }
}

ee_base::record_head! {
    /// `EEUnit : RTSUnit, EeUnitsUnitFields` (RTSUnit has no members outside its record).
    pub struct UnitHead for "EEUnit" {
        head { rts: RtsUnitHead }
        records { fields: EeUnitsUnitFields }
    }
}

ee_base::record_head! {
    /// `EEComplexUnit : EEUnit, EeUnitsComplexUnitFields` (EEUnit has no members outside its record).
    pub struct ComplexUnitHead for "EEComplexUnit" {
        head { unit: UnitHead }
        records { fields: EeUnitsComplexUnitFields }
    }
}

/// `EeUnitsRtsUnitFields` in every unit object (`RTSUnit`, `EEUnit`, `EEComplexUnit`: RTSUnit is at offset 0).
pub const RTS_UNIT_FIELDS: usize = std::mem::offset_of!(RtsUnitHead, fields);
/// `EeUnitsUnitFields` in an `EEUnit` (or `EEComplexUnit`).
pub const UNIT_FIELDS: usize = std::mem::offset_of!(UnitHead, fields);
/// `EeUnitsComplexUnitFields` in an `EEComplexUnit`.
pub const COMPLEX_UNIT_FIELDS: usize = std::mem::offset_of!(ComplexUnitHead, fields);

/// A member of `EeUnitsComplexUnitFields` in an `EEComplexUnit` (`offset`: the member's `offset_of!` in the record).
pub const fn complex_member(offset: usize) -> u64 {
    (COMPLEX_UNIT_FIELDS + offset) as u64
}

ee_base::record_head! {
    /// `EEUnitClass : UReferenceCounter, EeUnitsUnitClassFields, EeUnitsUnitClassLinks`.
    pub struct UnitClassHead for "EEUnitClass" {
        head { counter: UReferenceCounterHead }
        records { fields: EeUnitsUnitClassFields, links: EeUnitsUnitClassLinks }
    }
}

ee_base::record_head! {
    /// `EEUnitClassUpgrade : EeUnitsUnitClassUpgradeLinks, EeUnitsUnitClassUpgradeFields` (no vtable since
    /// player/tech round 9).
    pub struct UnitClassUpgradeHead for "EEUnitClassUpgrade" {
        records { links: EeUnitsUnitClassUpgradeLinks, fields: EeUnitsUnitClassUpgradeFields }
    }
}

ee_base::record_head! {
    /// `EEPlayer : EeUnitsPlayerKind, EeUnitsRtsPlayerFields, EeUnitsPlayerSaved, EeUnitsPlayerFields,
    /// EeUnitsPlayerObjects, EeUnitsPlayerNames` (player/tech round 9: no vtable, its kind where the vtable pointer
    /// was), then its four members, each a record (player/tech round 8:
    /// `mUnitBuckets`, `mCivilization`, `mSavedGroups`, `mEvents`): the whole class, so `size_of::<PlayerHead>()` is
    /// `sizeof(EEPlayer)` ([`PLAYER_SIZE`], checked at start-up). Rust reads a player's records at these offsets
    /// (`PlayerView`, `objects_of`).
    pub struct PlayerHead for "EEPlayer" {
        records {
            kind: EeUnitsPlayerKind,
            rts: EeUnitsRtsPlayerFields,
            saved: EeUnitsPlayerSaved,
            fields: EeUnitsPlayerFields,
            objects: EeUnitsPlayerObjects,
            names: EeUnitsPlayerNames,
            buckets: EePlayerUnitBuckets,
            civilization: EeGameCivFields,
            statistics: EeUnitsPlayerStatistics,
            events: EeUnitsPlayerEventList,
        }
    }
}

impl Default for PlayerHead {
    /// a plain kind and default records (the test fakes embed a head at offset 0)
    fn default() -> Self {
        PlayerHead {
            kind: Default::default(),
            rts: Default::default(),
            saved: Default::default(),
            fields: Default::default(),
            objects: Default::default(),
            names: Default::default(),
            buckets: [Default::default(); crate::units::player_objects::EE_UNITS_PLAYER_UNIT_BUCKETS],
            civilization: Default::default(),
            statistics: Default::default(),
            events: Default::default(),
        }
    }
}

/// `sizeof(EEPlayer)` (the head is the whole class: EEWorldLayoutRegister checks it as the base "(size)").
pub const PLAYER_SIZE: usize = std::mem::size_of::<PlayerHead>();

ee_base::record_head! {
    /// `EEComputerPlayer : EEPlayer, EeCpFields, EeCpObjects` (player/tech round 8: its records' offsets are
    /// constants, no layout entry).
    pub struct ComputerPlayerHead for "EEComputerPlayer" {
        head { player: PlayerHead }
        records { fields: EeCpFields, objects: EeCpObjects }
    }
}

/// `EeCpFields` in an `EEComputerPlayer` (cp fields.rs `fields_of`).
pub const CP_FIELDS: usize = std::mem::offset_of!(ComputerPlayerHead, fields);
/// `EeCpObjects` in an `EEComputerPlayer` (cp objects.rs `objects_of`).
pub const CP_OBJECTS: usize = std::mem::offset_of!(ComputerPlayerHead, objects);

ee_base::record_head! {
    /// `EEMap : FSPersistent, EeUnitsRtsMapFields, EeUnitsMapFields` (the original's RTSMap folded in). The views read
    /// a map's records at these offsets (`MapView`).
    pub struct MapHead for "EEMap" {
        head { persistent: FSPersistentHead }
        records { rts: EeUnitsRtsMapFields, fields: EeUnitsMapFields }
    }
}

ee_base::record_head! {
    /// `EETechTreeNode : EeTechNodeFields` (no vtable).
    pub struct TechNodeHead for "EETechTreeNode" {
        records { fields: EeTechNodeFields }
    }
}

ee_base::record_head! {
    /// `EETechTree : EeTechTreeFields` (no vtable).
    pub struct TechTreeHead for "EETechTree" {
        records { fields: EeTechTreeFields }
    }
}

ee_base::record_head! {
    /// `EECalamity : FSRestorable, EeCalamityFields, EeCalamityLinks` (FSRestorable is its vtable pointer).
    pub struct CalamityHead for "EECalamity" {
        head { vptr: VTablePointer }
        records { fields: EeCalamityFields, links: EeCalamityLinks }
    }
}

ee_base::record_head! {
    /// `EEEnvironmentManager : FSPersistent, EeEnvironmentFields`.
    pub struct EnvironmentManagerHead for "EEEnvironmentManager" {
        head { persistent: FSPersistentHead }
        records { fields: EeEnvironmentFields }
    }
}

ee_base::record_head! {
    /// `EEGameState : TSLockable, EeGameStateFields`.
    pub struct GameStateHead for "EEGameState" {
        head { lockable: TSLockableHead }
        records { fields: EeGameStateFields }
    }
}

ee_base::record_head! {
    /// `EEGameOptions : EeAppOptionsFields` (no vtable).
    pub struct GameOptionsHead for "EEGameOptions" {
        records { fields: EeAppOptionsFields }
    }
}

ee_base::record_head! {
    /// `EEGameOptionsPlayer : EeAppOptionsPlayerFields` (no vtable).
    pub struct GameOptionsPlayerHead for "EEGameOptionsPlayer" {
        records { fields: EeAppOptionsPlayerFields }
    }
}

ee_base::record_head! {
    /// `EETerrainTable : EeDataTerrainFields, EeDataMediaUse` (virtual: a vtable first).
    pub struct TerrainTableHead for "EETerrainTable" {
        head { vptr: VTablePointer }
        records { fields: EeDataTerrainFields }
    }
}

ee_base::record_head! {
    /// `EEServer : NESynchronousServer, EeServerFields` (the server adds no member to its communications base).
    pub struct ServerHead for "EEServer" {
        head { comms: NESynchronousCommunicationsHead }
        records { fields: EeServerFields }
    }
}

ee_base::record_head! {
    /// `EEClient : NESynchronousClient, EeClientFields` (as the server).
    pub struct ClientHead for "EEClient" {
        head { comms: NESynchronousCommunicationsHead }
        records { fields: EeClientFields }
    }
}

ee_base::record_head! {
    /// `EEAreaEffect : EeAreaEffectCount, EeAreaEffectFields` (player/tech round 8: a Rust-owned object, no vtable;
    /// ee_game area_effect_store.rs makes and frees it as this head).
    pub struct AreaEffectHead for "EEAreaEffect" {
        records { count: EeAreaEffectCount, fields: EeAreaEffectFields }
    }
}

ee_base::record_head! {
    /// `EEAreaEffectTemplate : EeAreaEffectCount, EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks` (likewise).
    pub struct AreaEffectTemplateHead for "EEAreaEffectTemplate" {
        records { count: EeAreaEffectCount, fields: EeAreaEffectTemplateFields, links: EeAreaEffectTemplateLinks }
    }
}

/// Every head's record bases.
pub const HEADS: &[&[RecordBase]] = &[
    RtsUnitHead::BASES,
    UnitHead::BASES,
    ComplexUnitHead::BASES,
    UnitClassHead::BASES,
    UnitClassUpgradeHead::BASES,
    PlayerHead::BASES,
    &[RecordBase { class: "EEPlayer", record: "(size)", offset: PLAYER_SIZE }],
    ComputerPlayerHead::BASES,
    MapHead::BASES,
    TechNodeHead::BASES,
    TechTreeHead::BASES,
    CalamityHead::BASES,
    EnvironmentManagerHead::BASES,
    GameStateHead::BASES,
    GameOptionsHead::BASES,
    GameOptionsPlayerHead::BASES,
    TerrainTableHead::BASES,
    ServerHead::BASES,
    ClientHead::BASES,
    AreaEffectHead::BASES,
    AreaEffectTemplateHead::BASES,
];

/// The C++ hands its compiler's record bases (`EE_RECORD_BASE`, ee/EERecordBase.h) once at start-up: false, with each
/// difference on stderr, when one differs from its head's, a head lacks one or a head was not checked.
///
/// # Safety
/// `bases` points to `count` records with NUL-terminated names.
#[no_mangle]
pub unsafe extern "C" fn ee_world_record_bases_check(bases: *const EeRecordBase, count: usize) -> bool {
    // SAFETY: the caller's contract
    let cpp = unsafe { record_head::from_ffi(bases, count) };
    match record_head::check(&cpp, HEADS) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("EE-RECORD-BASES: {e}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_without_a_vtable_has_its_first_record_at_zero() {
        assert_eq!(TechNodeHead::BASES[0].offset, 0);
        assert_eq!(TechTreeHead::BASES[0].offset, 0);
        assert_eq!(RtsUnitHead::BASES[0].offset, 16, "after UReferenceCounter's vtable pointer and count");
        // player/tech round 9: the kind first, in the vtable pointer's 8 bytes
        assert_eq!(PlayerHead::BASES[0].offset, 0);
        assert_eq!(PlayerHead::BASES[1].offset, 8);
    }
}
