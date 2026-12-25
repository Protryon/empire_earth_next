//! `EEPlayer`'s pointer members (and, round 6, its two colours) as a Rust record ([`EeUnitsPlayerObjects`], the data
//! records pilot, player/tech round 5), after `EeUnitsRtsPlayerFields`, `EeUnitsPlayerSaved` and
//! `EeUnitsPlayerFields` (`world/player_fields.rs`).
//!
//! [`crate::world::Player`] owns every record. Resolve a player's handle in its world to read them.

use crate::game_ids::ResourceType;
use crate::ids::UnitHandle;
#[cfg(test)]
use crate::units::player_stats::Statistic;
use crate::wide_text::WideText;
use ee_base::math::types::GeColor;
use ee_base::ustring::{load_text, save_wide_text};

/// The saved (hot-key) groups: one per digit key and the extra ones (`groups`)
pub const EE_UNITS_PLAYER_HOT_KEY_GROUPS: usize = 20;
/// The air traffic controls, one per airport kind (`air_traffic`, indexed by a class's `air_traffic_type - 1`)
pub const EE_UNITS_PLAYER_AIR_TRAFFIC: usize = 4;

/// A player's owned narrow civilization filename. A missing record in an
/// unconstructed player ignores writes and consumes no file data.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CivilizationFile(Option<Vec<u8>>);

impl CivilizationFile {
    pub fn allocated() -> Self {
        Self(Some(Vec::new()))
    }

    /// Fresh standalone seats bypass the game's player allocation. Preserve
    /// a scenario's installed filename when the record already exists.
    pub(crate) fn ensure_allocated(&mut self) {
        self.0.get_or_insert_default();
    }

    pub fn assign_bytes(&mut self, bytes: &[u8]) {
        if let Some(text) = self.0.as_mut() {
            text.clear();
            text.extend_from_slice(bytes.split(|b| *b == 0).next().unwrap_or_default());
        }
    }

    /// A null filename ignores assignments. Keep it distinct from an empty
    /// allocated filename when moving a seat between simulations.
    pub fn bytes(&self) -> Option<&[u8]> {
        self.0.as_deref()
    }

    pub fn bytes_vec(&self) -> Vec<u8> {
        self.0.clone().unwrap_or_default()
    }

    pub fn load(&mut self, file: &mut dyn ee_base::fs::FsFile) -> ee_base::fs::Result<()> {
        let Some(text) = self.0.as_mut() else { return Ok(()) };
        load_text(file, text)
    }

    pub fn save(&self, file: &mut dyn ee_base::fs::FsWrite) -> ee_base::fs::Result<()> {
        let Some(text) = self.0.as_ref() else { return Ok(()) };
        save_wide_text(file, text)
    }
}

/// `EEPlayer`'s plain handle members.
#[derive(Clone, Debug, PartialEq)]
pub struct EeUnitsPlayerObjects {
    /// its units, linked through `RTSUnit::mNext` (`RTSPlayer::RemoveKilledUnits` fixes both ends)
    pub first_unit: Option<UnitHandle>,
    pub last_unit: Option<UnitHandle>,
    /// the saved (hot-key) groups, indexed by a byte
    pub groups: [Option<crate::ids::GroupId>; EE_UNITS_PLAYER_HOT_KEY_GROUPS],
    /// non-null for a computer player (its `EEComputerPlayer`), for a human player (itself; player/tech round 9:
    /// EEHumanPlayer is folded into EEPlayer)
    pub computer_player: Option<crate::ids::PlayerHandle>,
    pub human_player: Option<crate::ids::PlayerHandle>,
    /// the selection the messages act on, the selected group
    pub active_group: Option<crate::ids::GroupId>,
    pub selected_group: Option<crate::ids::GroupId>,
    /// the unit types its healing heals (`ComputeLoadDistance`)
    pub healed_unit_set: Option<crate::ids::UnitSetHandle>,
    /// the air traffic controls (atc.rs)
    pub air_traffic: [Option<crate::ids::AtcId>; EE_UNITS_PLAYER_AIR_TRAFFIC],
    /// its tech tree
    pub technologies: Option<crate::ids::TechTreeId>,
    /// the unit the interface views, and the selected one (referenced)
    pub viewed_unit: Option<UnitHandle>,
    pub selected_viewed_unit: Option<UnitHandle>,
    /// the player's colour (saved; `SetColor`), and its shade (0.6 of it): `GEColor`s, (1, 1, 1) as constructed
    pub color: GeColor,
    pub shade_color: GeColor,
    /// one stats object per unit class (`mUnitClassUpgrades[i]`, `EEUnitClassUpgrade*`; was a `std::vector`),
    /// resized by `Reset` and cleared on destroy.
    pub upgrades: Vec<Option<crate::ids::StatsHandle>>,
}

/// `GEColor()`: (1, 1, 1)
const WHITE: GeColor = GeColor { red: 1.0, green: 1.0, blue: 1.0 };

impl Default for EeUnitsPlayerObjects {
    /// every handle null, the colours white (the constructors' state before `Reset`)
    fn default() -> Self {
        EeUnitsPlayerObjects {
            first_unit: None,
            last_unit: None,
            groups: [None; EE_UNITS_PLAYER_HOT_KEY_GROUPS],
            computer_player: None,
            human_player: None,
            active_group: None,
            selected_group: None,
            healed_unit_set: None,
            air_traffic: [None; EE_UNITS_PLAYER_AIR_TRAFFIC],
            technologies: None,
            viewed_unit: None,
            selected_viewed_unit: None,
            color: WHITE,
            shade_color: WHITE,
            upgrades: Vec::new(),
        }
    }
}

/// `EEPlayer`'s strings (player/tech round 7).
#[repr(C)]
#[derive(Debug)]
pub struct EeUnitsPlayerNames {
    /// the player's name (saved; the chat log compares senders with it)
    pub name: WideText,
    /// the civilization file it plays (saved)
    pub civilization_file: CivilizationFile,
    /// a human player's own name ("" as made; was EEHumanPlayer's member: the network's player name)
    pub human_name: WideText,
}

impl Default for EeUnitsPlayerNames {
    /// null handles (no text: the test fakes' state; the constructors make the records)
    fn default() -> Self {
        EeUnitsPlayerNames {
            name: WideText::null(),
            civilization_file: CivilizationFile::default(),
            human_name: WideText::null(),
        }
    }
}

/// `RTSUnitBucket`: the first unit of the bucket's chain and its count.
#[derive(Clone, Copy, Debug, Default)]
pub struct EeRtsUnitBucket {
    pub first: Option<UnitHandle>,
    pub count: u32,
}

/// `EEPlayer::mUnitBuckets`: the units whose id & 0x7f is the bucket's index (a head's member type: one name).
pub type EePlayerUnitBuckets = [EeRtsUnitBucket; EE_UNITS_PLAYER_UNIT_BUCKETS];

/// The number of `EEPlayer::mUnitBuckets`.
pub const EE_UNITS_PLAYER_UNIT_BUCKETS: usize = 128;

/// Reset the series owned by this player without following the compatibility
/// pointer exported to the game.
pub(crate) fn clear_statistics(pl: &mut crate::world::Player) {
    pl.statistics.name.assign_str("");
    pl.statistics.end_time = 0;
    pl.stats_store.clear();
}

/// Debit a human directly. Return true when the caller should charge the
/// computer player's installed slot within the same world edit.
pub(crate) fn take_resource(pl: &mut crate::world::Player, resource: ResourceType, amount: i32) -> bool {
    if pl.objects.computer_player.is_some() {
        return true;
    }
    pl.saved.resource_caps[resource.index()] -= amount;
    false
}

/// Snapshot both names before either reentrant chat send can replace the roster.
#[must_use = "finish the refusal after chat delivery, including when no chat sink is installed"]
pub struct CivRefusal {
    draw: crate::world::game_hooks::PendingDraw,
    pub requester: Vec<u8>,
    pub local: Vec<u8>,
}

impl CivRefusal {
    /// Draw once after both chat messages. Only the requesting owner can
    /// complete this synchronization step. The integer result was discarded.
    pub fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let _ = self.draw.finish(owner, sim_world);
    }

    pub(crate) fn snapshot(
        world: &crate::World,
        requester: Option<crate::ids::PlayerHandle>,
        local: Option<crate::ids::PlayerHandle>,
    ) -> Self {
        let name = |handle: Option<crate::ids::PlayerHandle>| {
            world.player_by_handle(handle).map(|p| p.names.name.bytes_vec()).unwrap_or_default()
        };
        Self { draw: world.defer_gameplay_draw(), requester: name(requester), local: name(local) }
    }
}

/// Clearing the saved filename also refunds purchased upgrades.
pub fn assign_civ_file(pl: &mut crate::world::player::Player, file: &[u8]) {
    if file.is_empty() {
        let civ = &mut pl.civilization;
        crate::units::player_civ::civ_upgrades_clear(&mut civ.purchased_upgrades);
        civ.available_points = civ.max_points;
    }
    pl.names.civilization_file.assign_bytes(file);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::CivUpgrade;

    #[test]
    fn clearing_statistics_resets_the_owned_store_with_no_legacy_pointer() {
        let mut player = crate::world::Player::new();
        player.statistics.name = crate::wide_text::WideText::from_bytes(b"player");
        player.statistics.end_time = 12;
        player.stats_store.set(Statistic::UnitsKilled, 17, 5, crate::units::player_stats::Recording::On);
        assert_eq!(player.stats_store.last(Statistic::UnitsKilled), 17);
        clear_statistics(&mut player);
        assert_eq!(player.stats_store.last(Statistic::UnitsKilled), 0);
        assert_eq!(player.statistics.name.length(), 0);
        assert_eq!(player.statistics.end_time, 0);
    }

    #[test]
    fn only_the_human_resource_path_debits_before_dispatch() {
        let mut player = crate::world::Player::new();
        player.saved.resource_caps[2] = 43;
        assert!(!take_resource(&mut player, ResourceType::FOOD, 7));
        assert_eq!(player.saved.resource_caps[2], 36);
        player.objects.computer_player = Some(crate::ids::PlayerHandle::fixture(1));
        assert!(take_resource(&mut player, ResourceType::FOOD, 7));
        assert_eq!(player.saved.resource_caps[2], 36);
    }

    #[test]
    fn civilization_filename_saves_narrow_bytes_and_decodes_legacy_text_on_load() {
        #[derive(Default)]
        struct NameFile {
            size: u32,
            text: Vec<u8>,
        }
        impl ee_base::fs::FsWrite for NameFile {
            fn write_u32(&mut self, n: u32) -> ee_base::fs::Result<()> {
                self.size = n;
                Ok(())
            }
            fn write_bytes(&mut self, data: &[u8]) -> ee_base::fs::Result<usize> {
                self.text = data.to_vec();
                Ok(data.len())
            }
        }
        impl ee_base::fs::FsFile for NameFile {
            fn read_u32(&mut self) -> ee_base::fs::Result<u32> {
                Ok(self.size)
            }
            fn read_bytes(&mut self, out: &mut [u8]) -> ee_base::fs::Result<usize> {
                out[..self.text.len()].copy_from_slice(&self.text);
                Ok(self.text.len())
            }
        }
        let mut file = NameFile::default();
        let mut name = CivilizationFile::default();
        name.assign_bytes(b"ignored");
        assert_eq!(name.save(&mut file), Ok(()));
        assert_eq!(file.size, 0);
        name.ensure_allocated();
        name.assign_bytes(b"a\xff\0ignored");
        name.ensure_allocated();
        assert_eq!(name.save(&mut file), Ok(()));
        assert_eq!(file.size, 3);
        assert_eq!(file.text, b"a\xff\0");
        name.assign_bytes(b"other");
        assert_eq!(name.load(&mut file), Ok(()));
        // Invalid UTF-8 is decoded as Windows-1252 on load.
        assert_eq!(name.bytes_vec(), "aÿ".as_bytes());
        file.text.pop();
        assert!(name.load(&mut file).is_err());
        assert!(name.bytes_vec().is_empty());
    }

    #[test]
    fn clearing_the_civilization_refunds_purchased_upgrades_only() {
        let mut player = crate::world::player::Player::default();
        player.civilization.max_points = 100;
        player.civilization.available_points = 40;
        player.civilization.purchased_upgrades.push(CivUpgrade::new(0, 10));
        player.civilization.deferred_upgrades.push(CivUpgrade::new(0, 11));
        assign_civ_file(&mut player, b"new.civ");
        assert_eq!(player.civilization.available_points, 40);
        assert_eq!(player.civilization.purchased_upgrades.as_slice(), &[CivUpgrade::new(0, 10)]);
        assign_civ_file(&mut player, b"");
        assert_eq!(player.civilization.available_points, 100);
        assert_eq!(player.civilization.purchased_upgrades.count, 0);
        assert!(player.civilization.purchased_upgrades.as_slice().is_empty());
        assert_eq!(player.civilization.deferred_upgrades.as_slice(), &[CivUpgrade::new(0, 11)]);
    }

    #[test]
    fn refusal_draws_from_the_requesting_session_after_chat_callbacks() {
        let mut game = crate::World::new();
        let mut requester = Box::<crate::world::Player>::default();
        requester.names.name = WideText::new();
        requester.names.name.assign_bytes(b"requester");
        let remote = game.register_unplaced_player(requester);
        let mut local = Box::<crate::world::Player>::default();
        local.names.name = WideText::new();
        local.names.name.assign_bytes(b"local");
        let current = game.register_unplaced_player(local);
        use crate::world::game_hooks::WorldStore;
        game.restore_gameplay_seed(43);
        let owner = WorldStore::new(game);
        let snapshot = owner.inspect(|w| CivRefusal::snapshot(w, Some(remote), Some(current)));
        let replacement = WorldStore::default();
        replacement.update(|w| w.restore_gameplay_seed(72));
        assert_eq!(snapshot.requester, b"requester");
        assert_eq!(snapshot.local, b"local");
        assert_eq!(owner.inspect(crate::World::gameplay_seed), 43);
        // Delivery can publish another store and draw on the original one.
        assert!(owner.update(|w| w.try_gameplay_draw().is_ok()));
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| snapshot.finish(&owner, world));
        let mut expected = ee_base::random::URandom::new(43);
        expected.next_in_series();
        let seed = expected.next_in_series();
        assert_eq!(owner.inspect(crate::World::gameplay_seed), seed);
        let stale = owner.inspect(|w| CivRefusal::snapshot(w, Some(remote), Some(current)));
        (&replacement as &dyn crate::world::game_hooks::GameWorld).update(|world| stale.finish(&replacement, world));
        assert_eq!(owner.inspect(crate::World::gameplay_seed), seed);
        assert_eq!(replacement.inspect(crate::World::gameplay_seed), 72);
    }

    #[test]
    fn default_player_objects_have_white_colors() {
        let o = EeUnitsPlayerObjects::default();
        assert_eq!(o.color, WHITE);
        assert_eq!(o.shade_color, WHITE);
        assert!(o.first_unit.is_none());
        assert!(o.computer_player.is_none());
    }
}
