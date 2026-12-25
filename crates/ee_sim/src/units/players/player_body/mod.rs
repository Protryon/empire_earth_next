//! `EEPlayer`'s bodies over its members (the groups lane, round 2; were EEPlayer.cpp): the destructor, `Reset`,
//! `Clear`, `RepairPointers`, `ExecuteSelectionMessage`, `SetSelectedViewedUnit`, `UnitsSwapped`, `UnselectAllUnits`,
//! `ClearSavedGroup`, `RestorePatrols`, `KillStrandedUnits`. Group and selection operations share their original
//! sequencing with the other player actions exposed by [`PlayerBodyHost`].

mod construction;
mod map_rules;
mod patrols;
mod repair;
mod selection;

use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{HerdHandle, PatrolGroupId, PlayerHandle, PlayerId, TownHandle, UnitHandle};
use crate::rmap::kinds::MapCharacteristics;
use crate::save_versions::SaveVersion;
use crate::unit_ids::EEUnitActionID;
use crate::units::group_obj::{self as go, GroupHost, GroupRecords};
use crate::units::player_areas::{AreaKind, OwnedArea};
use crate::units::player_lists::{EeUnitsPlayerLists, HeldUnits, PlayerListSwap};
use crate::units::selection::{self as sel, SelectionHost};
use ee_data::known;

pub(super) use construction::finish_editor_reset;
#[cfg(test)]
use construction::prepare_controller;
use construction::{FinishReset, RegisterPlayer, ReleaseAsset, ResetTarget, RetireAssets, RetirePlayer};
pub use construction::{InstallPlayer, NewKind, StagePlayer, StartingResources, TreeBinding};
pub(super) use map_rules::repair_town_techs;
use map_rules::restore_town_techs;
pub use map_rules::MapRestrictions;
#[cfg(test)]
pub(super) use map_rules::{Dock, MapRules};
pub(crate) use patrols::nearest_patrol;
pub use patrols::restore_patrols;
#[cfg(test)]
use patrols::{repatrol_target, PatrolAction, PatrolPhase, PatrolRestore, PatrolTarget};
#[cfg(test)]
use repair::restore_old_off_map;
use repair::LinkPhase;
pub(super) use repair::{begin_repair, PlayerRepair, RepairCallback};
#[cfg(test)]
pub(super) use repair::{RepairRecords, Routes};
pub use repair::{RosterRepair, TrafficRepair};
#[cfg(not(test))]
pub use selection::kill_stranded_units;
pub(super) use selection::swap_player_lists;
#[cfg(test)]
pub use selection::SwapWalk;
#[cfg(test)]
use selection::{begin_selection, end_selection, ViewCallback, ViewChange};
pub use selection::{clear_saved_group, set_selected_viewed_unit, units_swapped, unselect_all_units, LocalSelection};

/// `kWorldStartingCitizensDefault`, `kWorldGatherersPerResourceMax` (the world table's rows)
pub(super) const WORLD_STARTING_CITIZENS: u32 = 48;
pub(super) const WORLD_GATHERERS_MAX: u32 = 22;
const OK: i32 = 0;
const OFF_MAP: i32 = crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP;

/// A callback can change a player's list between entries. Teardown keeps
/// its original bounds while herd repair checks the current end each time.
pub enum ListWalk {
    Backward(Option<usize>),
    Forward { next: usize, limit: Option<usize> },
    Live(usize),
}

impl ListWalk {
    pub(super) fn next<T: Copy>(&mut self, entries: &[T]) -> Option<T> {
        match self {
            Self::Backward(remaining) => {
                let cursor = remaining.get_or_insert(entries.len());
                // A callback may have shortened the list.
                *cursor = (*cursor).min(entries.len()).checked_sub(1)?;
                Some(entries[*cursor])
            }
            Self::Forward { next, limit } => {
                let count = *limit.get_or_insert(entries.len());
                if *next >= count {
                    return None;
                }
                *next += 1;
                entries.get(*next - 1).copied()
            }
            Self::Live(next) => {
                let value = *entries.get(*next)?;
                *next += 1;
                Some(value)
            }
        }
    }
}

/// Player lifecycle and gameplay operations beyond groups and selection.
pub trait PlayerBodyHost: SelectionHost {
    fn delete_town(&mut self, town: TownHandle, sim_world: &mut crate::World);
    fn delete_herd(&mut self, herd: HerdHandle, sim_world: &mut crate::World);
    #[cfg(test)]
    fn next_complex(&mut self, player: PlayerHandle, walk: &mut SwapWalk) -> Option<UnitHandle>;
    fn swap_player_lists(&mut self, swap: PlayerListSwap, sim_world: &mut crate::World);
    fn unregister_doppelgangers(&mut self, player: PlayerHandle, sim_world: &mut crate::World);
    fn clear_events(&mut self, player: PlayerHandle, owned: bool, sim_world: &mut crate::World);
    fn herd_repair(&mut self, herd: HerdHandle, version: SaveVersion, sim_world: &mut crate::World);
    fn register_herds(&mut self, player: PlayerHandle, sim_world: &mut crate::World);
    fn repair_events_and_selection(
        &mut self,
        player: PlayerHandle,
        version: SaveVersion,
        sim_world: &mut crate::World,
    ) -> i32;
    fn keep_mobile(&mut self, group: crate::ids::GroupId, sim_world: &mut crate::World);
    fn plan_patrol(&mut self, group: crate::ids::GroupId, sim_world: &mut crate::World);
    fn apply_camouflage(&mut self, player: PlayerHandle, on: bool, sim_world: &mut crate::World);
    #[cfg(test)]
    fn replace_complex(&mut self, unit: UnitHandle, swaps: &[(UnitHandle, UnitHandle)]);
    fn replace_air_traffic(
        &mut self,
        player: PlayerHandle,
        swaps: &[(UnitHandle, UnitHandle)],
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn lists(&mut self) -> &mut EeUnitsPlayerLists;
    /// Empty one of the lists that hold their units.
    fn clear_units(&mut self, player: PlayerHandle, list: HeldUnits, sim_world: &mut crate::World);
    /// Release off-map units before detaching patrol groups.
    fn clear_routes(&mut self, player: PlayerHandle, sim_world: &mut crate::World);
}

/// The registration alert may have changed the groups or viewed unit.
pub(super) fn clear_reset_groups<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    go::release_running(h, p, sim_world);
    go::clear_selections(h, p, sim_world);
    h.replace_view(p, None, sim_world);
}

pub(crate) struct CreateTechTree(pub PlayerHandle);
impl super::player::PlayerMutation for CreateTechTree {
    type Output = crate::ids::TechTreeId;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let id = world.tech_mut().create_player_tree();
        world.player_by_handle_mut(self.0).expect("creating player tree").objects.technologies = Some(id);
        id
    }
}

/// A newly allocated tree cannot contain old nodes whose media need
/// releasing. Copy the database and initialize the controls in one edit.
fn reset_records(world: &mut crate::World, player: PlayerHandle) -> Option<super::player_events::EventBatch> {
    use super::player::PlayerMutation;
    super::players::reset_record(world, player);
    for index in 0..world.unit_classes().len() {
        let upgrade = u16::try_from(index)
            .ok()
            .and_then(|id| super::uc_rest::create_upgrade(world, crate::ids::ClassId::new(id)));
        world.player_by_handle_mut(player).expect("live player").objects.upgrades[index] = upgrade;
    }
    let tree = CreateTechTree(player).apply_in(world);
    assert!(world.tech_mut().begin_copy(tree).is_none(), "a fresh tree has no nodes to release");
    super::atc::initialize_player(world, player);
    let starting = world.data.entry(WORLD_STARTING_CITIZENS).long_value;
    let limit = world.data.entry(WORLD_GATHERERS_MAX).long_value;
    let pl = world.player_by_handle_mut(player)?;
    super::player::reset_fields(&mut pl.fields, starting, limit);
    pl.objects.healed_unit_set = None;
    super::player_events::EventBatch::reset(pl)
}

/// The next occupied slot of the towns or the herds. Teardown empties the list in the last scan.
fn next_area(lists: &mut EeUnitsPlayerLists, kind: AreaKind, walk: &mut ListWalk, teardown: bool) -> Option<OwnedArea> {
    fn scan<T: Copy>(slots: &mut Vec<Option<T>>, walk: &mut ListWalk, teardown: bool) -> Option<T> {
        let next = std::iter::from_fn(|| walk.next(slots)).flatten().next();
        if next.is_none() && teardown {
            *slots = Vec::new();
        }
        next
    }
    match kind {
        AreaKind::Town => scan(&mut lists.towns, walk, teardown).map(OwnedArea::Town),
        AreaKind::Herd => scan(&mut lists.herds, walk, teardown).map(OwnedArea::Herd),
    }
}

/// Repair the herds of a loaded game (`version`) or delete the areas in order. Area destructors
/// and pointer repair may change the remaining list.
fn visit_areas<H: PlayerBodyHost>(
    h: &mut H,
    player: PlayerHandle,
    kind: AreaKind,
    version: Option<SaveVersion>,
    sim_world: &mut crate::World,
) {
    let teardown = version.is_none();
    let mut walk = if teardown { ListWalk::Forward { next: 0, limit: None } } else { ListWalk::Live(0) };
    loop {
        #[cfg(not(test))]
        let area = h.world_owner().update_in(sim_world, |world| {
            let lists = world
                .player_by_handle_mut(player)
                .and_then(|p| p.lists.as_deref_mut())
                .expect("live player for mLists");
            next_area(lists, kind, &mut walk, teardown)
        });
        #[cfg(test)]
        let area = next_area(h.lists(), kind, &mut walk, teardown);
        match (area, version) {
            (Some(OwnedArea::Town(town)), _) => h.delete_town(town, sim_world),
            (Some(OwnedArea::Herd(herd)), Some(version)) => h.herd_repair(herd, version, sim_world),
            (Some(OwnedArea::Herd(herd)), None) => h.delete_herd(herd, sim_world),
            (None, _) => return,
        }
    }
}

/// The private lists, the towns, the herds, the off-map records and the patrols dropped (the destructor's and
/// `Clear`'s middle; `destroying`: the destructor's order, the repatrol list after the towns).
fn drop_areas<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, destroying: bool, sim_world: &mut crate::World) {
    visit_areas(h, p, AreaKind::Town, None, sim_world);
    if destroying {
        h.clear_units(p, HeldUnits::Repatrol, sim_world);
        visit_areas(h, p, AreaKind::Herd, None, sim_world);
    } else {
        visit_areas(h, p, AreaKind::Herd, None, sim_world);
        h.clear_units(p, HeldUnits::Repatrol, sim_world);
    }
    h.clear_routes(p, sim_world);
}

/// `~EEPlayer()`: the groups, the construction sites, the viewed units, the doppelgangers, the media, the tech tree,
/// the air traffic, the upgrades, the areas, the containers, the effects and the Rust objects released.
#[cfg(not(test))]
fn release_before_tree<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    go::release_running(h, p, sim_world);
    h.clear_events(p, false, sim_world);
    go::release_others(h, p, sim_world);
    h.clear_units(p, HeldUnits::Sites, sim_world);
    h.replace_view(p, None, sim_world);
    set_selected_viewed_unit(h, p, None, sim_world);
    h.unregister_doppelgangers(p, sim_world);
}

#[cfg(not(test))]
fn release_after_upgrades<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    drop_areas(h, p, true, sim_world);
    h.clear_units(p, HeldUnits::Wonders, sim_world);
    h.clear_units(p, HeldUnits::Sites, sim_world);
}

/// `Clear()`: the doppelgangers, the running groups, the selection and hot-key groups, the viewed unit, the events,
/// the areas and the patrols, then `RTSPlayer::Clear`.
pub fn clear<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    h.unregister_doppelgangers(p, sim_world);
    go::release_running(h, p, sim_world);
    go::clear_selections(h, p, sim_world);
    h.replace_view(p, None, sim_world);
    h.clear_events(p, true, sim_world);
    drop_areas(h, p, false, sim_world);
}

// ---- the second batch (the groups lane, round 2): the sight pulse, the map restrictions, the camouflage power, the
// construction site and team searches, the citizens' passability, the class button swap, the terrain's visibility,
// the patrol search, the damage, the tech tree's reset, the complex-unit walk and the constructors

/// `kTechDock`, `kTechNavyYard`, `kTechLighthouseOfAlexandria`, `kTechHurricane` (off on a waterless map)
const WATER_TECHS: [TechnologyId; 4] =
    [known::tech::B_DOCK, known::tech::B_NAVY_YARD, known::tech::W_LIGHTHOUSE_OF_ALEXANDRIA, known::tech::ZZZHURRICANE];
/// `kTechSpaceDock`, `kTechSpaceTurret`, `kTechMeteorStorm`, `kTechOrbitalSpaceStation` (off off a space map)
const SPACE_TECHS: [TechnologyId; 4] = [
    known::tech::B_SPACE_DOCK,
    known::tech::B_SPACE_TURRET,
    known::tech::METEOR_STORM,
    known::tech::W_ORBITAL_SPACE_STATION,
];
/// `kWorldCamouflageTiming`
pub(super) const WORLD_CAMOUFLAGE_TIMING: u32 = 85;

#[derive(Clone, Copy, Debug, PartialEq)]
enum SightPulse {
    Begin(f32),
    Raise(f32),
    Lower,
    Restore,
}

#[derive(Debug, PartialEq)]
struct SightChange {
    unit: UnitHandle,
    tile: [u32; 2],
    on: bool,
}

impl SightPulse {
    /// Removing sight addresses the current complex part. Adding it addresses
    /// the original unit. Either call may have moved the unit or changed its part.
    fn advance(self, world: &mut crate::World, unit: UnitHandle) -> (Option<Self>, Option<SightChange>) {
        use super::cu_records::{FloatField, RecordQuery};
        let next = match self {
            Self::Begin(sight) => Some(Self::Raise(sight - FloatField::LineOfSight.resolve(world, Some(unit)))),
            Self::Raise(_) => Some(Self::Lower),
            Self::Lower => Some(Self::Restore),
            Self::Restore => None,
        };
        let on = matches!(self, Self::Raise(_) | Self::Restore);
        let units = world.units_mut();
        let part = units.get_by_handle(unit).and_then(|u| u.unit.complex_unit);
        let target = if on {
            if let Some(complex) = part.and_then(|id| units.get_mut(id)) {
                complex.complex.sight = match self {
                    Self::Raise(value) => value,
                    _ => 0.,
                };
            }
            Some(unit)
        } else {
            part.and_then(|part| units.key_of(part))
        };
        let change = target.and_then(|target| {
            let u = units.get_by_handle(target)?;
            u.rts.object_kind.is_complex().then_some(SightChange {
                unit: target,
                tile: u.rts.tile_or_far().map(|v| v as u32),
                on,
            })
        });
        (next, change)
    }
}

/// Freeze the matching handles before the first call can change the player list.
/// Each step still resolves the unit's current part, tile and sight.
#[derive(Clone, Copy)]
pub(crate) enum PulseTargets {
    Exploration { player: PlayerHandle, unit: UnitHandle },
    Placed { player: PlayerId, kind: ClassId, radius: f32 },
}

impl PulseTargets {
    fn collect(self, world: &crate::World) -> Pulses {
        let mut units = Vec::new();
        let radius = match self {
            Self::Exploration { player, unit } => {
                let kind = super::rec::unit_and_class_in(world, unit).and_then(|(_, c)| c).map(|c| c.fields.unit_type);
                if !matches!(kind, Some(known::unit::B_TOWN_CENTER | known::unit::B_CAPITOL))
                    || !super::player_civ::has_power_in(world, player, known::civ_power::EXPLORATION)
                {
                    return Pulses { units: units.into_iter(), radius: 0., current: None };
                }
                let amount = world.tech().civ.power(known::civ_power::EXPLORATION).map_or(0., |p| p.amount);
                let id = super::rec::unit_in(world, unit).map_or(0, |u| u.rts.unit_id);
                let handle = super::uu_cases::world_unit_in(world, id);
                units.extend(handle);
                amount
            }
            Self::Placed { player, kind, radius } => {
                let player = super::player_units::Roster::Slot(player).resolve_key(world);
                let mut previous = None;
                while let Some(unit) =
                    player.and_then(|player| super::player_units::next_unit_in(world, player, previous))
                {
                    previous = Some(unit);
                    let Some(view) = crate::world::UnitView::from_world_handle(world, unit) else { continue };
                    let unit_type = view.class_in(world).map(|c| c.unit_type());
                    if view.has_tile_node() && unit_type == Some(kind) {
                        units.push(unit);
                    }
                }
                radius
            }
        };
        Pulses { units: units.into_iter(), radius, current: None }
    }

    #[cfg(not(test))]
    pub(crate) fn run(self, groups: &impl GroupHost, sim_world: &mut crate::World) {
        let owner = groups.world_owner();
        let mut pulses = None;
        loop {
            let next = owner.update_in(sim_world, |world| {
                let pass = pulses.get_or_insert_with(|| self.collect(world));
                let change = pass.advance(world)?;
                let sight = super::sight_host::PreparedSight::read(world, change.unit);
                let done = pass.current.is_none() && pass.units.as_slice().is_empty();
                Some((sight, change, done))
            });
            let Some((sight, change, done)) = next else { break };
            sight.run(owner, change.tile, change.on, sim_world);
            if done {
                break;
            }
        }
    }
}

struct Pulses {
    units: std::vec::IntoIter<UnitHandle>,
    radius: f32,
    current: Option<(UnitHandle, SightPulse)>,
}

impl Pulses {
    fn advance(&mut self, world: &mut crate::World) -> Option<SightChange> {
        loop {
            let (unit, phase) = match self.current.take() {
                Some(current) => current,
                None => (self.units.next()?, SightPulse::Begin(self.radius)),
            };
            let (next, change) = phase.advance(world, unit);
            self.current = next.map(|step| (unit, step));
            if change.is_some() {
                return change;
            }
        }
    }
}

/// `EnableCamouflagePower()` (`on`) / `DisableCamouflagePower()`: with the power, each complex unit of its set gets
/// the cloak timer when idle (on), or is uncloaked and made uncloakable with its timers cleared (off).
pub fn camouflage<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, on: bool, sim_world: &mut crate::World) {
    h.apply_camouflage(p, on, sim_world);
}

fn distance_squared(a: (i32, i32), b: (i32, i32)) -> i32 {
    let (dx, dy) = (a.0.wrapping_sub(b.0), a.1.wrapping_sub(b.1));
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

/// `GetNearestConstructionSite(unit)`: the first nearest site within a squared distance below 100 .
pub(super) fn nearest_construction_site(world: &crate::World, p: PlayerHandle, unit: UnitHandle) -> Option<UnitHandle> {
    let tile = |u| super::rec::unit_in(world, u).map(|u| u.rts.tile_or_far().into()).unwrap_or_default();
    let center = tile(unit);
    let lists = world.player_by_handle(p).and_then(|pl| pl.lists.as_deref()).expect("live player for mLists");
    lists
        .sites
        .iter()
        .map(|&site| (site, distance_squared(center, tile(site))))
        .filter(|&(_, distance)| distance < 100)
        .min_by_key(|&(_, distance)| distance)
        .map(|(site, _)| site)
}

/// `GetCitizenPassability()`: the citizens' terrain mask as passability flags (1 land 4, 0x200 1, 2 2, 0x1000 8).
pub(crate) fn citizen_passability_in(world: &crate::World, p: PlayerHandle) -> i32 {
    use super::player::PlayerQuery;
    let stats = super::player_upgrades::SlotAt(known::unit::CITIZEN.index()).read(world, Some(p)).upgrade;
    world.upgrade(stats).map_or(0, |s| passability(s.fields.terrain_mask))
}

fn passability(flags: u32) -> i32 {
    let mut result = 0;
    if flags & 1 != 0 {
        result = 4;
    }
    if flags & 0x200 != 0 {
        result |= 1;
    }
    if flags & 2 != 0 {
        result |= 2;
    }
    if flags & 0x1000 != 0 {
        result |= 8;
    }
    result
}

/// `GetTeamIndex()`: the first team holding the player's id (0 none).
pub(crate) fn team_index(world: &crate::World, p: PlayerHandle) -> usize {
    let Some(id) = world.player_by_handle(p).map(crate::world::Player::player_id) else { return 0 };
    world.teams.iter().position(|members| members.contains(&id)).unwrap_or(0)
}

pub(super) fn copy_visibility(map: &mut crate::world::Map, index: usize) {
    let size = map.size() as u32;
    for x in 0..size {
        for y in 0..size {
            if let Some(tile) = map.tile(i64::from(x), i64::from(y)) {
                let count = tile.visibility(index) as u16;
                map.terrain.set_tile_reference_count(x, y, count);
            }
        }
    }
}

#[test]
fn visibility_copies_the_selected_players_byte_and_skips_grid_holes() {
    let mut map = crate::world::Map::new(1.0);
    map.rts.size = 4;
    map.rts.u19561c = 4;
    map.reserve_tiles(16);
    map.reset_grid(16);
    let (index, _) = map.take_next_tile(2.5).unwrap();
    map.set_grid_slot(1, 2, Some(index));
    map.tile_mut(1, 2).unwrap().set_visibility_word(1, 0x1234_abcd);
    map.terrain.create_flat_mesh(4, 4);
    map.terrain.set_tile_reference_count(2, 1, 91);
    copy_visibility(&mut map, 3);
    assert_eq!(map.terrain.tile(1, 2).reference_count, 0x34);
    assert_eq!(map.terrain.tile(2, 1).reference_count, 91);
    copy_visibility(&mut map, 2);
    assert_eq!(map.terrain.tile(1, 2).reference_count, 0xcd);
}

/// Copy visibility to the published terrain in column order under a single map borrow.
pub fn refresh_terrain_visibility(world: &mut crate::World, player: PlayerHandle) {
    // Use the published RTS map, which can be behind an editor test map.
    let Some(handle) = crate::world::WorldView::from_world(world).and_then(|v| v.map()).and_then(|m| m.key()) else {
        return;
    };
    let Some(index) = world.player_by_handle(player).map(|p| p.player_id().index()) else { return };
    if let Some(map) = world.map_by_handle_mut(handle) {
        copy_visibility(map, index);
    }
}

/// GetPatrolGroup: the first list entry with the saved ID. An empty or
/// stale list slot counts as ID zero and ends the search with no route.
pub(super) struct PatrolById(pub u32);

impl crate::units::player::PlayerQuery for PatrolById {
    type Output = Option<PatrolGroupId>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let lists =
            world.player_by_handle(player).and_then(|owner| owner.lists.as_deref()).expect("live player for mLists");
        let id = |g| world.patrol_groups().get(g).map_or(0, |route| route.id());
        let group = lists.patrols.iter().copied().find(|&g| id(g) == self.0)?;
        // a route that is gone counts as number 0
        world.patrol_groups().get(group).is_some().then_some(group)
    }
}

/// `DamageTaken(from, amount, unit)`: the damage counted against its player; an enemy's puts the player in combat.
pub(crate) fn record_damage(world: &mut crate::World, player: PlayerHandle, from: usize, amount: i32) {
    let Some(pl) = world.player_by_handle_mut(player) else { return };
    pl.fields.damage_from[from] += amount;
    if from == 0 {
        return;
    }
    use crate::ai::MatchRoster;
    let attacker = match MatchRoster::current(world) {
        Some(MatchRoster::Published(view)) => view.player_in(world, from),
        Some(MatchRoster::Installed(world)) => {
            let Some(slot) = crate::ids::PlayerId::from_index(from) else { return };
            let Some(attacker) = crate::world::PlayerView::from_world(world, slot) else { return };
            Some(attacker)
        }
        None => return,
    };
    if attacker.as_ref().is_some_and(|other| other.key() == player) {
        return;
    }
    let index = attacker.map_or(0, |other| other.id()) as usize;
    let pl = world.player_by_handle_mut(player).expect("damage recipient");
    if pl.saved.enemies[index] != 0 {
        pl.saved.combat_state = 2;
    }
}

/// `GetNextComplexUnit(unit)`: the next unit after `unit` (the first for none) with a complex unit, its complex unit (none
/// at the end, or for a player whose last unit is none).
pub(super) fn next_complex_unit(
    world: &crate::World,
    player: PlayerHandle,
    mut previous: Option<UnitHandle>,
) -> Option<UnitHandle> {
    if world.player_by_handle(player).is_none_or(|pl| pl.objects.last_unit.is_none()) {
        return None;
    }
    while let Some(unit) = super::player_units::next_unit_in(world, player, previous) {
        let view = crate::world::UnitView::from_world_handle(world, unit)?;
        let complex = view.complex_unit_in(world).map(|complex| complex.key());
        if complex.is_some() {
            return complex;
        }
        previous = Some(unit);
    }
    None
}

fn reset_queues(p: &mut crate::world::Player) {
    p.fields.queued.map.clear();
    p.fields.wonder_state.counts.clear();
    p.fields.wonder_state.powers.clear();
}

#[cfg(not(test))]
pub mod game;

#[cfg(test)]
#[path = "player_body_selection_transaction_tests.rs"]
mod selection_transaction_tests;

#[test]
fn restored_patrol_retains_its_point_before_replacing_a_goal_installed_by_filtering() {
    use crate::units::group_host::GameGroups;
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let group = go::new_active_group(&mut world, Some(player));
    let route = world.patrol_groups_mut().alloc(Default::default());
    let (id, point) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let held = world.units().holders(id).unwrap();
    let old = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalLocation, true, 0);
    world.groups_mut().get_mut(group).unwrap().goal = Some(old);
    let target = PatrolTarget { unit: UnitHandle::fixture(999), point, patrol: route };
    let mut restore = PatrolRestore { remaining: Some(0), phase: PatrolPhase::Goal { group, target } };
    assert!(matches!(restore.advance::<GameGroups>(&mut world,player),Some(PatrolAction::Delete(goal)) if goal==old));
    assert_eq!(go::goal_of(&world, group), Some(old));
    assert_eq!(world.units().holders(id), Some(held + 1));
    assert!(
        matches!(restore.advance::<GameGroups>(&mut world,player),Some(PatrolAction::Plan(planned)) if planned==group)
    );
    let goal = go::goal_of(&world, group);
    assert_ne!(goal, Some(old));
    assert_eq!(super::patrol::group_in(&world, goal), Some(route));
    let fields = go::active_group_fields(&world, group);
    assert_eq!(fields.action, EEUnitActionID::kActionMoveToNextPatrolPoint);
    assert!(!fields.is_queued);
    assert!(restore.advance::<GameGroups>(&mut world, player).is_none());
}

#[test]
fn repatrol_uses_the_points_patrol_and_rejects_a_recycled_route() {
    use crate::units::patrol_group::EeUnitsPatrolGroup;
    use crate::world::Unit;
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    let owner_handle = world.name_player(&mut owner);
    let town = world.towns_mut().alloc_town(owner_handle).1;
    let (id, member) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (point_id, point) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (member_key, point) = (member, point);
    let route = world.patrol_groups_mut().alloc(EeUnitsPatrolGroup::for_test(vec![point]));
    let point_route = world.patrol_groups_mut().alloc(Default::default());
    world.units_mut().get_mut(point_id).unwrap().complex.patrol_group = Some(point_route);
    world.towns_mut().get_mut(town).unwrap().town.patrol_group = Some(route);
    owner.lists = Some(Box::default());
    owner.lists.as_mut().unwrap().repatrol.push(member);
    let pid = crate::ids::PlayerId::new(1).unwrap();
    owner.lists.as_mut().unwrap().towns.push(Some(town));
    world.set_player(pid, owner);
    let player = world.player_key(pid).unwrap();
    world.units_mut().get_mut(id).unwrap().rts.player = Some(pid);
    assert_eq!(nearest_patrol(&world, member_key), Some((route, Some(point))));
    assert_eq!(repatrol_target(&world, player, 0), Some(PatrolTarget { unit: member_key, point, patrol: point_route }));
    world.units_mut().get_mut(id).unwrap().complex.is_disabled = true;
    assert_eq!(repatrol_target(&world, player, 0), None);
    world.units_mut().get_mut(id).unwrap().complex.is_disabled = false;
    world.patrol_groups_mut().remove(route).unwrap();
    let replacement = world.patrol_groups_mut().alloc(EeUnitsPatrolGroup::for_test(vec![point]));
    assert_ne!(route, replacement);
    assert_eq!(nearest_patrol(&world, member_key), None);
    assert_eq!(repatrol_target(&world, player, 0), None);
}

#[test]
fn installed_map_restricts_dock_production_without_a_local_hud_or_full_tree() {
    for (waterless, space) in [(true, false), (false, true), (true, true), (false, false)] {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.fields.map_characteristics =
            if waterless { MapCharacteristics::WATERLESS } else { MapCharacteristics::NONE };
        map.terrain.create_flat_mesh(4, 4);
        if space {
            map.terrain.set_is_space(1, 2, true);
        }
        world.install_map(map);
        let store = world.tech_mut();
        let global = store.global_tree();
        store.grow_epochs(global, 1);
        let tree = store.create_player_tree();
        store.grow_epochs(tree, 1);
        let epoch = store.tree_fields(tree).epochs()[0];
        let nodes = [WATER_TECHS[3], SPACE_TECHS[2], known::tech::B_CAPITOL].map(|id| {
            let node = store.new_node(false);
            let data = store.new_data();
            store.data_mut(data).unwrap().fields.id = id;
            let fields = store.fields_mut(node);
            fields.data = Some(data);
            fields.is_allowed = true;
            store.index_database_node(epoch, 0, node);
            node
        });
        let mut player = Box::new(crate::world::Player::new());
        player.objects.technologies = Some(tree);
        player.rts.player_id = PlayerId::new(4).unwrap();
        let handle = world.name_player(&mut player);
        world.set_player(crate::ids::PlayerId::new(4).unwrap(), player);
        assert!(MapRestrictions::new(handle).advance(&mut world).is_continue());
        assert!(nodes.iter().all(|&id| world.tech().fields(id).is_allowed));
        world.set_standalone_rate(2, 1.);
        assert!(MapRestrictions::new(handle).advance(&mut world).is_continue());
        assert_eq!(nodes.map(|id| world.tech().fields(id).is_allowed), [!waterless, space, true]);
    }
}

#[test]
fn partial_town_catalog_is_rejected_before_changing_permission() {
    let mut world = crate::World::new();
    let store = world.tech_mut();
    let global = store.global_tree();
    store.grow_epochs(global, 1);
    let tree = store.create_player_tree();
    store.grow_epochs(tree, 1);
    let epoch = store.tree_fields(tree).epochs()[0];
    let capitol = store.new_node(false);
    let data = store.new_data();
    store.data_mut(data).unwrap().fields.id = known::tech::B_CAPITOL;
    store.fields_mut(capitol).data = Some(data);
    store.fields_mut(capitol).is_allowed = false;
    store.index_database_node(epoch, 0, capitol);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.technologies = Some(tree);
    player.saved.num_capitols = 0;
    let player = world.register_unplaced_player(player);
    assert_eq!(repair_town_techs(&mut world, player), None);
    assert!(!world.tech().fields(capitol).is_allowed);
}

#[test]
fn town_tech_repair_restores_both_settlement_branches_from_the_capitol_count() {
    let mut world = crate::World::new();
    let store = world.tech_mut();
    let global = store.global_tree();
    store.grow_epochs(global, 1);
    let tree = store.create_player_tree();
    store.grow_epochs(tree, 1);
    let epoch = store.tree_fields(tree).epochs()[0];
    let [capitol, settlement, town_center] =
        [known::tech::B_CAPITOL, known::tech::B_SETTLEMENT, known::tech::B_TOWN_CENTER].map(|id| {
            let node = store.new_node(id == known::tech::B_SETTLEMENT);
            let data = store.new_data();
            store.data_mut(data).unwrap().fields.id = id;
            store.fields_mut(node).data = Some(data);
            store.index_database_node(epoch, 0, node);
            node
        });
    let mut player = Box::new(crate::world::Player::new());
    player.objects.technologies = Some(tree);
    let player = world.register_unplaced_player(player);
    for (count, obsolete, expected) in [
        (0, false, [true, false, false]),
        (1, false, [false, true, false]),
        (1, true, [false, false, true]),
        (0, true, [true, true, false]),
    ] {
        world.player_by_handle_mut(player).unwrap().saved.num_capitols = count;
        world.tech_mut().fields_mut(settlement).is_obsolete = obsolete;
        world.tech_mut().fields_mut(settlement).is_allowed = count == 0;
        restore_town_techs(&mut world, player);
        assert_eq!([capitol, settlement, town_center].map(|id| world.tech().fields(id).is_allowed), expected);
    }
}

#[test]
fn damage_counts_every_source_but_uses_the_attackers_id_for_combat() {
    use crate::ids::PlayerId;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let header = FakeWorld::default();
    let mut world = crate::World::new();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let mut victim = Box::new(crate::world::Player::new());
    victim.rts.player_id = PlayerId::new(1).unwrap();
    victim.saved.enemies.fill(0);
    victim.saved.enemies[1] = 1;
    victim.saved.enemies[3] = 1;
    victim.saved.combat_state = 0;
    let player = world.name_player(&mut victim);
    world.set_player(PlayerId::new(1).unwrap(), victim);
    let mut attacker = Box::new(crate::world::Player::new());
    attacker.rts.player_id = PlayerId::new(3).unwrap();
    world.set_player(PlayerId::new(2).unwrap(), attacker);
    record_damage(&mut world, player, 0, 11);
    record_damage(&mut world, player, 1, 12);
    assert_eq!(world.player_by_handle(player).unwrap().saved.combat_state, 0);
    record_damage(&mut world, player, 2, 13);
    let victim = world.player_by_handle(player).unwrap();
    assert_eq!(victim.saved.combat_state, 2);
    assert_eq!(&victim.fields.damage_from[..3], &[11, 12, 13]);
}

#[test]
fn legacy_off_map_repair_retains_only_the_units_with_an_off_map_x() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Unit, WorldView};
    let header = FakeWorld::default();
    let mut world = crate::World::new();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let mut player = Box::new(crate::world::Player::new());
    player.lists = Some(Box::default());
    let [(first, head), (second, _)] = [Some([7, 9]), None].map(|tile| {
        let mut u = Box::new(Unit::new(false));
        u.rts.tile_xy = tile;
        world.units_mut().insert(u, false)
    });
    world.units_mut().get_mut(first).unwrap().rts.next = Some(second);
    player.objects.first_unit = Some(head);
    let player = world.register_unplaced_player(player);
    let before = [first, second].map(|id| world.units().holders(id).unwrap());
    restore_old_off_map(&mut world, player);
    let entries = &world.player_by_handle(player).unwrap().lists.as_ref().unwrap().off_map;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].location, [OFF_MAP; 2]);
    assert_eq!(world.units().holders(first), Some(before[0]));
    assert_eq!(world.units().holders(second), Some(before[1] + 1));
}

#[cfg(test)]
#[path = "player_body_borrowed_player_tests.rs"]
mod borrowed_player_tests;

#[test]
fn scenario_claims_control_the_entire_rosters_manager_timing() {
    use super::player_kind::EeUnitsPlayerKindTag;
    use crate::wide_text::WideText;
    use crate::world::Player;

    let mut world = crate::World::new();
    let mut human = Box::new(Player::new());
    human.kind.kind = EeUnitsPlayerKindTag::Human;
    human.names.name = WideText::new();
    let human = world.register_unplaced_player(human);
    let mut computer = Box::new(Player::new_computer());
    computer.kind.kind = EeUnitsPlayerKindTag::Computer;
    computer.names.name = WideText::new();
    computer.objects.computer_player = Some(world.name_player(&mut computer));
    let computer = world.register_unplaced_player(computer);
    let players = [human, computer];

    RosterRepair::claim_slot(&mut world, human, b"original");
    assert_eq!(world.player_by_handle(human).unwrap().names.name.bytes(), b"original");
    assert!(!RosterRepair::needs_replacement(&world, human));
    assert!(RosterRepair::new(&world, SaveVersion::new(0, 259), &players).deferred.is_none());
    let roster = RosterRepair::new(&world, SaveVersion::new(0, 260), &players);
    assert_eq!(roster.version, SaveVersion::minor(260));
    assert!(roster.deferred.is_some());
    assert!(RosterRepair::individual(SaveVersion::minor(260)).deferred.is_none());

    RosterRepair::claim_slot(&mut world, computer, b"replacement");
    world.install_player_from_handle(crate::ids::PlayerId::new(2).unwrap(), computer);
    assert_eq!(world.player_by_handle(computer).unwrap().names.name.bytes(), b"replacement");
    assert!(RosterRepair::needs_replacement(&world, computer));
    assert!(RosterRepair::new(&world, SaveVersion::new(0, 260), &players).deferred.is_none());
    assert!(RosterRepair::new(&world, SaveVersion::new(1, 0), &[human]).deferred.is_some());

    // Replacement is sampled again after restoring the player's managers.
    world.player_by_handle_mut(computer).unwrap().computer_mut().unwrap().fields.replace_on_load = false;
    assert!(!RosterRepair::needs_replacement(&world, computer));
}

#[test]
fn pointer_repair_consumes_id_lists_only_at_their_own_phase() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = PlayerId::new(3).unwrap();
    let lists = player.lists.get_or_insert_with(Default::default);
    lists.loaded_ids.push(7);
    lists.wonder_ids.push(9);
    lists.site_ids.push(8);
    player.saved.population_count = 54;
    player.fields.num_heroes = 5;
    let handle = world.register_unplaced_player(player);
    super::atc::initialize_player(&mut world, handle);
    let civilization = &mut world.player_by_handle_mut(handle).unwrap().civilization;
    civilization.no_points_added = false;
    civilization.available_points = 1;
    let mut repair = PlayerRepair {
        player: handle,
        version: SaveVersion::minor(254),
        air_traffic: 3,
        phase: LinkPhase::Routes(Routes::default()),
    };
    assert!(matches!(repair.advance(&mut world), RepairCallback::Blink));
    assert_eq!(repair.air_traffic, OK);
    let lists = world.player_by_handle(handle).unwrap().lists.as_ref().unwrap();
    assert!(lists.loaded_ids.is_empty());
    assert_eq!(lists.wonder_ids, [9]);
    assert_eq!(lists.site_ids, [8]);
    assert!(matches!(repair.advance(&mut world), RepairCallback::Groups));
    let player = world.player_by_handle(handle).unwrap();
    assert_eq!(player.saved.population_count, 0);
    assert_eq!(player.fields.num_heroes, 5);
    let lists = player.lists.as_ref().unwrap();
    assert!(lists.wonder_ids.is_empty() && lists.site_ids.is_empty());
    assert!(lists.wonders.is_empty() && lists.sites.is_empty());
    assert!(matches!(repair.advance(&mut world), RepairCallback::Done));
    assert_eq!(world.player_by_handle(handle).unwrap().fields.num_heroes, 0);
}

#[test]
fn exploration_pulse_uses_the_player_bucket_and_keeps_the_original_target() {
    let mut world = crate::World::new();
    let mut header = crate::world::view_tests::FakeWorld::default();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.unit_id = 0x01000007;
    unit.rts.object_kind = super::kinds::ObjectKind::ComplexUnit;
    let (id, source) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let mut player = Box::new(crate::world::Player::new());
    player.buckets[7].first = Some(source);
    player.buckets[7].count = 1;
    let handle = world.register_unplaced_player(player);
    header.rts.players[1] = Some(handle);
    header.rts.num_players = 2;
    crate::world::game_hooks::GameSession::publish(
        &mut world,
        crate::world::WorldView::fixture(&header).fixture_records(),
    );
    let targets = PulseTargets::Exploration { player: handle, unit: source };
    assert!(targets.collect(&world).advance(&mut world).is_none());
    super::player_civ::grant_for_test(&mut world, handle, known::civ_power::EXPLORATION);
    assert!(targets.collect(&world).advance(&mut world).is_none());
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = known::unit::B_TOWN_CENTER;
    let class_id = crate::ids::ClassId::new(4);
    world.unit_classes_mut().insert(class_id, class);
    world.units_mut().get_mut(id).unwrap().unit.unit_class = Some(class_id);
    let mut pulse = targets.collect(&world);
    assert!(!pulse.advance(&mut world).unwrap().on);
    world.player_by_handle_mut(handle).unwrap().buckets[7].count = 0;
    assert!(targets.collect(&world).advance(&mut world).is_none());
    for on in [true, false, true] {
        assert_eq!(pulse.advance(&mut world).unwrap().on, on);
    }
    assert!(pulse.advance(&mut world).is_none());
    assert!(PulseTargets::Placed { player: PlayerId::new(1).unwrap(), kind: ClassId::new(0), radius: 2. }
        .collect(&world)
        .advance(&mut world)
        .is_none());
}

#[test]
fn sight_pulse_rereads_the_part_and_tile_after_each_callback() {
    let mut world = crate::World::new();
    let [(id, source), (second, other)] = [4, 8].map(|x| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.object_kind = super::kinds::ObjectKind::ComplexUnit;
        u.rts.tile_xy = Some([x, 1]);
        world.units_mut().insert(u, false)
    });
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let (raise, off) = SightPulse::Begin(9.).advance(&mut world, source);
    assert_eq!(off, Some(SightChange { unit: source, tile: [4, 1], on: false }));
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.tile_xy.get_or_insert_default()[0] = 6;
    u.unit.complex_unit = Some(second);
    let (lower, on) = raise.unwrap().advance(&mut world, source);
    assert_eq!(on, Some(SightChange { unit: source, tile: [6, 1], on: true }));
    assert_eq!(world.units().get(second).unwrap().complex.sight, 9.);
    let (restore, off) = lower.unwrap().advance(&mut world, source);
    assert_eq!(off, Some(SightChange { unit: other, tile: [8, 1], on: false }));
    let (done, on) = restore.unwrap().advance(&mut world, source);
    assert_eq!(on, Some(SightChange { unit: source, tile: [6, 1], on: true }));
    assert_eq!(done, None);
    assert_eq!(world.units().get(second).unwrap().complex.sight, 0.);
}

#[test]
fn retirement_keeps_the_tree_during_delete_then_clears_current_slots() {
    let mut world = crate::World::new();
    let tree = world.tech_mut().new_tree();
    let mut player = Box::new(crate::world::Player::new());
    player.objects.technologies = Some(tree);
    let player = world.register_unplaced_player(player);
    let mut phase = RetireAssets::Tree;
    assert!(matches!(phase.advance(&mut world, player), Some(ReleaseAsset::Tree(id)) if id == tree));
    assert_eq!(world.player_by_handle(player).unwrap().objects.technologies, Some(tree));
    // Simulate slots installed by the deletion callback.
    super::atc::initialize_player(&mut world, player);
    let control = world.player_by_handle(player).unwrap().objects.air_traffic[0].unwrap();
    let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().add_holder(id);
    world.atcs_mut().get_mut(control).unwrap().slots.push(super::atc::Slot::new(id));
    let Some(ReleaseAsset::Airport(airport)) = phase.advance(&mut world, player) else { panic!("airport release") };
    assert!(world.player_by_handle(player).unwrap().objects.technologies.is_none());
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| airport.release(&owner, sim_world));
    let mut world = owner.0.into_inner().unwrap();
    assert_eq!(world.units().holders(id), Some(1));
    world.unit_classes_mut().insert(crate::ids::ClassId::new(1), crate::world::unit_class::UnitClass::new());
    let upgrade = world.register_upgrade(crate::world::UnitClassUpgrade::new(None));
    world.player_by_handle_mut(player).unwrap().objects.upgrades = vec![None, Some(upgrade)];
    assert!(phase.advance(&mut world, player).is_none());
    assert!(!world.is_live_upgrade(upgrade));
    let records = &world.player_by_handle(player).unwrap().objects;
    assert!(records.air_traffic.iter().all(Option::is_none));
    assert!(records.upgrades.is_empty());
}

#[test]
fn construction_copies_the_database_and_sets_up_controls_before_clearing_events() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::{GameWorld, TestOwner};
    let cell = TestOwner::default();
    let owner: &dyn GameWorld = &cell;
    let (player, mut clear) = owner.update(|world| {
        let global = world.tech_mut().global_tree();
        world.tech_mut().tree_fields_mut(global).start_epoch = 3;
        let mut player = Box::new(crate::world::Player::new());
        player.fields.hero_limit = 19;
        player.saved.num_vital_buildings = 8;
        let handle = RegisterPlayer(player).install(world);
        let clear = reset_records(world, handle).expect("registered alert list");
        let pl = world.player_by_handle(handle).unwrap();
        let tree = pl.objects.technologies.unwrap();
        assert_ne!(tree, global);
        assert_eq!(world.tech().tree_fields(tree).start_epoch, 3);
        assert!(pl.objects.air_traffic.iter().all(Option::is_some));
        assert_eq!(pl.fields.hero_limit, 1);
        assert_eq!(pl.saved.num_vital_buildings, 8);
        (handle, clear)
    });
    while let Some(boundary) = owner.update(|world| clear.advance(world)) {
        boundary.deliver(owner, sim_world);
    }
    owner.update(|world| {});
}
