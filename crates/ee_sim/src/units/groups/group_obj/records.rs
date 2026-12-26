//! What the walks over a group read of its units and its player.

use super::*;

/// What the bodies read of a unit (an `EEComplexUnit`, its class and its stats; zeros for 0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroupUnit {
    pub id: u32,
    pub hit_points: i64,
    pub valid: bool,
    pub has_tile: bool,
    /// `tile_node != NULL` (on the map's tile lists)
    pub has_tile_node: bool,
    pub resource_amount: i64,
    /// The tile, `None` off the map.
    pub tile: Option<(i64, i64)>,
    pub location: [f32; 3],
    pub disabled: bool,
    pub built: bool,
    pub container: Option<UnitHandle>,
    pub player: Option<PlayerHandle>,
    pub complex: Option<UnitHandle>,
    pub active_group: Option<GroupId>,
    pub class: Option<UnitClassHandle>,
    pub unit_type: ClassId,
    pub kind_flags: UnitKinds,
    pub category: Option<EEUnitCategory>,
    pub land_building: bool,
    pub domains: Domains,
    pub melee: bool,
    pub set_roles: Option<Roles>,
    pub stats: Option<crate::ids::StatsHandle>,
    pub max_hit_points: i64,
    pub range: f32,
    pub scale: f32,
    pub attack: f32,
    pub max_velocity: f32,
    pub ae_templates: [AreaEffectId; 4],
    pub ae_scale: f32,
}

impl GroupUnit {
    /// The tile for what measures from it, far from everything off the map.
    pub(in crate::units) fn tile_or_far(&self) -> (i64, i64) {
        let far = i64::from(crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP);
        self.tile.unwrap_or((far, far))
    }
}

/// A formation in the save of an active group.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SavedFormation {
    /// `None` for a number of the save that names no formation.
    pub kind: Option<FormationKind>,
    pub orientation: [f32; 16],
    pub center: [f32; 3],
    pub heading: f32,
    pub b5c: bool,
}

/// Fixed slots read together before callbacks begin. The running, pending and
/// finished lists have independent lifetimes and are read at their point of use.
#[derive(Default)]
pub struct PlayerGroupSlots {
    pub active: Option<GroupId>,
    pub selected: Option<GroupId>,
    pub hot_keys: [Option<GroupId>; crate::units::player_objects::EE_UNITS_PLAYER_HOT_KEY_GROUPS],
}

/// The local and network selections, without copying every hot-key slot.
#[derive(Default, Clone, Copy)]
pub struct SelectionPair {
    pub active: Option<GroupId>,
    pub selected: Option<GroupId>,
}

/// Resolve the slot at the start of its edit, after any preceding
/// group releases or selection notifications have run.
#[derive(Clone, Copy)]
pub enum GroupSource {
    Known(GroupId),
    Active(PlayerHandle),
    Saved { player: PlayerHandle, index: i64 },
}

impl GroupSource {
    pub(in crate::units) fn resolve(self, records: &impl GroupRecords) -> Option<GroupId> {
        match self {
            Self::Known(group) => Some(group),
            Self::Active(player) => records.selection_pair(player).active,
            Self::Saved { player, index } => records.saved_group_at(player, index),
        }
    }
}

impl PlayerGroupSlots {
    pub(super) fn in_order(self) -> impl Iterator<Item = Option<GroupId>> {
        [self.active, self.selected].into_iter().chain(self.hot_keys)
    }

    /// The saved game stores the last matching slot, or -1 when none matched.
    pub(super) fn saved_index(&self, link: HotKeyLink) -> u32 {
        let HotKeyLink::Group(group) = link else { return u32::MAX };
        self.hot_keys.iter().rposition(|&g| g == Some(group)).map_or(u32::MAX, |i| i as u32)
    }
}

/// Projection of one fixed member list at successive path centres.
pub trait PathLayout {
    fn positions(&self, center: [f32; 3]) -> Vec<[f32; 3]>;
    fn radius(&self, index: usize) -> f32;
}

/// Only immutable data can be inspected together. Release all records before
/// changing membership, dispatching commands or refreshing an upgrade.
pub trait GroupRecords {
    fn player_id(&self, player: impl PlayerKey) -> crate::ids::PlayerId;
    /// Compute accepted positions while the source units still belong to this selection.
    fn fill_members(&self, player: impl PlayerKey, ids: &[u32], slot: i64) -> crate::units::ffi::SelectedMembers;
    type Layout<'a>: PathLayout;
    fn path_layout<'a>(&self, formation: FormationHandle, units: &'a [UnitHandle]) -> Self::Layout<'a>;
    /// Resolve a player-local world ID, preserving the high player byte.
    fn member_by_id(&self, id: u32) -> Option<UnitHandle>;
    /// Look up the exact player's bucket, including when staged during loading.
    fn player_unit(&self, player: impl PlayerKey, id: u32) -> Option<UnitHandle>;
    fn is_complex(&self, unit: impl UnitHandleKey) -> bool;
    fn complex_by_id(&self, id: u32) -> Option<UnitHandle> {
        let unit = self.member_by_id(id)?;
        self.is_complex(unit).then_some(unit)
    }
    fn path_member(&self, id: u32) -> Option<UnitHandle> {
        let unit = self.complex_by_id(id)?;
        let facts = self.snapshot(unit);
        (facts.hit_points > 0 && !facts.disabled && facts.has_tile).then_some(unit)
    }
    fn snapshot(&self, unit: impl UnitHandleKey) -> GroupUnit;
    fn keeps(&self, test: u32, unit: impl UnitHandleKey) -> bool;
    /// Published player handles in save order, including zero for an empty slot.
    fn world_players(&self) -> Vec<Option<PlayerHandle>>;
    fn player_groups(&self, player: impl PlayerKey, list: GroupList) -> &[GroupId];
    fn player_group_slots(&self, player: impl PlayerKey) -> PlayerGroupSlots;
    /// `mUnitClass->GetTerrainFlags(unit, flags)`
    fn terrain_flags(&self, unit: impl UnitHandleKey) -> [u8; 17];
    /// `gContinentManager.GetContinentID(unit)`
    fn continent_of(&self, unit: impl UnitHandleKey) -> u16;
    /// `gContinentManager.GetContinent(tile, kAIPathNonSpace)`
    fn continent_at(&self, x: i64, y: i64) -> u16;
    /// `gContinentManager.GetPathSubSectorAt(x, y)->GetLocation()`
    fn subsector_at(&self, x: i64, y: i64) -> (i64, i64);
    /// `gContinentManager.GetPathAreaIDAt(x, y)`
    fn path_area_at(&self, x: i64, y: i64) -> u16;
    /// as `path_area_at` when the tile is on the map (`< gMapWidth`, `< gMapHeight` unsigned), else None
    fn slot_area_at(&self, x: i64, y: i64) -> Option<u16>;
    /// the player's units from `first_unit` by `next` (`EEUnit*`)
    fn player_units(&self, player: impl PlayerKey) -> Vec<UnitHandle>;
    fn selection_pair(&self, player: impl PlayerKey) -> SelectionPair;
    fn viewed_unit(&self, player: impl PlayerKey) -> Option<UnitHandle>;
    fn saved_group_at(&self, player: impl PlayerKey, index: i64) -> Option<GroupId>;
    fn current_selection(&self) -> Option<(PlayerHandle, Option<GroupId>)>;
    /// None for no area effect, or one that the data does not have
    fn area_effect_radius(&self, template: AreaEffectId) -> Option<f32>;
}
