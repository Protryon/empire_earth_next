//! A player's civilization record (`EECivilization`, which `EEPlayer` holds as `mCivilization`; player/tech round 8).
//! The class derives from [`EeGameCivFields`] and adds nothing: its two upgrade lists (were two
//! `std::vector<EECivUpgrade>`) are Rust-owned arrays ([`EeCivUpgradeList`]), its name a [`WideText`]. The bodies
//! are ee_game civilization.rs's; the lists' storage is here, freed by the class's destructor
//! ([`civ_free`]).

use crate::ids::{CivPower, CivUpgrade, ClassId};
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::wide_text::WideText;

/// `EECivPowersManager::HasPower(player, id)`: one of the player's purchased upgrades gives the power.
pub fn has_power(data: &ee_data::tables::SimulationData, player: &crate::world::Player, power: CivPower) -> bool {
    crate::tech::civ::has_power(&data.rules, player.civilization.purchased_upgrades.as_slice(), power)
}

pub(super) fn has_power_in(
    world: &crate::World,
    player: impl Into<super::player::PlayerLookup>,
    power: CivPower,
) -> bool {
    super::player::with_player_in(world, player, |pl| has_power(world.data(), pl, power)).unwrap_or(false)
}

#[cfg(test)]
pub(super) fn grant_for_test(world: &mut crate::World, player: crate::ids::PlayerHandle, power: CivPower) {
    use ee_data::generated::rules_gen::{CivApply, CivAttribute, K_CIV_STAT_POWER};
    let attribute = CivAttribute {
        level: power.raw(),
        applies: vec![CivApply { stat: K_CIV_STAT_POWER, power: power.row(), ..Default::default() }],
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut world.data).rules.civ_builder.attributes.insert(0, attribute);
    let upgrade = CivUpgrade::new(2, power.raw() as u32);
    world.player_by_handle_mut(player).unwrap().civilization.purchased_upgrades.push(upgrade);
}

/// `gWorld.GetGameVariant()->GetFactor(kind)`: the factor of the first (set, factor) pair whose unit set holds the
/// type, else 0.
pub fn variant_factor(world: &crate::World, unit_type: ClassId) -> f32 {
    let Some(v) = crate::world::view::game_variant(world) else {
        assert!(crate::world::WorldView::from_world(world).is_none(), "active world game variant");
        return 0.0;
    };
    crate::app::unit_sets::variant_factor(world.unit_classes(), unit_type, &v.sets, &v.factors)
}

/// A civilization's upgrade list: its elements and count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeCivUpgradeList {
    items: Vec<CivUpgrade>,
    pub count: usize,
}

impl EeCivUpgradeList {
    /// The upgrades in order.
    pub fn as_slice(&self) -> &[CivUpgrade] {
        &self.items
    }

    /// Native and portable loads both require definitions for future
    /// power queries and replays after a class reset.
    pub(super) fn known_in(&self, world: &crate::World) -> bool {
        use crate::tech::civ::{find_attribute, level_powers};
        let tables = world.tech().civ_tables();
        let rules = &world.data().rules;
        self.items.iter().all(|&upgrade| {
            let level = upgrade.level();
            level != 0
                && level <= tables.level_count(upgrade.category())
                && find_attribute(rules, level as i32).is_some()
                && level_powers(rules, level).all(|power| tables.power(power).is_some())
        })
    }

    /// `push_back`.
    pub fn push(&mut self, upgrade: CivUpgrade) {
        self.items.push(upgrade);
        self.count = self.items.len();
    }

    /// `clear()` (the buffer kept, as the vector's).
    pub fn clear(&mut self) {
        self.items.clear();
        self.count = 0;
    }

    /// The buffer freed (the destructor's).
    pub fn free(&mut self) {
        self.items = Vec::new();
        self.count = 0;
    }
}

/// `EECivilization`'s members (their C++ names).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EeGameCivFields {
    /// the bought upgrades (saved)
    pub purchased_upgrades: EeCivUpgradeList,
    /// the bought upgrades of the deferred kind a loaded game applies at its first tick (`Reapply`, `ApplyDeferred`)
    pub deferred_upgrades: EeCivUpgradeList,
    /// the civilization's name (saved)
    pub name: WideText,
    /// the points left to spend (`unsigned long`: they wrap as the C++'s did)
    pub available_points: u32,
    pub max_points: u32,
    pub no_points_added: bool,
    pub unchanged: bool,
    /// the units a mod's traits put in the place of others, in their order (saved)
    pub replaced_units: Vec<crate::tech::traits::ReplacedUnit>,
}

impl EeGameCivFields {
    /// `Load`: the purchased upgrades, the points, the flags and the name (before 0.216 a narrow one); the first read
    /// error.
    pub(crate) fn load(&mut self, major: u32, minor: u32, f: &mut impl ee_base::fs::FileIo) -> ee_base::fs::Result<()> {
        let count = f.read_u32()?;
        for _ in 0..count {
            let upgrade = CivUpgrade::from_record(f.read_u32()?);
            self.purchased_upgrades.push(upgrade);
        }
        self.available_points = f.read_u32()?;
        self.max_points = f.read_u32()?;
        self.no_points_added = f.read_bool()?;
        self.unchanged = f.read_bool()?;
        if major == 0 && minor < 0xd8 {
            let mut old = ee_base::ustring::ByteText::new();
            let r = old.load(f);
            self.name.assign_bytes(old.bytes());
            r?;
        } else {
            self.name.load(f)?;
        }
        if SaveVersion::new(major, minor).has(SaveFeature::ReplacedUnits) {
            for _ in 0..f.read_u32()? {
                let (old, new) = (f.read_i32()?, f.read_i32()?);
                self.replaced_units.extend(crate::tech::traits::ReplacedUnit::from_numbers(old, new));
            }
        }
        Ok(())
    }

    /// `Save`: as `Load`, stopping at the first failed upgrade write; the first write error.
    pub(crate) fn save(&self, f: &mut impl ee_base::fs::FileIo) -> ee_base::fs::Result<()> {
        let list = self.purchased_upgrades.as_slice();
        f.write_u32(list.len() as u32)?;
        for &u in list {
            f.write_u32(u.to_record())?;
        }
        f.write_u32(self.available_points)?;
        f.write_u32(self.max_points)?;
        f.write_bool(self.no_points_added)?;
        f.write_bool(self.unchanged)?;
        self.name.save(f)?;
        f.write_u32(self.replaced_units.len() as u32)?;
        for unit in &self.replaced_units {
            f.write_i32(unit.old.raw().into())?;
            f.write_i32(unit.new.raw().into())?;
        }
        Ok(())
    }
}

impl Default for EeGameCivFields {
    /// empty lists, a null name handle (no text: the test fakes' state; the constructors make the record)
    fn default() -> Self {
        EeGameCivFields {
            purchased_upgrades: EeCivUpgradeList::default(),
            deferred_upgrades: EeCivUpgradeList::default(),
            name: WideText::null(),
            available_points: 0,
            max_points: 0,
            no_points_added: false,
            unchanged: false,
            replaced_units: Vec::new(),
        }
    }
}

/// `mList.clear()` (the C++'s clears: the builder's, the editor's).
pub fn civ_upgrades_clear(list: &mut EeCivUpgradeList) {
    list.clear();
}

/// `~EECivilization()`'s: the two lists' buffers freed (the name is the handle's destructor's).
pub fn civ_free(civilization: &mut EeGameCivFields) {
    civilization.purchased_upgrades.free();
    civilization.deferred_upgrades.free();
    civilization.replaced_units = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civilization_round_trip_keeps_points_flags_name_and_upgrade_order() {
        use ee_base::fs::{spec::MemoryFile, GameFile, MemoryBuffer};
        let mut data = MemoryFile::new(MemoryBuffer::new(64, true, 1));
        let mut civ = EeGameCivFields {
            name: WideText::new(),
            available_points: u32::MAX,
            max_points: 31,
            unchanged: true,
            ..Default::default()
        };
        civ.purchased_upgrades.push(CivUpgrade::new(1, 0x17));
        civ.purchased_upgrades.push(CivUpgrade::new(3, 1));
        civ.name.assign_bytes(b"Rome");
        civ.replaced_units.push(crate::tech::traits::ReplacedUnit::from_numbers(27, 412).unwrap());
        let file = GameFile::of_memory(&mut data);
        assert_eq!(civ.save(file), Ok(()));
        assert_eq!(file.as_file_mut().set_position(0, 0, false), Ok(()));
        let mut loaded = EeGameCivFields { name: WideText::new(), ..Default::default() };
        let (major, minor) = crate::save_versions::CURRENT;
        assert_eq!(loaded.load(major, minor, file), Ok(()));
        assert_eq!(loaded.replaced_units, civ.replaced_units);
        // an older file ends with the name
        assert_eq!(file.as_file_mut().set_position(0, 0, false), Ok(()));
        let mut older = EeGameCivFields { name: WideText::new(), ..Default::default() };
        assert_eq!(older.load(0, 295, file), Ok(()));
        assert!(older.replaced_units.is_empty() && older.name.bytes() == b"Rome");
        assert_eq!(loaded.purchased_upgrades.as_slice(), &[CivUpgrade::new(1, 0x17), CivUpgrade::new(3, 1)]);
        assert_eq!((loaded.available_points, loaded.max_points), (u32::MAX, 31));
        assert!(loaded.unchanged && !loaded.no_points_added);
        assert_eq!(loaded.name.bytes(), civ.name.bytes());
    }

    #[test]
    fn a_list_keeps_its_upgrades_and_frees_its_buffer() {
        let mut l = EeCivUpgradeList::default();
        assert!(l.as_slice().is_empty());
        l.push(CivUpgrade::new(0, 7));
        l.push(CivUpgrade::new(3, 1));
        assert_eq!(l.as_slice(), &[CivUpgrade::new(0, 7), CivUpgrade::new(3, 1)]);
        assert_eq!(l.count, 2);
        l.clear();
        assert!(l.as_slice().is_empty() && l.count == 0);
        l.push(CivUpgrade::new(0, 3));
        assert_eq!(l.as_slice(), &[CivUpgrade::new(0, 3)]);
        l.free();
        assert!(l.as_slice().is_empty() && l.count == 0);
    }
}
