//! A player's civilization record (`EECivilization`, which `EEPlayer` holds as `mCivilization`; player/tech round 8).
//! The class derives from [`EeGameCivFields`] and adds nothing: its two upgrade lists (were two
//! `std::vector<EECivUpgrade>`) are Rust-owned arrays ([`EeCivUpgradeList`]), its name a [`WideText`]. The bodies
//! are ee_game civilization.rs's; the lists' storage is here, freed by the class's destructor
//! ([`ee_civ_free`]).

use crate::wide_text::WideText;

/// `EECivPowersManager::HasPower(player, id)`: one of the player's purchased upgrades gives the power.
pub fn has_power(data: &ee_data::tables::SimulationData, player: &crate::world::Player, id: i32) -> bool {
    crate::tech::civ::has_power(&data.rules, player.civilization.mPurchasedUpgrades.as_slice(), id)
}

pub(super) fn has_power_in(world: &crate::World, player: impl Into<super::player::PlayerLookup>, id: i32) -> bool {
    super::player::with_player_in(world, player, |pl| has_power(world.data(), pl, id)).unwrap_or(false)
}

#[cfg(test)]
pub(super) fn grant_for_test(world: &mut crate::World, player: crate::ids::PlayerHandle, power: i32) {
    use ee_data::generated::rules_gen::{CivApply, CivAttribute, K_CIV_STAT_POWER};
    let attribute = CivAttribute {
        level: power,
        applies: vec![CivApply {
            stat: K_CIV_STAT_POWER,
            power: power - crate::tech::civ::POWER_FIRST,
            ..Default::default()
        }],
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut world.data).rules.civ_builder.attributes.insert(0, attribute);
    let upgrade = crate::tech::civ::make_upgrade(2, power as u32);
    world.player_by_handle_mut(player).unwrap().civilization.mPurchasedUpgrades.push(upgrade);
}

/// `gWorld.GetGameVariant()->GetFactor(kind)`: the factor of the first (set, factor) pair whose unit set holds the
/// type, else 0.
pub fn variant_factor(world: &crate::World, unit_type: u32) -> f32 {
    let Some(v) = crate::world::view::game_variant(world) else {
        assert!(crate::world::WorldView::from_world(world).is_none(), "active world game variant");
        return 0.0;
    };
    crate::app::unit_sets::variant_factor(world.unit_classes(), unit_type, &v.mSets, &v.mFactors)
}

/// A civilization's upgrade list: its elements and count.
#[allow(non_snake_case)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeCivUpgradeList {
    items: Vec<u32>,
    pub mCount: usize,
}

impl EeCivUpgradeList {
    /// The upgrades in order.
    pub fn as_slice(&self) -> &[u32] {
        &self.items
    }

    /// Native and portable loads both require definitions for future
    /// power queries and replays after a class reset.
    pub(super) fn known_in(&self, world: &crate::World) -> bool {
        use crate::tech::civ::{find_attribute, level_powers, LEVEL_BITS, LEVEL_MASK};
        let tables = world.tech().civ_tables();
        let rules = &world.data().rules;
        self.items.iter().all(|&upgrade| {
            let level = upgrade & LEVEL_MASK;
            level != 0
                && level <= tables.level_count(upgrade >> LEVEL_BITS)
                && find_attribute(rules, level as i32).is_some()
                && level_powers(rules, level).all(|power| tables.power(power).is_some())
        })
    }

    /// `push_back`.
    pub fn push(&mut self, upgrade: u32) {
        self.items.push(upgrade);
        self.mCount = self.items.len();
    }

    /// `clear()` (the buffer kept, as the vector's).
    pub fn clear(&mut self) {
        self.items.clear();
        self.mCount = 0;
    }

    /// The buffer freed (the destructor's).
    pub fn free(&mut self) {
        self.items = Vec::new();
        self.mCount = 0;
    }
}

/// `EECivilization`'s members (their C++ names).
#[allow(non_snake_case)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EeGameCivFields {
    /// the bought upgrades (saved)
    pub mPurchasedUpgrades: EeCivUpgradeList,
    /// the bought upgrades of the deferred kind a loaded game applies at its first tick (`Reapply`, `ApplyDeferred`)
    pub mDeferredUpgrades: EeCivUpgradeList,
    /// the civilization's name (saved)
    pub mName: WideText,
    /// the points left to spend (`unsigned long`: they wrap as the C++'s did)
    pub mAvailablePoints: u32,
    pub mMaxPoints: u32,
    pub mNoPointsAdded: bool,
    pub mUnchanged: bool,
    /// the units a mod's traits put in the place of others, in their order (saved)
    pub mReplacedUnits: Vec<crate::tech::traits::ReplacedUnit>,
}

impl EeGameCivFields {
    /// `Load`: the purchased upgrades, the points, the flags and the name (before 0.216 a narrow one); the first read
    /// error.
    pub(crate) fn load(&mut self, major: u32, minor: u32, f: &mut impl ee_base::fs::FileIo) -> ee_base::fs::Result<()> {
        let count = f.read_u32()?;
        for _ in 0..count {
            let value = f.read_u32()?;
            self.mPurchasedUpgrades.push(value);
        }
        self.mAvailablePoints = f.read_u32()?;
        self.mMaxPoints = f.read_u32()?;
        self.mNoPointsAdded = f.read_bool()?;
        self.mUnchanged = f.read_bool()?;
        if major == 0 && minor < 0xd8 {
            let mut old = ee_base::ustring::ByteText::new();
            let r = old.load(f);
            self.mName.assign_bytes(old.bytes());
            r?;
        } else {
            self.mName.load(f)?;
        }
        if crate::save_versions::EESaveHasReplacedUnits(major, minor) {
            for _ in 0..f.read_u32()? {
                let (old, new) = (f.read_i32()?, f.read_i32()?);
                self.mReplacedUnits.push(crate::tech::traits::ReplacedUnit { old, new });
            }
        }
        Ok(())
    }

    /// `Save`: as `Load`, stopping at the first failed upgrade write; the first write error.
    pub(crate) fn save(&self, f: &mut impl ee_base::fs::FileIo) -> ee_base::fs::Result<()> {
        let list = self.mPurchasedUpgrades.as_slice();
        f.write_u32(list.len() as u32)?;
        for &u in list {
            f.write_u32(u)?;
        }
        f.write_u32(self.mAvailablePoints)?;
        f.write_u32(self.mMaxPoints)?;
        f.write_bool(self.mNoPointsAdded)?;
        f.write_bool(self.mUnchanged)?;
        self.mName.save(f)?;
        f.write_u32(self.mReplacedUnits.len() as u32)?;
        for unit in &self.mReplacedUnits {
            f.write_i32(unit.old)?;
            f.write_i32(unit.new)?;
        }
        Ok(())
    }
}

impl Default for EeGameCivFields {
    /// empty lists, a null name handle (no text: the test fakes' state; the constructors make the record)
    fn default() -> Self {
        EeGameCivFields {
            mPurchasedUpgrades: EeCivUpgradeList::default(),
            mDeferredUpgrades: EeCivUpgradeList::default(),
            mName: WideText::null(),
            mAvailablePoints: 0,
            mMaxPoints: 0,
            mNoPointsAdded: false,
            mUnchanged: false,
            mReplacedUnits: Vec::new(),
        }
    }
}

/// `mList.clear()` (the C++'s clears: the builder's, the editor's).
pub fn ee_civ_upgrades_clear(list: &mut EeCivUpgradeList) {
    list.clear();
}

/// `~EECivilization()`'s: the two lists' buffers freed (the name is the handle's destructor's).
pub fn ee_civ_free(civilization: &mut EeGameCivFields) {
    civilization.mPurchasedUpgrades.free();
    civilization.mDeferredUpgrades.free();
    civilization.mReplacedUnits = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civilization_round_trip_keeps_points_flags_name_and_upgrade_order() {
        use ee_base::fs::{spec::MemoryFile, GameFile, MemoryBuffer};
        let mut data = MemoryFile::new(MemoryBuffer::new(64, true, 1));
        let mut civ = EeGameCivFields {
            mName: WideText::new(),
            mAvailablePoints: u32::MAX,
            mMaxPoints: 31,
            mUnchanged: true,
            ..Default::default()
        };
        civ.mPurchasedUpgrades.push(0x10017);
        civ.mPurchasedUpgrades.push(0x30001);
        civ.mName.assign_bytes(b"Rome");
        civ.mReplacedUnits.push(crate::tech::traits::ReplacedUnit { old: 27, new: 412 });
        let file = GameFile::of_memory(&mut data);
        assert_eq!(civ.save(file), Ok(()));
        assert_eq!(file.as_file_mut().set_position(0, 0, false), Ok(()));
        let mut loaded = EeGameCivFields { mName: WideText::new(), ..Default::default() };
        let (major, minor) = crate::save_versions::CURRENT;
        assert_eq!(loaded.load(major, minor, file), Ok(()));
        assert_eq!(loaded.mReplacedUnits, civ.mReplacedUnits);
        // an older file ends with the name
        assert_eq!(file.as_file_mut().set_position(0, 0, false), Ok(()));
        let mut older = EeGameCivFields { mName: WideText::new(), ..Default::default() };
        assert_eq!(older.load(0, 295, file), Ok(()));
        assert!(older.mReplacedUnits.is_empty() && older.mName.bytes() == b"Rome");
        assert_eq!(loaded.mPurchasedUpgrades.as_slice(), &[0x10017, 0x30001]);
        assert_eq!((loaded.mAvailablePoints, loaded.mMaxPoints), (u32::MAX, 31));
        assert!(loaded.mUnchanged && !loaded.mNoPointsAdded);
        assert_eq!(loaded.mName.bytes(), civ.mName.bytes());
    }

    #[test]
    fn a_list_keeps_its_upgrades_and_frees_its_buffer() {
        let mut l = EeCivUpgradeList::default();
        assert!(l.as_slice().is_empty());
        l.push(7);
        l.push(0x30001);
        assert_eq!(l.as_slice(), &[7, 0x30001]);
        assert_eq!(l.mCount, 2);
        l.clear();
        assert!(l.as_slice().is_empty() && l.mCount == 0);
        l.push(3);
        assert_eq!(l.as_slice(), &[3]);
        l.free();
        assert!(l.as_slice().is_empty() && l.mCount == 0);
    }
}
