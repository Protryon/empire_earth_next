//! `EEComplexUnit`'s world bodies over its C++ members (the units' lane, round 7; were EEComplexUnit.cpp): the
//! condition target, the unit swaps, the sight's move, passability, reach and continents, the area tile and the
//! nearest town, the move to a location, growth, the area effects, the squadron goals, the build queue's pop,
//! fanaticism, the held units, contacts and the reference-counted links.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use super::cu_transition::{Pause, UnitTransition};
use crate::astar::cm_query::PathRegion;
use crate::ids::{GoalId, PlayerHandle, TownHandle, UnitHandle};
use crate::tech::area_effect::{EeAreaEffectList, UnitEffectList};
use crate::tech::area_records::AreaLinks;
use crate::units::cu_body::*;
use crate::units::cu_life::*;
use crate::units::cu_records::{Change, ClassField, Field, FinalRelease, FloatField, Link, LinkedUnit, Query};
use crate::units::rec::UnitRef;
use std::ops::ControlFlow;

/// `kUnitCategoryGate`, `kUnitCategoryProjectile`, `kUnitCategoryBomb`
const CATEGORY_GATE: i64 = 0x19;
const CATEGORY_PROJECTILE: i64 = 9;
const CATEGORY_BOMB: i64 = 0xb;
/// `kActionClosed`
const ACTION_CLOSED: i64 = 15001;
/// `kUnitTypeX04TrojanHorse`, the space types that keep their planet, `kUnitTypeSp15SpaceFighter`
const UNIT_TYPE_X04_TROJAN_HORSE: i64 = ee_data::known::unit::X04_TROJAN_HORSE as i64;
const UNIT_TYPE_SPACE_DOCK: i64 = ee_data::known::unit::B_SPACE_DOCK as i64;
const UNIT_TYPE_SPACE_TURRET: i64 = ee_data::known::unit::B_SPACE_TURRET as i64;
const UNIT_TYPE_ORBITAL_SPACE_STATION: i64 = ee_data::known::unit::W_ORBITAL_SPACE_STATION as i64;
const UNIT_TYPE_SP15_SPACE_FIGHTER: i64 = ee_data::known::unit::SP15_SPACE_FIGHTER as i64;
/// `kMovementAir`, `kMovementSpace`
const MOVEMENT_AIR: i64 = 1;
const MOVEMENT_SPACE: i64 = 8;
/// the sight's off-map tile
const OFF_MAP: i64 = -10000;
/// the walk and swim animations
const ANIMATION_WALK: i64 = 2;
const ANIMATION_SWIM: i64 = 0xd;

struct S<'h, H: CuHost + ?Sized> {
    h: &'h mut H,
    unit: Option<UnitHandle>,
}

#[cfg(test)]
fn bits(v: f32) -> i64 {
    i64::from(v.to_bits())
}

/// `GetConditionTarget()`: the last attacker while it still attacks this unit (in reach with a clear line, or a
/// ground attack covering it); otherwise it is forgotten. The attacker or 0.
pub fn condition_target<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    use super::cu_records::{LastAttack, ShootsOverWalls, Threat};
    match h.read_record(unit, LastAttack, sim_world) {
        Threat::None => return None,
        Threat::Ground(last) => return Some(last),
        Threat::Direct(last)
            if h.in_reach_of(unit, Some(last), sim_world)
                && (h.read_record(unit, ShootsOverWalls, sim_world)
                    || !h.line_from_blocked([unit, Some(last)], sim_world)) =>
        {
            return Some(last)
        }
        Threat::Direct(_) | Threat::Forget => {}
    }
    release_links(h, unit, &[LinkSlot::LastAttacker], sim_world);
    h.read_record(unit, LinkedUnit::LastAttacker, sim_world)
}

/// `ReplaceUnit(old, new)`: the old unit in the cargo replaced (references moved, the new one's container this
/// unit), and this unit relinked to the new one if the old one was its previous part.
#[cfg(test)]
pub fn replace_unit<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let s = &mut S { h, unit };
    let mut i = s.h.read_record(s.unit, Query::CargoCount, sim_world) - 1;
    while i >= 0 {
        if s.h.read_record(s.unit, LinkedUnit::Cargo(i as u32 as usize), sim_world) != old {
            i -= 1;
            continue;
        }
        s.h.cargo_dereference_at(s.unit, i, sim_world);
        s.h.write_record(s.unit, Change::Link(Link::CargoAt(i as usize), new), sim_world);
        s.h.reference_other(s.unit, new, sim_world);
        let container = s.h.read_peer(s.unit, new, LinkedUnit::Container, sim_world);
        if container != unit {
            if container.is_some() {
                s.h.dereference(s.unit, container, sim_world);
            }
            s.h.write_peer(s.unit, new, Change::Link(Link::Container, s.unit), sim_world);
            s.h.reference_unit(s.unit, sim_world);
        }
        break;
    }
    if s.h.read_record(s.unit, LinkedUnit::PreviousPart, sim_world) == old {
        s.h.relink_inactive_part(s.unit, new, sim_world);
    }
}

/// A replacement can rewrite the current slot, append goals or remove
/// an entire queue. Retain the indices and the goal's identity, never a
/// reference into a queue, across that callback.
#[derive(Default)]
struct ReplacementWalk {
    queue: usize,
    index: usize,
    pair: usize,
    previous: Option<Option<GoalId>>,
}

trait ReplacementQueues {
    fn count(&mut self) -> usize;
    fn goal(&mut self, slot: (usize, usize)) -> Option<Option<GoalId>>;
    fn changed(&mut self, slot: (usize, usize), goal: Option<GoalId>) -> bool;
}

impl ReplacementQueues for Option<&crate::world::Unit> {
    fn count(&mut self) -> usize {
        self.map_or(0, |u| u.goal_queue_count())
    }
    fn goal(&mut self, (queue, index): (usize, usize)) -> Option<Option<GoalId>> {
        self.as_ref()?.owned_goal_queue(queue)?.goal(index)
    }
    fn changed(&mut self, (queue, index): (usize, usize), goal: Option<GoalId>) -> bool {
        self.and_then(|u| u.owned_goal_queue(queue)).is_some_and(|q| q.goal(index) != Some(goal))
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> ReplacementQueues for (&mut H, Option<UnitHandle>, &mut crate::World) {
    fn count(&mut self) -> usize {
        self.0.goal_queue_count(self.1, self.2)
    }
    fn goal(&mut self, (queue, index): (usize, usize)) -> Option<Option<GoalId>> {
        (index < self.0.queue_goal_count(self.1, queue, self.2))
            .then(|| self.0.queue_goal_at(self.1, (queue, index), self.2))
    }
    fn changed(&mut self, slot: (usize, usize), goal: Option<GoalId>) -> bool {
        self.0.goal_changed(self.1, goal, slot, self.2)
    }
}

/// The old unit and the one that takes its place.
type UnitPair = (Option<UnitHandle>, Option<UnitHandle>);

impl ReplacementWalk {
    fn next(&mut self, mut queues: impl ReplacementQueues, pairs: &[UnitPair]) -> Option<(Option<GoalId>, UnitPair)> {
        if let Some(goal) = self.previous.take() {
            if !queues.changed((self.queue, self.index), goal) && self.pair < pairs.len() {
                let pair = pairs[self.pair];
                self.pair += 1;
                self.previous = Some(goal);
                return Some((goal, pair));
            }
            self.index += 1;
        }
        while self.queue < queues.count() {
            if let Some(goal) = queues.goal((self.queue, self.index)) {
                self.previous = Some(goal);
                self.pair = 1;
                return Some((goal, pairs[0]));
            }
            self.queue += 1;
            self.index = 0;
        }
        None
    }
}

/// Advance from each player-owned complex unit directly to its first
/// replacement. A goal callback can rewrite the queue and cargo edits may
/// remove the unit, so only keep the handles and walk positions between them.
#[cfg(not(test))]
pub(super) fn replace_player_units(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: crate::ids::PlayerHandle,
    pairs: &[UnitPair],
    sim_world: &mut crate::World,
) -> Option<crate::ids::GroupId> {
    use super::group_obj::GroupRecords;
    use std::ops::ControlFlow::{Break, Continue};
    let mut selection = None;
    let mut previous = 0;
    let mut current = None;
    let mut walk = ReplacementWalk::default();
    let mut host = super::cu_body::game::Game::for_owner(owner);
    while let Some(next) = (|world: &crate::World| {
        selection.get_or_insert_with(|| world.selection_pair(player.raw_u64()).active);
        if pairs.is_empty() {
            return None;
        }
        let unit = *current.get_or_insert_with(|| super::player_body::next_complex_unit(world, player, previous));
        if unit == 0 {
            return None;
        }
        let source = super::unit_queries::UnitQueries { unit, class: None }.resolve(world);
        let Some((goal, pair)) = walk.next(source.unit(), pairs) else {
            let cargo = Query::CargoCount.get(world, unit) > 0 || LinkedUnit::Container.get(world, unit).is_some();
            return Some(Break((unit, cargo)));
        };
        let record = super::goal_obj::GoalRecord::in_world(world, goal);
        let call = record.prepare(goal, super::rust_goal::GoalAction::ReplaceUnit).2;
        Some(Continue((unit, call, pair)))
    })(sim_world)
    {
        match next {
            Continue((unit, call, pair)) => {
                call.replace_for(owner, unit, (UnitHandle::opt_u64(pair.0), UnitHandle::opt_u64(pair.1)), sim_world)
            }
            Break((unit, cargo)) => {
                finish_replacement(&mut host, UnitHandle::from_u64(unit), pairs, cargo, sim_world);
                previous = unit;
                current = None;
                walk = ReplacementWalk::default();
            }
        }
    }
    selection.expect("player selection sampled before replacement")
}

#[cfg(test)]
/// `ReplaceUnits(pairs)`: the replaced units (old -> new) swapped in the goals, the cargo and parts, and the build
/// queue. Each build target uses the first matching pair.
pub fn replace_units<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    pairs: &[UnitPair],
    sim_world: &mut crate::World,
) {
    if pairs.is_empty() {
        return;
    }
    let mut walk = ReplacementWalk::default();
    let cargo = {
        while let Some((goal, pair)) = walk.next((&mut *h, unit, &mut *sim_world), pairs) {
            h.goal_replace(unit, goal, pair, sim_world);
        }
        h.read_record(unit, Query::CargoCount, sim_world) > 0
            || h.read_record(unit, LinkedUnit::Container, sim_world).is_some()
    };

    finish_replacement(h, unit, pairs, cargo, sim_world);
}

fn finish_replacement<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    pairs: &[UnitPair],
    cargo: bool,
    sim_world: &mut crate::World,
) {
    if cargo {
        for &(old, new) in pairs {
            #[cfg(not(test))]
            if (super::cu_cargo::CargoTransfer::Relink { old, new }).run(h.world_owner(), unit, sim_world) {
                h.relink_inactive_part(unit, new, sim_world);
            }
            #[cfg(test)]
            replace_unit(h, unit, old, new, sim_world);
        }
    }
    let mut targets = Vec::new();
    loop {
        let target = pop_build_target(h, unit, sim_world);
        if target.is_none() {
            break;
        }
        targets.push(target);
    }
    for mut target in targets {
        for &(old, new) in pairs {
            if old == target {
                target = new;
                break;
            }
        }
        h.add_build_target_unit(unit, target, sim_world);
    }
}

/// A dead unit adds the new footprint before clearing the old one.
/// Delivering the first change can replace the player or unit, so only
/// retain the old coordinates for the second lookup.
pub(super) enum SightChange {
    Toggle { at: Option<(u32, u32)>, on: bool },
    Move { from: (i32, i32), to: (i64, i64) },
}

#[derive(Debug, PartialEq)]
pub(super) enum SightPlan {
    Circle { player: Option<PlayerHandle>, path: [f32; 5] },
    Footprint { at: Option<(u32, u32)>, on: bool, remove: Option<(u32, u32)> },
}

impl SightChange {
    pub(super) fn plan(self, world: &crate::World, unit: Option<UnitHandle>) -> Option<SightPlan> {
        let (from, to) = match self {
            Self::Toggle { at, on } => return Some(SightPlan::Footprint { at, on, remove: None }),
            Self::Move { from, to } => (from, to),
        };
        let (player, radius) = super::uu_cases::View(world).sight_source(UnitHandle::opt_u64(unit))?;
        let old = (from.0 as u32, from.1 as u32);
        let new = (to.0 as u32, to.1 as u32);
        if i64::from(from.0) == OFF_MAP {
            return Some(SightPlan::Footprint { at: Some(new), on: true, remove: None });
        }
        if to.0 == OFF_MAP {
            return Some(SightPlan::Footprint { at: Some(old), on: false, remove: None });
        }
        if Query::HitPoints.get(world, unit) <= 0 {
            return Some(SightPlan::Footprint { at: Some(new), on: true, remove: Some(old) });
        }
        let size = Query::Class(ClassField::TileSize).get(world, unit);
        let offset = if size > 1 { size as i32 as f32 * 0.5 } else { 0.5 };
        let path = [
            from.0 as f32 + offset,
            from.1 as f32 + offset,
            to.0 as i32 as f32 + offset,
            to.1 as i32 as f32 + offset,
            radius,
        ];
        Some(SightPlan::Circle { player: PlayerHandle::from_u64(player), path })
    }
}

/// `IsPassableBy(other)`: whether a unit may pass this gate (closed and locked rules, the Trojan horse) or tile
/// blocker.
pub(super) fn is_passable_by(
    world: &crate::World,
    unit: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
    other: Option<UnitHandle>,
) -> bool {
    let Some(class) = class else { return true };
    if unit.unit.mHitPoints <= 0 {
        return true;
    }
    if i64::from(class.fields.mCategory) != CATEGORY_GATE {
        return !class.fields.mBlocksTile || unit.complex.mIsFoundation;
    }
    let mut carrier = unit;
    while let Some(previous) = carrier.complex.mPreviousPart.and_then(|id| world.units().get(id)) {
        carrier = previous;
    }
    if carrier.complex.mIsDisabled && !matches!(carrier.complex.mDisabledReason, 0x1a | 0x1c) {
        return false;
    }
    let handle = unit.as_handle();
    if super::uu_cases::View(world).gate_side_part(handle) {
        return false;
    }
    let command = crate::world::UnitView::from_world_handle(world, handle).map_or(0, |u| u.command_type());
    if i64::from(command) != ACTION_CLOSED {
        return true;
    }
    if other.is_none() {
        return false;
    }
    if Query::Hostile(other).get(world, handle) != 0 {
        return Query::Class(ClassField::UnitType).get(world, other) == UNIT_TYPE_X04_TROJAN_HORSE;
    }
    !unit.complex.mIsLocked
}

/// Air reachability can assign a planet and perform path queries. All other
/// domains can be decided while the tile, class and map are still borrowed.
#[derive(Debug, PartialEq)]
pub(crate) enum Continent {
    Different(bool),
    Flight((i64, i64)),
}
impl Continent {
    fn read(world: &crate::World, unit: Option<UnitHandle>, tile: (i64, i64)) -> Self {
        let domains = Query::Class(ClassField::Domains).get(world, unit);
        if domains & MOVEMENT_AIR != 0 {
            return Self::Flight(tile);
        }
        if domains & MOVEMENT_SPACE != 0
            || Query::Class(ClassField::UnitType).get(world, unit) == UNIT_TYPE_SPACE_TURRET
            || !super::rec::MapSource::Order.select(world).is_some_and(|map| map.terrain.is_space_map())
        {
            return Self::Different(false);
        }
        // The standalone terrain may be installed before its planet graph.
        // Until then no separate surface has been identified.
        let Some(manager) = super::rec::order_terrain(world) else {
            assert!(world.standalone_match(), "live continent manager");
            return Self::Different(false);
        };
        let current = manager.unit_region_id_in(world, unit, PathRegion::Surface);
        let point = crate::astar::continent_grid::TilePoint { x: tile.0 as i32, y: tile.1 as i32 };
        Self::Different(current != manager.region_id_in(world, point, PathRegion::Surface))
    }
    pub(crate) fn target(world: &crate::World, unit: Option<UnitHandle>, other: Option<UnitHandle>) -> Self {
        let tile = (Query::TileX.get(world, other), Query::TileY.get(world, other));
        match Self::read(world, unit, tile) {
            Self::Different(true) => Self::Different(different_planet(world, unit, other)),
            result => result,
        }
    }
}

pub(crate) fn different_planet(world: &crate::World, unit: Option<UnitHandle>, other: Option<UnitHandle>) -> bool {
    let kind = Query::Class(ClassField::UnitType).get(world, other);
    if !matches!(kind, UNIT_TYPE_SPACE_DOCK | UNIT_TYPE_SPACE_TURRET | UNIT_TYPE_ORBITAL_SPACE_STATION) {
        return true;
    }
    let planet = Query::Planet.get(world, other);
    // Flight has already failed reachability. Only an identified home
    // planet can override it for a dock, turret or orbital station.
    let Some(manager) = super::rec::order_terrain(world) else {
        assert!(world.standalone_match(), "live continent manager");
        return true;
    };
    i64::from(manager.unit_region_id_in(world, unit, PathRegion::Surface)) != planet
}

#[cfg(test)]
pub enum PlanetDestination {
    Tile([i64; 2]),
    Planet(i64),
}

/// `IsOnOtherContinent(x, y)`: out of reach: unreachable for air, else on another planet of a space map.
#[cfg(test)]
pub fn is_on_other_continent<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: i64,
    y: i64,
    sim_world: &mut crate::World,
) -> bool {
    let s = &mut S { h, unit };
    if s.h.read_record(s.unit, Query::Class(ClassField::Domains), sim_world) & MOVEMENT_AIR != 0 {
        return !s.h.can_get_to(s.unit, (x, y), sim_world);
    }
    s.h.is_space_map(s.unit, sim_world)
        && s.h.read_record(s.unit, Query::Class(ClassField::Domains), sim_world) & MOVEMENT_SPACE == 0
        && s.h.read_record(s.unit, Query::Class(ClassField::UnitType), sim_world) != UNIT_TYPE_SPACE_TURRET
        && s.h.other_planet(s.unit, PlanetDestination::Tile([x, y]), sim_world)
}

/// `IsOnOtherContinentThan(other)`: whether another unit is on another continent (space docks and turrets by their
/// planet).
#[cfg(not(test))]
pub fn is_on_other_continent_than<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    ReachDestination::Unit(other).evaluate(h.world_owner(), unit, sim_world).1
}

#[cfg(test)]
pub fn is_on_other_continent_than<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    let x = h.read_peer(unit, other, Query::TileX, sim_world);
    let y = h.read_peer(unit, other, Query::TileY, sim_world);
    if !is_on_other_continent(h, unit, x, y, sim_world) {
        return false;
    }
    let s = &mut S { h, unit };
    let kind = s.h.read_peer(s.unit, other, Query::Class(ClassField::UnitType), sim_world);
    if kind == UNIT_TYPE_SPACE_DOCK || kind == UNIT_TYPE_SPACE_TURRET || kind == UNIT_TYPE_ORBITAL_SPACE_STATION {
        let planet = s.h.read_peer(s.unit, other, Query::Planet, sim_world);
        return s.h.other_planet(s.unit, PlanetDestination::Planet(planet), sim_world);
    }
    true
}

/// Classify the reach test before any continent, attachment or ray query.
#[derive(Debug, PartialEq)]
enum TileReach {
    Melee(bool),
    Ballistic([f32; 3]),
    Ranged { range: f32, distance_squared: f32 },
}

#[cfg(test)]
fn ballistic(mut read: impl FnMut(Query) -> i64) -> bool {
    let projectile = read(Query::ProjectileClass) as u64;
    projectile != 0
        && matches!(
            read(Query::SelectedClass(crate::ids::UnitClassHandle::from_u64(projectile), ClassField::Category)),
            CATEGORY_PROJECTILE | CATEGORY_BOMB
        )
}

impl TileReach {
    fn plan(self, continent: impl FnOnce() -> Continent) -> (Self, Continent) {
        let check = match self {
            Self::Melee(_) => Continent::Different(false),
            Self::Ranged { range, distance_squared } if distance_squared > range * range => Continent::Different(true),
            _ => continent(),
        };
        (self, check)
    }

    fn read(source: &super::unit_queries::Target<'_>, [x, y]: [i64; 2]) -> Self {
        let world = source.world;
        let unit = source.unit();
        let class = unit.and_then(|u| world.class(u.unit.mUnitClass?));
        if let (Some(actor), Some(melee)) = (unit, class.filter(|c| c.fields.mIsMelee)) {
            return Self::Melee(next_to_tile(
                world,
                [actor.rts.mTileX, actor.rts.mTileY],
                melee.fields.mTileSize,
                [x, y],
            ));
        }
        let (x, y) = (x as i32, y as i32);
        let projectile = class.and_then(|c| world.class(c.links.mProjectileClass?));
        if projectile.is_some_and(|c| matches!(i64::from(c.fields.mCategory), CATEGORY_PROJECTILE | CATEGORY_BOMB)) {
            let point = world
                .map()
                .and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32)))
                .map_or([0.; 3], |tile| [x as f32, y as f32, tile.height()]);
            return Self::Ballistic(point);
        }
        let range = source.stats().map_or(0., |stats| stats.mRange);
        let from = super::unit_geom::physical_xy(unit);
        Self::Ranged { range, distance_squared: super::u12a_small::distance_squared_to_tile(from, x, y) }
    }
    #[cfg(test)]
    fn recorded(
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        [x, y]: [i64; 2],
        sim_world: &mut crate::World,
    ) -> Self {
        use super::cu_records::Trace;
        if h.read_record(unit, Query::Class(ClassField::IsMelee), sim_world) != 0 {
            return Self::Melee(is_next_to_tile(h, unit, x, y, sim_world));
        }
        if ballistic(|q| h.read_record(unit, q, sim_world)) {
            let mut to = [0.; 4];
            h.record(Trace::TileDestination, None, 0, x, y, &mut to, sim_world);
            return Self::Ballistic([to[0], to[1], to[2]]);
        }
        let range = h.read_record(unit, FloatField::Range, sim_world);
        let distance_squared =
            f32::from_bits(h.record(Trace::DistanceSquaredToTile, unit, 0, x, y, &mut [0.; 4], sim_world) as u32);
        Self::Ranged { range, distance_squared }
    }
}

#[cfg(not(test))]
enum ReachDestination {
    Unit(Option<UnitHandle>),
    Tile([i64; 2]),
}

#[cfg(not(test))]
impl ReachDestination {
    /// Classify under a read and promote only flight to a write. Continent
    /// queries can assign a planet, so compare the destination afterward.
    fn evaluate(
        self,
        _owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (Option<TileReach>, bool) {
        use std::ops::ControlFlow::{Break, Continue};
        sim_world.prepare_update(|world| {
            let (reach, continent) = match self {
                Self::Unit(other) => (None, Continent::target(world, unit, other)),
                Self::Tile(tile) => {
                    let actor = super::unit_queries::UnitQueries { unit, class: None }.resolve(world);
                    let (reach, continent) =
                        TileReach::read(&actor, tile).plan(|| Continent::read(world, unit, tile.into()));
                    (Some(reach), continent)
                }
            };
            match continent {
                Continent::Different(result) => Break((reach, result)),
                Continent::Flight((x, y)) => Continue(move |world: &mut crate::World| {
                    let reachable = crate::astar::cm_unit::can_get_to_in(world, unit, (x as i32, y as i32));
                    let different = !reachable
                        && match self {
                            Self::Unit(other) => different_planet(world, unit, other),
                            Self::Tile(_) => true,
                        };
                    (reach, different)
                }),
            }
        })
    }
}

/// Keep the source position live until the attachment callback has finished.
pub fn can_reach_tile<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: i64,
    y: i64,
    sim_world: &mut crate::World,
) -> bool {
    #[cfg(not(test))]
    let (reach, different) = {
        let (reach, different) = ReachDestination::Tile([x, y]).evaluate(h.world_owner(), unit, sim_world);
        (reach.expect("tile reach was sampled"), different)
    };
    #[cfg(test)]
    let (reach, different) = {
        let (reach, continent) = TileReach::recorded(h, unit, [x, y], sim_world)
            .plan(|| Continent::Different(is_on_other_continent(h, unit, x, y, sim_world)));
        let different = match continent {
            Continent::Different(result) => result,
            Continent::Flight(tile) => !h.can_get_to(unit, tile, sim_world),
        };
        (reach, different)
    };
    if different {
        return false;
    }
    match reach {
        TileReach::Melee(adjacent) => adjacent,
        TileReach::Ranged { .. } => true,
        TileReach::Ballistic(to) => {
            h.approach_attach(unit, sim_world);
            h.ballistic_pitch(unit, to, sim_world)
                && (h.read_record(unit, Query::FiresOverWalls, sim_world) != 0
                    || !h.line_blocked(unit, x, y, sim_world))
        }
    }
}

/// `FindAreaTile(land, range)`: the unit's (or its container's) tile, or for a large unit not on a continent of the
/// wanted kind the first tile around it on one. (x, y).
#[cfg(test)]
pub fn find_area_tile<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    land: bool,
    range: i64,
    sim_world: &mut crate::World,
) -> (i64, i64) {
    let s = &mut S { h, unit };
    let mut u = s.h.read_record(s.unit, LinkedUnit::Container, sim_world);
    if u.is_none() {
        u = unit;
    }
    let continent = s.h.continent_at(s.unit, u, sim_world);
    let size = s.h.read_peer(s.unit, u, Query::Class(ClassField::TileSize), sim_world);
    let mut result =
        (s.h.read_peer(s.unit, u, Query::TileX, sim_world), s.h.read_peer(s.unit, u, Query::TileY, sim_world));
    let flag = u8::from(land);
    if size > 1 && (continent == 0 || s.h.continent_category(s.unit, continent, sim_world) != flag) {
        let end_x = s.h.read_record(s.unit, Query::TileX, sim_world) + size + range;
        let end_y = s.h.read_record(s.unit, Query::TileY, sim_world) + size + range;
        let mut x = s.h.read_record(s.unit, Query::TileX, sim_world) - range;
        while x < end_x {
            let mut y = s.h.read_record(s.unit, Query::TileY, sim_world) - range;
            while y < end_y {
                // `(unsigned long)x < gMapWidth`
                if (x as u32 as u64) >= s.h.map_size(s.unit, 0, sim_world) as u64
                    || (y as u32 as u64) >= s.h.map_size(s.unit, 1, sim_world) as u64
                {
                    y += 1;
                    continue;
                }
                let id = s.h.continent_id(x, y, sim_world);
                let other = if id != 0 { s.h.continent_by_id(s.unit, id, sim_world) } else { 0 };
                if other == 0 || s.h.continent_category(s.unit, other, sim_world) != flag {
                    y += 1;
                    continue;
                }
                result = (x, y);
                x = end_x;
                break;
            }
            x += 1;
        }
    }
    result
}

/// `FindNearestTown()`: the player's town containing the unit's tile, else the town whose outline is nearest.
pub fn find_nearest_town<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<TownHandle> {
    find_nearest_town_with_capture(h, unit, crate::astar::area_ops::GeometryCapture::TopLevel, sim_world)
}

pub(super) fn find_nearest_town_with_capture<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    capture: crate::astar::area_ops::GeometryCapture,
    sim_world: &mut crate::World,
) -> Option<TownHandle> {
    h.read_record(unit, NearestTown(capture), sim_world)
}

#[derive(Clone, Copy)]
pub(super) struct NearestTown(pub(super) crate::astar::area_ops::GeometryCapture);

fn closest_town(
    point: crate::astar::hull::EeHullPoint,
    towns: impl IntoIterator<Item = Option<TownHandle>>,
    mut outline: impl FnMut(Option<TownHandle>) -> Option<crate::astar::hull::EeHullPoint>,
) -> Option<TownHandle> {
    let mut result = None;
    let mut best = i32::MAX;
    for town in towns {
        let Some(closest) = outline(town) else {
            return town;
        };
        let distance = crate::astar::hull::distance_squared(point, closest);
        if distance < best {
            result = town;
            best = distance;
        }
    }
    result
}

impl super::cu_records::RecordQuery for NearestTown {
    type Value = Option<TownHandle>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Option<TownHandle> {
        use crate::units::player_lists::PlayerList;
        let unit = world.units().get_by_handle(unit)?;
        let id = unit.rts.mPlayer?;
        let owner = world.player(id).or_else(|| world.player_by_handle(world.player_handle(id)));
        let lists = owner?.lists.as_deref()?;
        let point = crate::astar::hull::EeHullPoint::new(unit.rts.mTileX as i32, unit.rts.mTileY as i32);
        closest_town(point, lists[PlayerList::Towns].iter().map(|&town| TownHandle::from_u64(town)), |town| {
            crate::astar::area_ops::town_outline(world, town, point, self.0)
        })
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64,
    ) -> Option<TownHandle> {
        use crate::astar::hull::EeHullPoint;
        let point = EeHullPoint::new(
            Query::TileX.recorded(peer, &mut read) as i32,
            Query::TileY.recorded(peer, &mut read) as i32,
        );
        let count = Query::TownCount.recorded(peer, &mut read);
        let towns =
            (0..count).map(|i| TownHandle::from_u64(Query::TownAt(i as u32 as usize).recorded(peer, &mut read) as u64));
        closest_town(point, towns, |town| {
            crate::astar::world_view::read_world(|w| crate::astar::area_ops::town_outline(w, town, point, self.0))
        })
    }
}

/// A changed tile only affects waypoint height for fliers and the SP15.
pub(super) fn follows_height(mut field: impl FnMut(ClassField) -> i64) -> bool {
    field(ClassField::Domains) & MOVEMENT_AIR != 0 || field(ClassField::UnitType) == UNIT_TYPE_SP15_SPACE_FIGHTER
}

/// The old tile and collision decision precede even the fast position write
/// for moves with tile updates disabled.
#[derive(Clone, Copy)]
pub(super) struct ContactMove {
    old_tile: u64,
    moved: bool,
}
impl ContactMove {
    fn start(
        step: &mut super::step::UnitStep<'_>,
        to: (i64, i64),
        update: bool,
    ) -> (Self, Option<super::eu_body::MoveOrigin>) {
        let row = step.key.and_then(|id| step.world.units().get(id));
        let old_tile = super::rec::tile_handle_in(step.world, row.and_then(|u| u.rts.mTile));
        let moved = row
            .is_some_and(|u| u.complex.mIsCollidable != 0 && to != (i64::from(u.rts.mTileX), i64::from(u.rts.mTileY)));
        let origin = super::eu_body::begin_move(step.world, step.unit(), to, update);
        (Self { old_tile, moved }, origin)
    }
}

#[cfg(not(test))]
fn swim_animation(world: &crate::World, unit: Option<crate::ids::UnitId>) -> Option<(bool, i64)> {
    let unit = world.units().get(unit?)?;
    Some((super::pm_host::swim_state(world, unit)?, i64::from(unit.complex.mAnimation)))
}
#[cfg(not(test))]
impl ContactMove {
    fn after_contacts(self, step: super::step::UnitStep<'_>) -> Option<(bool, i64)> {
        let (unit, key) = (step.handle, step.key);
        let world = step.world;
        if self.moved {
            super::cu_body::find_contacts_in(world, unit);
        }
        let position = key.and_then(|id| world.units().get(id)?.rts.mTile);
        let tile = super::rec::tile_handle_in(world, position);
        if tile != self.old_tile {
            if let Some((point, _)) =
                super::waypoints::list_in(world, UnitHandle::opt_u64(unit)).and_then(|path| path.path_start())
            {
                if follows_height(|field| Query::Class(field).get(world, unit)) {
                    let class = super::rec::unit_class_handle_in(world, unit);
                    let height = super::ucn_noted::height_at_in(world, class, UnitHandle::opt_u64(unit), point);
                    super::uc_body::UnitEdit::Height(height).apply_in(world, unit);
                }
            }
        }
        swim_animation(world, key)
    }
}

/// Contact release can replace the route. Resolve the live waypoint, flight
/// height and animation together once all contact callbacks have returned.
pub fn move_to_location<H: CuHost + ?Sized>(
    h: &mut H,
    unit: impl Into<UnitRef>,
    x: f32,
    y: f32,
    update: bool,
    sim_world: &mut crate::World,
) {
    let row = unit.into();
    let unit = UnitHandle::from_u64(row.handle);
    #[cfg(test)]
    let old_tile = h.unit_tile(unit, sim_world);
    let tx = h.floor_coordinate(unit, x, sim_world);
    let ty = h.floor_coordinate(unit, y, sim_world);
    let to = (i64::from(tx), i64::from(ty));
    #[cfg(test)]
    let movement = {
        let moved = h.read_record(unit, Query::Collidable, sim_world) != 0
            && (to.0 != h.read_record(unit, Query::TileX, sim_world)
                || to.1 != h.read_record(unit, Query::TileY, sim_world));
        h.move_to_update(unit, update, (tx, ty), sim_world);
        ContactMove { old_tile, moved }
    };
    #[cfg(test)]
    if movement.moved {
        clear_contacts(h, unit, sim_world);
        super::cu_body::find_contacts(h, unit, sim_world);
    }
    #[cfg(not(test))]
    let animation = ContactChange::Move { to, update }.run(h.world_owner(), row, None, sim_world);
    #[cfg(test)]
    let animation = {
        h.follow_waypoint(unit, movement.old_tile, sim_world);
        h.swim_animation(unit, sim_world)
    };
    match animation {
        Some((false, ANIMATION_WALK)) => h.set_animation_state(unit, ANIMATION_SWIM, sim_world),
        Some((true, ANIMATION_SWIM)) => h.set_animation_state(unit, ANIMATION_WALK, sim_world),
        _ => {}
    }
}

impl super::step::UnitStep<'_> {
    /// Update growth, model scale and the collision radius (minimum 0.05).
    pub(crate) fn grow(self, scale: f32) {
        use super::cu_records::RecordQuery;
        let Some(id) = self.key else { return };
        if scale == 1. && FloatField::Growth.resolve(self.world, self.handle) == 1. {
            return;
        }
        let model_scale = FloatField::Scale.resolve(self.world, self.handle);
        let sphere = FloatField::InnerSphere.resolve(self.world, self.handle);
        let Some(unit) = self.world.units_mut().get_mut(id) else { return };
        unit.complex.mGrowth = scale;
        if scale >= 1. {
            unit.physical_model.scale = model_scale;
            unit.complex.mCollisionRadius = sphere;
        } else {
            unit.physical_model.scale = model_scale * scale;
            if sphere > 0. {
                let radius = sphere * scale;
                unit.complex.mCollisionRadius = if radius < 0.05 { 0.05 } else { radius };
            }
        }
    }
}

#[cfg(test)]
pub fn set_growth<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, scale: f32, sim_world: &mut crate::World) {
    let s = &mut S { h, unit };
    if scale == 1.0 && s.h.read_record(s.unit, FloatField::Growth, sim_world) == 1.0 {
        return;
    }
    s.h.write_record(s.unit, Change::Field(Field::Growth(scale)), sim_world);
    if scale >= 1.0 {
        let model_scale = s.h.read_record(s.unit, FloatField::Scale, sim_world);
        s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelScale(model_scale), sim_world);
        let sphere = s.h.read_record(s.unit, FloatField::InnerSphere, sim_world);
        s.h.write_record(s.unit, Change::Field(Field::CollisionRadius(sphere)), sim_world);
    } else {
        let model_scale = s.h.read_record(s.unit, FloatField::Scale, sim_world) * scale;
        s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelScale(model_scale), sim_world);
        if s.h.read_record(s.unit, FloatField::InnerSphere, sim_world) > 0.0 {
            let radius = s.h.read_record(s.unit, FloatField::InnerSphere, sim_world)
                * s.h.read_record(s.unit, FloatField::Growth, sim_world);
            s.h.write_record(s.unit, Change::Field(Field::CollisionRadius(radius)), sim_world);
            if s.h.read_record(s.unit, FloatField::Radius, sim_world) < 0.05 {
                s.h.write_record(s.unit, Change::Field(Field::CollisionRadius(0.05)), sim_world);
            }
        }
    }
}

/// One live marching or square icon may consume one pending retirement.
/// The effect list determines their order, independently of drawing.
/// Keep the signed test used by the original icon step, including on load.
#[must_use]
pub(crate) struct PendingAreaIcon {
    unit: crate::ids::UnitId,
    count: u32,
}

impl PendingAreaIcon {
    pub fn read(world: &crate::World, unit: crate::ids::UnitId) -> Option<Self> {
        let count = world.units().get(unit)?.complex.mNumAreaEffects;
        ((count as i32) > 0).then_some(Self { unit, count })
    }

    /// Commit immediately after the read. A stale decision may never write
    /// another unit's counter or undo a subsequent change.
    pub fn consume(self, world: &mut crate::World) {
        if let Some(unit) = world.units_mut().get_mut(self.unit) {
            let count = &mut unit.complex.mNumAreaEffects;
            if *count == self.count {
                *count -= 1;
            }
        }
    }
}

/// One transaction runs until the next effect installation. Never carry
/// an upgrade or a unit reference across the installation callbacks.
fn count_effect(first: bool) -> Change {
    Change::Field(if first { Field::ResetEffectCount } else { Field::CountEffect })
}

fn next_effect(mut step: super::step::UnitStep<'_>, slots: &mut std::ops::Range<usize>) -> Option<AreaTemplate> {
    step.change(count_effect(slots.start == 0));
    let unit = step.world.units().get(step.key?)?;
    let stats = crate::ids::StatsHandle::opt_u64(unit.unit.mStats);
    slots.find_map(|slot| AreaTemplate::read(step.world, stats, slot))
}

/// Leave the unit's complete list visible during its release callbacks.
/// Resume on the live unit before clearing it or resolving another template.
pub(super) struct UnitEffects {
    pub(super) unit: Option<UnitHandle>,
    lists: &'static [UnitEffectList],
    released: Option<UnitEffectList>,
    phase: EffectPhase,
}

enum EffectPhase {
    Strongest,
    Replace(EeAreaEffectList),
    Clear,
    Rebuild(std::ops::Range<usize>),
    #[cfg(not(test))]
    Place(InitialPlacement, std::ops::Range<usize>),
}

pub(super) enum EffectWork {
    Release(AreaLinks),
    Install(Option<UnitHandle>, AreaTemplate),
}

impl EffectWork {
    pub(super) fn deliver(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        match self {
            Self::Release(links) => links.release(owner, sim_world),
            Self::Install(unit, template) => {
                if let Some(unit) = unit {
                    template.records.install_generated(owner, unit, template.variant, sim_world);
                }
            }
        }
    }
}

impl UnitEffects {
    pub(super) fn death(unit: Option<UnitHandle>) -> Self {
        use UnitEffectList::*;
        Self { unit, lists: &[Affecting, Generated], released: None, phase: EffectPhase::Strongest }
    }
    pub(super) fn copy_source(unit: Option<UnitHandle>) -> Self {
        use UnitEffectList::*;
        Self { unit, lists: &[Generated, Affecting], released: None, phase: EffectPhase::Clear }
    }
    pub(super) fn rebuild(unit: Option<UnitHandle>) -> Self {
        Self { unit, lists: &[UnitEffectList::Generated], released: None, phase: EffectPhase::Rebuild(0..4) }
    }
    #[cfg(not(test))]
    pub(super) fn place(unit: Option<UnitHandle>, initial: InitialPlacement) -> Self {
        Self { unit, lists: &[], released: None, phase: EffectPhase::Place(initial, 0..4) }
    }

    pub(super) fn advance(&mut self, world: &mut crate::World) -> Option<EffectWork> {
        use super::step::UnitStep;
        if matches!(self.phase, EffectPhase::Strongest) {
            if let Some((links, kept)) = self.unit.and_then(|unit| AreaLinks::select(world, unit)) {
                self.phase = EffectPhase::Replace(kept);
                return Some(EffectWork::Release(links));
            }
            self.phase = EffectPhase::Clear;
        }
        if let EffectPhase::Replace(kept) = &mut self.phase {
            UnitStep::for_tick(world, self.unit).change(Change::Field(Field::ReplaceAffecting(std::mem::take(kept))));
            self.phase = EffectPhase::Clear;
        }
        if let Some(list) = self.released.take() {
            super::uc_body::UnitEdit::ClearReleasedEffects(list).apply_in(world, self.unit);
        }
        while let Some((&list, rest)) = self.lists.split_first() {
            self.lists = rest;
            let links = self.unit.and_then(|unit| AreaLinks::clear_unit(world, unit, list));
            if let Some(links) = links {
                self.released = Some(list);
                return Some(EffectWork::Release(links));
            }
        }
        let template = match &mut self.phase {
            EffectPhase::Rebuild(slots) => next_effect(UnitStep::for_tick(world, self.unit), slots)?,
            #[cfg(not(test))]
            EffectPhase::Place(initial, slots) => initial.next(UnitStep::for_tick(world, self.unit), slots)?,
            _ => return None,
        };
        Some(EffectWork::Install(self.unit, template))
    }

    #[cfg(not(test))]
    pub(super) fn final_placement(&self) -> bool {
        // Initial placement has no final count increment.
        matches!(&self.phase, EffectPhase::Place(_, slots) if slots.is_empty())
    }
}

/// `MakeAreaEffects()`: the unit's area effects made again from the four templates of its stats.
pub fn make_area_effects<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    UnitEffects::rebuild(unit).run(h.world_owner(), sim_world);
    #[cfg(test)]
    {
        h.clear_effects(unit, UnitEffectList::Generated, sim_world);
        let mut slots = 0..4;
        loop {
            h.write_record(unit, count_effect(slots.start == 0), sim_world);
            let Some(template) = slots.find_map(|slot| h.stats_area_template(unit, slot, sim_world)) else { break };
            h.install_area_effect(unit, template, sim_world);
        }
    }
}

/// Freeze the queue range before the first goal callback.
#[derive(Clone, Copy)]
struct SquadronQueues;

impl super::cu_records::RecordQuery for SquadronQueues {
    type Value = std::ops::RangeInclusive<i64>;

    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let power = crate::tech_consts::EECivPowerID::kCivPowerParatroopers as i32;
        let extra = super::player_civ::has_power_in(
            world,
            super::player_units::Roster::OwnerOf(UnitHandle::opt_u64(unit)),
            power,
        );
        1..=3 + i64::from(extra)
    }

    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> Self::Value {
        let extra = read(super::cu_records::Trace::HasParatroopers, 0, 0) != 0;
        1..=3 + i64::from(extra)
    }
}

/// `QueueSquadronGoals(goal, clone)`: the goal (or clones of it) queued on the squadron queues.
pub fn queue_squadron_goals<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
    clone: bool,
    sim_world: &mut crate::World,
) {
    let s = &mut S { h, unit };
    for i in s.h.read_record(s.unit, SquadronQueues, sim_world) {
        let g = if !clone && i <= 1 { goal } else { s.h.goal_clone(s.unit, goal, sim_world) };
        if s.h.queued_goal(s.unit, i, sim_world).is_some() {
            s.h.queue_goal(s.unit, (g, i), sim_world);
        } else {
            s.h.set_goal(s.unit, g, (false, i), sim_world);
        }
    }
}

/// `SetSquadronGoals(goal, clone)`: the squadron queues' goals replaced by the goal or clones of it.
pub fn set_squadron_goals<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
    clone: bool,
    sim_world: &mut crate::World,
) {
    for i in h.read_record(unit, SquadronQueues, sim_world) {
        clear_goals(h, unit, i, sim_world);
        let s = &mut S { h: &mut *h, unit };
        s.h.clear_goal_queue(s.unit, i as usize, sim_world);
        if !clone && i <= 1 {
            s.h.set_goal(s.unit, goal, (false, i), sim_world);
        } else {
            let g = s.h.goal_clone(s.unit, goal, sim_world);
            s.h.set_goal(s.unit, g, (false, i), sim_world);
        }
    }
}

mod area_collect;
#[cfg(not(test))]
pub(crate) use area_collect::Cursor as GeneratedEffects;

#[cfg(test)]
fn collection<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<area_collect::Collection> {
    use ee_base::math::types::Ge2DPoint;
    let s = &mut S { h, unit };
    let mut radius = 0.0f32;
    let player = s.h.read_record(s.unit, Query::PlayerId, sim_world);
    if s.h.generated_count(s.unit, sim_world) == 0 || s.h.read_record(s.unit, Query::Built, sim_world) == 0 {
        return None;
    }
    let mut k = 0;
    while k < s.h.generated_count(s.unit, sim_world) {
        let r = s.h.area_effect_radius(s.unit, k, sim_world);
        if r > radius {
            radius = r;
        }
        k += 1;
    }
    let [x, y] = s.h.effect_origin(unit)?;
    Some(area_collect::Collection { source: unit, radius, point: Ge2DPoint { x, y }, player: player as i32 })
}

/// The first matching effect can grant immunity even if its graphic is zero.
pub(super) fn get_effect<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    kind: i64,
    sim_world: &mut crate::World,
) -> Option<usize> {
    h.affecting_graphic(unit, kind, sim_world)
}

pub(crate) fn matching_graphic(
    links: impl IntoIterator<Item = crate::ids::AreaEffectHandle>,
    kind: i64,
    mut template: impl FnMut(crate::ids::AreaEffectHandle) -> (i32, Option<crate::ids::AreaGraphicHandle>),
) -> Option<usize> {
    for effect in links {
        let (effect_kind, graphic) = template(effect);
        if i64::from(effect_kind) == kind {
            return Some(crate::ids::AreaGraphicHandle::opt_raw(graphic));
        }
    }
    None
}

pub fn immunity_graphic(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> Option<usize> {
    super::rec::with_world_unit_in(owner, unit, |world, _, u| immunity_graphic_in(world, u), sim_world)?
}

pub(crate) fn immunity_graphic_in(world: &crate::World, u: &crate::world::Unit) -> Option<usize> {
    use crate::tech::area_effect::EE_AREA_EFFECT_CALAMITY_IMMUNITY;
    graphic_in(world, u, super::cu_records::AffectingGraphic(i64::from(EE_AREA_EFFECT_CALAMITY_IMMUNITY)))
}

pub(super) fn graphic_in(
    world: &crate::World,
    u: &crate::world::Unit,
    query: super::cu_records::AffectingGraphic,
) -> Option<usize> {
    matching_graphic(UnitEffectList::Affecting.get(&u.complex).items.iter().copied(), query.0, |effect| {
        world.area_effects.affecting_template(effect)
    })
}

/// `PopBuildTarget()`: the citizen's build queue popped until a still-valid unit comes out (0 when it runs out).
pub fn pop_build_target<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    #[cfg(not(test))]
    {
        drain_build_targets(h.world_owner(), super::step::StepUnit::Handle(unit), TargetDrain::Pop, sim_world)
    }
    #[cfg(test)]
    loop {
        let (target, valid) = (h.read_record(unit, Query::TargetCount, sim_world) > 0).then(|| {
            let target = h.read_record(unit, LinkedUnit::BuildTarget(0), sim_world);
            h.write_record(unit, Change::Field(Field::RemoveTarget(0)), sim_world);
            (target, h.read_peer(unit, target, Query::Valid, sim_world) != 0)
        })?;
        h.dereference(unit, target, sim_world);
        if valid && target.is_some() {
            return target;
        }
    }
}

impl super::step::UnitStep<'_> {
    /// Remove the entry before releasing its holder. Even a stale link must
    /// leave the queue, and popping the last entry keeps the shift flag.
    fn pop_target(&mut self) -> Option<(Option<UnitHandle>, bool)> {
        let queue = &mut self.world.units_mut().get_mut(self.key?)?.complex.mCitizenBuildQueue;
        if queue.is_empty() {
            return None;
        }
        let target = queue.remove(0).and_then(|id| self.world.units().get(id));
        Some(target.map_or((None, false), |unit| (unit.key(), unit.rts.mIsValid)))
    }
}

/// Spend health and start the fanaticism timer during member admission.
/// If the selected unit needs an icon refresh, tint it after that callback.
pub(crate) fn go_fanatic(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
) -> Option<crate::world::ui_posts::IconRefresh> {
    use ee_data::world_constants::EEWorldConstant;
    let key = world.units().id_of_handle(unit)?;
    if world.units().get(key)?.complex.mCloaked != 0 {
        return None;
    }
    let rule = world.data.entry(EEWorldConstant::kWorldFanaticism as u32);
    let time = world.simulation_time_ms();
    let record = world.units_mut().get_mut(key)?;
    record.complex.mCloaked = time.wrapping_add(rule.mLongValue as u32);
    let points = ((1.0 - rule.mFloatValue) * record.unit.mHitPoints as f32) as i32;
    if let Some(ui) = super::eu_body::set_points_in(world, UnitHandle::opt_u64(unit), i64::from(points.max(1))) {
        return Some(ui);
    }
    super::uc_body::UnitEdit::Tinted(true).apply_in(world, unit);
    None
}

/// `CanDelete()`: whether the unit may be deleted (a built unit of the citizen tech's types not with one capitol).
pub fn can_delete(world: &crate::World, unit: Option<UnitHandle>) -> bool {
    Query::Deletable.get(world, unit) != 0
        && !(super::tech_cases::citizen_tech_has_type(world, UnitHandle::opt_u64(unit))
            && Query::Built.get(world, unit) != 0
            && Query::Capitols.get(world, unit) == 1)
}

impl super::step::UnitStep<'_> {
    /// An explicit holder can differ from the unit's own reciprocal link.
    /// Remove only the first match and defer any destructor until after removal.
    pub(crate) fn detach_held(
        self,
        holder: Option<Option<UnitHandle>>,
    ) -> (bool, Option<super::cu_records::FinalRelease>) {
        let holder = holder.unwrap_or_else(|| LinkedUnit::Holder.get(self.world, self.handle));
        let index = Query::FindHeld(self.handle).get(self.world, holder);
        let Ok(index) = usize::try_from(index) else { return (false, None) };
        super::step::UnitStep::for_tick(self.world, holder).change(Change::Field(Field::RemoveHeld(index)));
        (true, super::cu_records::FinalRelease::take(self.world, self.handle))
    }
}

#[cfg(test)]
pub fn release_held<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    let s = &mut S { h, unit };
    let index = s.h.read_record(s.unit, Query::FindHeld(other), sim_world);
    if index < 0 {
        return false;
    }
    s.h.write_record(s.unit, Change::Field(Field::RemoveHeld(index as usize)), sim_world);
    s.h.dereference(s.unit, other, sim_world);
    true
}

/// Stop the reverse traversal only when a destructor can reenter gameplay.
/// A reciprocal release suspends before clearing the holder and rereading
/// the live slot. A target release resumes at the previous slot.
pub(super) struct HeldRelease {
    pub(super) owner: crate::ids::UnitId,
    before: usize,
    reciprocal: Option<crate::ids::UnitId>,
    release: FinalRelease,
}

impl HeldRelease {
    pub(super) fn next(
        world: &mut crate::World,
        owner: crate::ids::UnitId,
        before: usize,
        reset: bool,
    ) -> Option<Self> {
        Self::advance(world, owner, before, None, reset)
    }

    fn advance(
        world: &mut crate::World,
        owner: crate::ids::UnitId,
        mut before: usize,
        mut reciprocal: Option<crate::ids::UnitId>,
        reset: bool,
    ) -> Option<Self> {
        loop {
            let target = if let Some(held) = reciprocal.take() {
                if let Some(held) = world.units_mut().get_mut(held) {
                    held.complex.mHolder = None;
                }
                let link = world.units().get(owner)?.complex.mHeldUnits.get(before).copied().flatten();
                link.and_then(|id| world.units().key_of(id))
            } else {
                let holder = world.units().get(owner)?;
                let next =
                    holder.complex.mHeldUnits.iter().take(before).enumerate().rev().find_map(|(index, &link)| {
                        let id = link?;
                        Some((index, id, world.units().get(id)?))
                    });
                let Some((index, id, held)) = next else {
                    let cx = &mut world.units_mut().get_mut(owner)?.complex;
                    cx.mHeldUnits.clear();
                    if reset {
                        super::cu_life::reset_after_release(cx);
                    }
                    return None;
                };
                before = index;
                if held.complex.mHolder == Some(owner) {
                    reciprocal = Some(id);
                    let handle = holder.key();
                    if let Some(release) = FinalRelease::take(world, handle) {
                        return Some(Self { owner, before, reciprocal, release });
                    }
                    continue;
                }
                held.key()
            };
            if let Some(release) = FinalRelease::take(world, target) {
                return Some(Self { owner, before, reciprocal: None, release });
            }
        }
    }

    #[cfg(not(test))]
    pub(super) fn finish_reset(self, session: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let (owner, phase, release) = self.into_parts();
        release.finish(session, sim_world);
        UnitRelease::Holders(HolderCleanup::Reset, phase).run_release(
            &mut super::cu_body::game::Game::for_owner(session),
            super::step::StepUnit::Retained(owner),
            sim_world,
        );
    }

    fn into_parts(self) -> (crate::ids::UnitId, HolderPhase, FinalRelease) {
        (self.owner, HolderPhase::Children { before: self.before, reciprocal: self.reciprocal }, self.release)
    }
}

#[derive(Clone, Copy)]
pub(super) enum HolderCleanup {
    Death,
    Invalidate,
    Reset,
}

pub(super) enum HolderPhase {
    Start,
    ReleaseParent(LinkDrain),
    Children { before: usize, reciprocal: Option<crate::ids::UnitId> },
}

impl HolderCleanup {
    /// Detach a child before releasing its parent. Both references can be
    /// final, so the reciprocal link must remain visible across destruction.
    /// A holder without a parent releases children in reverse order instead.
    fn advance(
        self,
        mut step: super::step::UnitStep<'_>,
        mut phase: HolderPhase,
    ) -> std::ops::ControlFlow<bool, (crate::ids::UnitId, HolderPhase, FinalRelease)> {
        use std::ops::ControlFlow::{Break, Continue};
        let Some(key) = step.key else { return Break(false) };
        let unit = step.handle;
        if matches!(phase, HolderPhase::Start) {
            match self {
                Self::Death => {
                    step.change(Change::Field(Field::ClearGarrison));
                }
                Self::Invalidate => {
                    step.change(Change::Field(Field::ClearActiveGoal));
                    step.change(Change::Field(Field::ClearGoal));
                }
                Self::Reset => {}
            }
            let holder = LinkedUnit::Holder.get(step.world, unit);
            if holder.is_none() || matches!(self, Self::Reset) {
                phase = HolderPhase::Children { before: usize::MAX, reciprocal: None };
            } else {
                let (_, last) = super::step::UnitStep::for_tick(step.world, unit).detach_held(Some(holder));
                if let Some(last) = last {
                    return Continue((key, HolderPhase::ReleaseParent(LinkDrain::default()), last));
                }
                phase = HolderPhase::ReleaseParent(LinkDrain::default());
            }
        }
        if let HolderPhase::Children { before, reciprocal } = phase {
            if let Some(next) = HeldRelease::advance(step.world, key, before, reciprocal, matches!(self, Self::Reset)) {
                return Continue(next.into_parts());
            }
        } else if let HolderPhase::ReleaseParent(mut drain) = phase {
            if let Some(last) = drain.advance(super::step::UnitStep::retained(step.world, key), &[LinkSlot::Holder]) {
                return Continue((key, HolderPhase::ReleaseParent(drain), last));
            }
        }
        if matches!(self, Self::Invalidate) {
            step.change(Change::Field(Field::ClearIgnored));
            return Break(Query::Sound.get(step.world, unit) != 0);
        }
        Break(false)
    }
}

/// Invalidation clears the ordinary links, detached contacts and both
/// sides of the holder relationship in order. Resume detached contacts
/// even if the owner disappears. Once holder cleanup starts, only the
/// retained generation may receive subsequent writes. Death clears contacts
/// before killing passengers and leaves the garrison visible during kills.
pub(super) enum UnitRelease {
    Links(LinkDrain),
    Invalidate(LinkDrain),
    Death,
    Contacts(Option<ContactDrain>, HolderCleanup),
    Cargo { loss: super::cu_cargo::CargoLoss, dying: bool },
    Holders(HolderCleanup, HolderPhase),
}

pub(super) enum ReleasePause {
    Last(super::step::StepUnit, FinalRelease),
    Kill(Option<UnitHandle>),
    Commit,
}

impl UnitRelease {
    pub(super) fn advance(
        &mut self,
        mut step: super::step::UnitStep<'_>,
        slots: &[LinkSlot],
    ) -> std::ops::ControlFlow<bool, ReleasePause> {
        use super::cu_cargo::CargoLoss;
        use super::step::{StepUnit, UnitStep};
        use std::ops::ControlFlow::{Break, Continue};
        let unit = step.handle;
        loop {
            match self {
                Self::Links(links) => {
                    return match links.advance(step, slots) {
                        Some(last) => Continue(ReleasePause::Last(StepUnit::Handle(unit), last)),
                        None => Break(false),
                    }
                }
                Self::Invalidate(links) => {
                    if let Some(last) = links.advance(UnitStep::for_tick(step.world, unit), slots) {
                        return Continue(ReleasePause::Last(StepUnit::Handle(unit), last));
                    }
                    *self = Self::Contacts(step.detach_contacts(), HolderCleanup::Invalidate);
                }
                Self::Death => {
                    *self = Self::Contacts(step.detach_contacts(), HolderCleanup::Death);
                }
                Self::Contacts(contacts, kind) => {
                    if let Some(last) = contacts.as_mut().and_then(|batch| batch.advance(step.world, unit)) {
                        return Continue(ReleasePause::Last(StepUnit::Handle(unit), last));
                    }
                    if matches!(kind, HolderCleanup::Death) {
                        *self = Self::Cargo { loss: CargoLoss::Passengers { killed: None }, dying: true };
                        if step.world.has_outputs() {
                            return Continue(ReleasePause::Commit);
                        }
                    } else {
                        *self = Self::Holders(*kind, HolderPhase::Start);
                    }
                }
                Self::Cargo { loss, dying } => {
                    // Count the previous death and consult the live tail only
                    // after its kill callback. A surviving carrier keeps its
                    // garrison and held links, even if it just lost all cargo.
                    if let Some(cargo) = loss.advance(UnitStep::for_tick(step.world, unit)) {
                        *loss = CargoLoss::Passengers { killed: Some(cargo) };
                        return Continue(ReleasePause::Kill(cargo));
                    }
                    if !*dying {
                        return Break(false);
                    }
                    *self = Self::Holders(HolderCleanup::Death, HolderPhase::Start);
                    if step.world.has_outputs() {
                        return Continue(ReleasePause::Commit);
                    }
                }
                Self::Holders(kind, phase) => {
                    return match kind.advance(step, std::mem::replace(phase, HolderPhase::Start)) {
                        Break(sound) => Break(sound),
                        Continue((key, next, last)) => {
                            *phase = next;
                            Continue(ReleasePause::Last(StepUnit::Retained(key), last))
                        }
                    };
                }
            }
        }
    }
}

#[test]
fn invalidation_drains_contacts_before_removing_live_holder_links() {
    use super::step::{StepUnit, UnitStep};
    use crate::world::Unit;
    use std::ops::ControlFlow::{Break, Continue};
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (_, peer) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (holder, parent) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    world.units_mut().get_mut(key).unwrap().add_contact_head(peer);
    let mut plain = UnitRelease::Links(LinkDrain::default());
    assert!(matches!(plain.advance(UnitStep::for_tick(&mut world, unit), &[LinkSlot::Owner]), Break(false)));
    assert_eq!(world.units().get(key).unwrap().contacts(), &[peer]);
    let mut pass = UnitRelease::Invalidate(LinkDrain::default());
    let Continue(ReleasePause::Last(StepUnit::Handle(original), last)) =
        pass.advance(UnitStep::for_tick(&mut world, unit), &[])
    else {
        panic!("expected contact destruction");
    };
    assert_eq!((original, last.unit), (UnitHandle::from_u64(unit), UnitHandle::from_u64(peer)));
    assert!(world.units().get(key).unwrap().contacts().is_empty());
    // The contact destructor installs a holder. The resumed edit must
    // account for that link before clearing ignored units and sound.
    world.units_mut().get_mut(key).unwrap().complex.mHolder = Some(holder);
    world.units_mut().get_mut(holder).unwrap().complex.mHeldUnits.push(Some(key));
    world.units_mut().set_holders(key, 2);
    let Continue(ReleasePause::Last(StepUnit::Retained(original), last)) =
        pass.advance(UnitStep::for_tick(&mut world, unit), &[])
    else {
        panic!("expected parent destruction");
    };
    assert_eq!((original, last.unit), (key, UnitHandle::from_u64(parent)));
    assert!(world.units().get(holder).unwrap().complex.mHeldUnits.is_empty());
    assert!(matches!(pass.advance(UnitStep::retained(&mut world, key), &[]), Break(false)));
    assert!(world.units().get(key).unwrap().complex.mHolder.is_none());
}

#[cfg(test)]
pub fn release_held_units<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    let s = &mut S { h, unit };
    let mut i = s.h.read_record(s.unit, Query::HeldCount, sim_world) - 1;
    while i >= 0 {
        if s.h.read_record(s.unit, Query::HeldByUnit(i as usize), sim_world) != 0 {
            s.h.held_clear_holder(s.unit, i, sim_world);
        }
        s.h.held_dereference(s.unit, i, sim_world);
        i -= 1;
    }
    s.h.write_record(s.unit, Change::Field(Field::ClearHeld), sim_world);
}

/// The production queue and the citizen's build targets are separate.
/// Only a production reset clears both.
#[derive(Clone, Copy)]
pub enum BuildQueueStep {
    Start,
    ResetProduction,
    RemoveFront,
}

impl crate::units::step::UnitStep<'_> {
    pub(super) fn build_queue(&mut self, step: BuildQueueStep) -> Option<Option<UnitHandle>> {
        let cx = &mut self.world.units_mut().get_mut(self.key?)?.complex;
        match step {
            BuildQueueStep::Start => {}
            BuildQueueStep::ResetProduction => cx.mBuildQueue.clear(),
            BuildQueueStep::RemoveFront if cx.mCitizenBuildQueue.is_empty() => {}
            BuildQueueStep::RemoveFront => {
                cx.mCitizenBuildQueue.remove(0);
            }
        }
        let Some(&target) = cx.mCitizenBuildQueue.first() else {
            cx.mHasShiftQueuedBuild = false;
            return None;
        };
        // Even a missing link still occupies a slot that must be removed.
        Some(target.and_then(|id| self.world.units().key_of(id)))
    }

    pub(super) fn drain_targets(mut self, mut action: BuildQueueStep) -> Option<FinalRelease> {
        while let Some(target) = self.build_queue(action) {
            if let Some(last) = FinalRelease::take(self.world, target) {
                return Some(last);
            }
            action = BuildQueueStep::RemoveFront;
        }
        None
    }
}

impl super::step::UnitStep<'_> {
    /// A pop unlinks first and preserves the shift flag. Release ordinary
    /// holders in place. A destructor can still mutate the remaining queue.
    fn pop_valid_target(mut self) -> (Option<UnitHandle>, Option<FinalRelease>) {
        while let Some((target, valid)) = self.pop_target() {
            let release = FinalRelease::take(self.world, target);
            if valid || release.is_some() {
                return (if valid { target } else { None }, release);
            }
        }
        (None, None)
    }
}

#[derive(Clone, Copy)]
pub(super) enum TargetDrain {
    Clear(BuildQueueStep),
    Pop,
}

#[cfg(not(test))]
impl From<BuildQueueStep> for TargetDrain {
    fn from(action: BuildQueueStep) -> Self {
        Self::Clear(action)
    }
}

/// A clear retains the front through its destructor and returns the builder.
/// A pop releases the detached front and returns the first valid target.
#[cfg(not(test))]
pub(super) fn drain_build_targets(
    owner: &dyn crate::world::game_hooks::GameWorld,
    builder: super::step::StepUnit,
    action: impl Into<TargetDrain>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    BuildDrain { builder: Some(builder), action: action.into(), original: None }.run(owner, sim_world)
}

struct BuildDrain {
    builder: Option<super::step::StepUnit>,
    action: TargetDrain,
    original: Option<Option<UnitHandle>>,
}

impl UnitTransition for BuildDrain {
    type Output = Option<UnitHandle>;
    type Call = std::convert::Infallible;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        use super::step::{StepUnit, UnitStep};
        let (key, (result, pending)) = {
            let step = UnitStep::resolve(world, self.builder.take().unwrap());

            let unit = *self.original.get_or_insert(step.handle);
            (
                step.key,
                match self.action {
                    TargetDrain::Pop => step.pop_valid_target(),
                    TargetDrain::Clear(phase) => (unit, step.drain_targets(phase)),
                },
            )
        };
        let Some(last) = pending else { return ControlFlow::Break(result) };
        match self.action {
            TargetDrain::Pop if result.is_some() => return ControlFlow::Continue(Pause::ReleaseLast(last, result)),
            TargetDrain::Pop => self.builder = Some(StepUnit::Handle(self.original.unwrap())),
            TargetDrain::Clear(_) => {
                self.builder = Some(StepUnit::Retained(key.expect("released target of a live builder")));
                self.action = TargetDrain::Clear(BuildQueueStep::RemoveFront);
            }
        }
        ControlFlow::Continue(Pause::Release(last))
    }
    fn deliver(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        never: Self::Call,
        _sim_world: &mut crate::World,
    ) -> Option<Self::Output> {
        match never {}
    }
}

#[cfg(test)]
fn drain_build_targets<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    mut step: BuildQueueStep,
    sim_world: &mut crate::World,
) {
    while let Some(target) = h.build_queue(unit, step, sim_world) {
        h.citizen_front_dereference(unit, target, sim_world);
        step = BuildQueueStep::RemoveFront;
    }
}

pub fn clear_build_targets<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(test)]
    drain_build_targets(h, unit, BuildQueueStep::Start, sim_world);
    #[cfg(not(test))]
    drain_build_targets(h.world_owner(), super::step::StepUnit::Handle(unit), BuildQueueStep::Start, sim_world);
}

pub(super) fn clear_production<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(test)]
    drain_build_targets(h, unit, BuildQueueStep::ResetProduction, sim_world);
    #[cfg(not(test))]
    drain_build_targets(
        h.world_owner(),
        super::step::StepUnit::Handle(unit),
        BuildQueueStep::ResetProduction,
        sim_world,
    );
}

/// A detached list still owns each peer reference. We can unlink its
/// first reciprocal contact immediately, but releasing either reference
/// may change every later peer, even recursively clearing a pending list.
pub(super) struct ContactDrain {
    first: Option<UnitHandle>,
    reciprocal: bool,
    pending: std::vec::IntoIter<Option<UnitHandle>>,
}

impl ContactDrain {
    fn begin(peers: Vec<Option<UnitHandle>>, unlink: impl FnOnce(Option<UnitHandle>) -> bool) -> Option<Self> {
        let mut pending = peers.into_iter();
        let first = pending.find(|&peer| peer.is_some())?;
        Some(Self { first, reciprocal: unlink(first), pending })
    }
}

impl crate::units::step::UnitStep<'_> {
    // A handle can remain allocated after its player has removed it from
    // the ID bucket. Check membership immediately before detaching.
    fn detach_loaded_contacts(&mut self, saved_id: u32) -> Option<ContactDrain> {
        if crate::units::uu_cases::world_unit_in(self.world, saved_id) != UnitHandle::opt_u64(self.handle) {
            return None;
        }
        self.detach_contacts()
    }

    pub(super) fn detach_contacts(&mut self) -> Option<ContactDrain> {
        let peers = self.world.units_mut().get_mut(self.key?)?.take_contacts();
        let peers = peers.into_iter().map(UnitHandle::from_u64).collect();
        ContactDrain::begin(peers, |peer| {
            self.world
                .units_mut()
                .get_by_handle_mut(peer)
                .is_some_and(|other| other.remove_contact(UnitHandle::opt_u64(self.handle)))
        })
    }
}

impl ContactDrain {
    /// Drop both references for a pair before touching the next peer.
    /// A final release may recursively clear or rebuild later contacts.
    fn advance(&mut self, world: &mut crate::World, unit: Option<UnitHandle>) -> Option<FinalRelease> {
        loop {
            if self.reciprocal {
                self.reciprocal = false;
                if let Some(last) = FinalRelease::take(world, unit) {
                    return Some(last);
                }
            }
            let peer = std::mem::take(&mut self.first);
            if peer.is_some() {
                if let Some(last) = FinalRelease::take(world, peer) {
                    return Some(last);
                }
            }
            self.first = self.pending.find(|&peer| peer.is_some())?;
            self.reciprocal = unit.is_some()
                && world
                    .units_mut()
                    .get_by_handle_mut(self.first)
                    .is_some_and(|other| other.remove_contact(UnitHandle::opt_u64(unit)));
        }
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(super) enum ContactChange {
    Clear,
    Load(u32),
    Move { to: (i64, i64), update: bool },
    Place,
}

#[cfg(not(test))]
impl ContactChange {
    pub(super) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl Into<UnitRef>,
        drain: Option<ContactDrain>,
        sim_world: &mut crate::World,
    ) -> Option<(bool, i64)> {
        Contacts { change: self, unit: unit.into(), drain, movement: None }.run(owner, sim_world)
    }
}

#[cfg(not(test))]
struct Contacts {
    change: ContactChange,
    unit: UnitRef,
    drain: Option<ContactDrain>,
    movement: Option<ContactMove>,
}

#[cfg(not(test))]
impl UnitTransition for Contacts {
    type Output = Option<(bool, i64)>;
    type Call = (super::eu_body::MoveOrigin, (i64, i64));
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        let mut step = super::step::UnitStep::for_tick(world, self.unit);
        let unit = self.unit.handle;
        // A same-tile or position-only move needs no collision callback.
        // Keep the old tile across visibility and final-release callbacks.
        if let ContactChange::Move { to, update } = self.change {
            if self.movement.is_none() {
                let (change, origin) = ContactMove::start(&mut step, to, update);
                self.movement = Some(change);
                if let Some(origin) = origin {
                    return ControlFlow::Continue(Pause::Call((origin, to)));
                }
            }
        }
        if self.drain.is_none() {
            if let Some(change) = self.movement.filter(|change| !change.moved) {
                return ControlFlow::Break(change.after_contacts(step));
            }
            match self.change {
                ContactChange::Load(id) => {
                    self.drain = step.detach_loaded_contacts(id);
                }
                ContactChange::Place => return ControlFlow::Break(None),
                _ => self.drain = step.detach_contacts(),
            }
        }
        if let Some(last) = self.drain.as_mut().and_then(|batch| batch.advance(step.world, UnitHandle::from_u64(unit)))
        {
            return ControlFlow::Continue(Pause::Release(last));
        }
        let animation = match self.change {
            ContactChange::Move { .. } => self.movement.expect("started movement").after_contacts(step),
            ContactChange::Place => {
                super::cu_body::find_contacts_in(step.world, UnitHandle::from_u64(unit));
                None
            }
            _ => None,
        };
        ControlFlow::Break(animation)
    }
    fn deliver(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        (origin, to): Self::Call,
        sim_world: &mut crate::World,
    ) -> Option<Self::Output> {
        super::eu_body::game::finish_move(owner, self.unit.handle, origin, to, sim_world);
        None
    }
}

/// `ClearContacts()`: the contact list emptied, this unit removed from each contact's list too.
pub fn clear_contacts<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    ContactChange::Clear.run(h.world_owner(), unit, None, sim_world);
    #[cfg(test)]
    let drain = ContactDrain::begin(h.take_contacts(unit), |peer| {
        unit.is_some() && h.write_record(peer, Change::Field(Field::RemoveContact(unit)), sim_world)
    });
    #[cfg(test)]
    release_contacts(h, unit, drain, sim_world);
}

#[cfg(not(test))]
pub(crate) fn clear_loaded_contacts(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    saved_id: u32,
    sim_world: &mut crate::World,
) {
    ContactChange::Load(saved_id).run(owner, unit, None, sim_world);
}

#[cfg(test)]
pub(super) fn release_contacts(
    h: &mut (impl CuHost + ?Sized),
    unit: Option<UnitHandle>,
    drain: Option<ContactDrain>,
    sim_world: &mut crate::World,
) {
    let Some(ContactDrain { first, reciprocal, pending }) = drain else { return };
    if reciprocal {
        h.dereference(first, unit, sim_world);
    }
    h.dereference(unit, first, sim_world);
    for peer in pending.filter(|&peer| peer.is_some()) {
        remove_contact_unit(h, peer, unit, sim_world);
        h.dereference(unit, peer, sim_world);
    }
}

/// `RemoveContactUnit(other)`: a unit removed from this unit's contact list.
#[cfg(test)]
fn remove_contact_unit<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let s = &mut S { h, unit };
    if other.is_some() && s.h.write_record(s.unit, Change::Field(Field::RemoveContact(other)), sim_world) {
        s.h.dereference(s.unit, other, sim_world);
    }
}

/// Each graphic uses its own sentinel. Queue destruction while reading
/// the handle and deliver the event before clearing its field.
#[derive(Clone, Copy)]
pub(super) enum AttachedEffect {
    Heal,
    Fire,
    Conversion,
}

impl AttachedEffect {
    fn handle(self, unit: &crate::world::Unit) -> Option<crate::world::effects::EffectHandle> {
        let c = &unit.complex;
        let (value, empty) = match self {
            Self::Heal => (c.mHealEffect.mValue, u32::MAX),
            Self::Conversion => (c.mConversionEffect.mValue, u32::MAX),
            Self::Fire => (c.mFireEffect.mValue, 0),
        };
        (value != empty).then_some(crate::world::effects::EffectHandle(value))
    }

    pub(super) fn enqueue_release(self, world: &mut crate::World, unit: Option<UnitHandle>) -> bool {
        let Some(handle) = crate::units::rec::unit_in(world, unit).and_then(|u| self.handle(u)) else { return false };
        world.destroy_effect(handle);
        true
    }

    pub(super) fn clear_field(self) -> Field {
        match self {
            Self::Heal => Field::ClearHeal,
            Self::Conversion => Field::ClearConversion,
            Self::Fire => Field::ClearFire,
        }
    }

    #[cfg(test)]
    pub(super) fn release(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        use super::cu_records::Trace;
        let (query, destroy) = match self {
            Self::Heal => (Query::NoHealEffect, Trace::DestroyHealEffect),
            Self::Conversion => (Query::NoConversion, Trace::DestroyConversionEffect),
            Self::Fire => (Query::FireEffect, Trace::DestroyFireEffect),
        };
        let value = h.read_record(unit, query, sim_world);
        let active = match self {
            Self::Fire => value as u32 != 0,
            Self::Heal | Self::Conversion => value == 0,
        };
        if !active {
            return;
        }
        h.record(destroy, unit, 0, 0, 0, &mut [0.; 4], sim_world);
        h.write_record(unit, Change::Field(self.clear_field()), sim_world);
    }
}

/// `ReleaseConversionEffect()`: the conversion graphic effect destroyed, if any.
pub fn release_conversion_effect<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    AttachedEffect::Conversion.release(h, unit, sim_world);
}

/// `SetHolder(other)`: the unit that holds this one, the references swapped.
pub fn set_holder<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    set_link(h, unit, other, LinkedUnit::Holder, Link::Holder, sim_world);
}

pub(super) fn set_link<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    get: LinkedUnit,
    set: Link,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    replace_link(
        h.world_owner(),
        unit,
        |world, unit| Some(LinkChange { previous: get.get(world, unit), next: other, link: set }),
        sim_world,
    );
    #[cfg(test)]
    {
        let previous = h.read_record(unit, get, sim_world);
        LinkChange { previous, next: other, link: set }.apply(h, unit, sim_world);
    }
}

#[derive(Clone, Copy)]
pub(super) struct LinkChange {
    pub previous: Option<UnitHandle>,
    pub next: Option<UnitHandle>,
    pub link: Link,
}

/// Only final releases yield to a destructor. A callback may retire either
/// end of the pending link and replace it at the very same address.
pub(super) struct PendingLink {
    change: LinkChange,
    owner: Option<crate::ids::UnitId>,
    target: Option<crate::ids::UnitId>,
    growth: bool,
}

impl PendingLink {
    /// Attack retargeting clears the count before releasing the blocker.
    /// Its destructor can inspect the old state and path, and may change
    /// either. Clear both only after the link transfer has finished.
    pub(super) fn reset_attack_path(
        world: &mut crate::World,
        unit: Option<UnitHandle>,
        resume: Option<Self>,
    ) -> Option<(Self, FinalRelease)> {
        use super::{eu_more::record::UnitEdit, step::UnitStep};
        if let Some(link) = resume {
            link.finish(UnitStep::for_tick(world, unit));
        } else {
            UnitEdit::ClearCollisionCount.apply_in(world, unit);
            let previous = LinkedUnit::Blocking.get(world, unit);
            let change = LinkChange { previous, next: None, link: Link::BlockingUnit };
            if let Some(pending) = Self::begin(UnitStep::for_tick(world, unit), change) {
                return Some(pending);
            }
        }
        UnitEdit::ClearCollisionState.apply_in(world, unit);
        UnitStep::for_tick(world, unit).drop_path();
        None
    }

    pub(super) fn projectile(
        step: super::step::UnitStep<'_>,
        next: Option<UnitHandle>,
    ) -> Option<(Self, FinalRelease)> {
        let previous = LinkedUnit::Owner.get(step.world, step.handle);
        Self::begin(step, LinkChange { previous, next, link: Link::Owner })
    }

    pub(super) fn begin(step: super::step::UnitStep<'_>, change: LinkChange) -> Option<(Self, FinalRelease)> {
        if change.unchanged() {
            return None;
        }
        let pending = Self {
            owner: Some(step.key?),
            target: step.world.units().id_of_handle(change.next),
            change,
            growth: false,
        };
        pending.release(step)
    }

    /// HoldUnit also retains the child and appends it to its parent's
    /// growth list, even when SetHolder itself has nothing to change.
    pub(super) fn hold(
        mut step: super::step::UnitStep<'_>,
        parent: Option<UnitHandle>,
    ) -> Option<(Self, FinalRelease)> {
        let owner = step.retain();
        let target = step.world.units().id_of_handle(parent);
        let change =
            LinkChange { previous: LinkedUnit::Holder.get(step.world, step.handle), next: parent, link: Link::Holder };
        Self { owner, target, change, growth: true }.release(step)
    }

    fn release(self, step: super::step::UnitStep<'_>) -> Option<(Self, FinalRelease)> {
        if self.change.previous.is_some() && !self.change.unchanged() {
            if let Some(last) = FinalRelease::take(step.world, self.change.previous) {
                return Some((self, last));
            }
        }
        self.finish(step);
        None
    }

    pub(super) fn finish(self, mut step: super::step::UnitStep<'_>) {
        if step.key != self.owner {
            return;
        }
        // Ordinary assignments clear a lost target. Growth needs both
        // original endpoints for the reciprocal insertion.
        if self.growth && self.target != step.world.units().id_of_handle(self.change.next) {
            return;
        }
        if !self.change.unchanged() {
            let next = self.target.and_then(|id| step.world.units().key_of(id));
            let change = LinkChange { next, ..self.change };
            change.install(
                &mut step,
                |step, field, target| {
                    step.change(Change::Link(field, target));
                },
                |step, target| {
                    if let Some(id) = step.world.units().id_of_handle(target) {
                        step.world.units_mut().add_holder(id);
                    }
                },
            );
        }
        if self.growth {
            Change::Link(Link::HoldByGrowth, step.handle).apply(step.world, self.change.next);
        }
    }

    #[cfg(not(test))]
    pub(super) fn run(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl Into<super::step::StepUnit>,
        begin: impl FnOnce(super::step::UnitStep<'_>) -> Option<(Self, FinalRelease)>,
        sim_world: &mut crate::World,
    ) {
        LinkTransfer::Begin(unit.into(), begin).run(owner, sim_world)
    }
}

#[cfg(not(test))]
enum LinkTransfer<F> {
    Begin(super::step::StepUnit, F),
    Publish(Option<UnitHandle>, PendingLink),
    Done,
}

#[cfg(not(test))]
impl<F> UnitTransition for LinkTransfer<F>
where
    F: FnOnce(super::step::UnitStep<'_>) -> Option<(PendingLink, FinalRelease)>,
{
    type Output = ();
    type Call = std::convert::Infallible;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        use super::step::UnitStep;
        match std::mem::replace(self, Self::Done) {
            Self::Begin(source, begin) => {
                let step = UnitStep::resolve(world, source);

                let handle = step.handle;
                let Some((link, last)) = begin(step) else { return ControlFlow::Break(()) };
                *self = Self::Publish(handle, link);
                ControlFlow::Continue(Pause::Release(last))
            }
            Self::Publish(handle, link) => {
                link.finish(UnitStep::for_tick(world, handle));
                ControlFlow::Break(())
            }
            Self::Done => unreachable!(),
        }
    }
    fn deliver(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        never: Self::Call,
        _sim_world: &mut crate::World,
    ) -> Option<Self::Output> {
        match never {}
    }
}

/// Resolve the candidate and start the reference transfer in the same
/// borrow. No candidate leaves the old link intact.
#[cfg(not(test))]
pub(super) fn replace_link(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl Into<super::step::StepUnit>,
    read: impl FnOnce(&crate::World, Option<UnitHandle>) -> Option<LinkChange>,
    sim_world: &mut crate::World,
) {
    PendingLink::run(
        owner,
        unit,
        |step| {
            let change = read(step.world, step.handle)?;
            PendingLink::begin(step, change)
        },
        sim_world,
    );
}

impl LinkChange {
    fn unchanged(self) -> bool {
        self.previous == self.next && matches!(self.link, Link::Owner | Link::Holder)
    }

    /// Home bases retain before publication. Blocking units and resources
    /// explicitly clear the previous member before installing the next.
    fn install<T: ?Sized>(
        self,
        context: &mut T,
        mut write: impl FnMut(&mut T, Link, Option<UnitHandle>),
        mut retain: impl FnMut(&mut T, Option<UnitHandle>),
    ) {
        match self.link {
            Link::HomeBase | Link::LandAtHomeBase => {
                if self.next.is_some() {
                    retain(context, self.next);
                }
                write(context, self.link, self.next);
            }
            Link::BlockingUnit | Link::LastResource => {
                if self.previous.is_some() {
                    write(context, self.link, None);
                }
                if self.next.is_some() {
                    write(context, self.link, self.next);
                    retain(context, self.next);
                }
            }
            _ => {
                write(context, self.link, self.next);
                if self.next.is_some() || self.link != Link::Mine {
                    retain(context, self.next);
                }
            }
        }
    }

    #[cfg(test)]
    fn apply<H: CuHost + ?Sized>(self, h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if self.unchanged() {
            return;
        }
        if self.previous.is_some() {
            h.dereference(unit, self.previous, sim_world);
        }
        self.install(
            &mut (h, sim_world),
            |(h, world), field, target| {
                h.write_record(unit, Change::Link(field, target), world);
            },
            |(h, world), target| h.reference_other(unit, target, world),
        );
    }
}

/// `SetBlockingUnit(other)`: the unit blocking this one (reference counted).
pub fn set_blocking_unit<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    set_link(h, unit, other, LinkedUnit::Blocking, Link::BlockingUnit, sim_world);
}

/// `SetLastResource(other)`: the last resource the unit gathered from (reference counted).
pub fn set_last_resource<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    set_link(h, unit, other, LinkedUnit::LastResource, Link::LastResource, sim_world);
}

/// `SetHomeBase(base)`: the unit's home base (reference counted).
pub fn set_home_base<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    base: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    return_to_base(h, unit, base, true, sim_world);
}

/// Reset flight time only after releasing the previous base and publishing
/// the new link. A final release can retire the aircraft before publication.
pub(crate) fn return_to_base<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    base: Option<UnitHandle>,
    keep: bool,
    sim_world: &mut crate::World,
) {
    let link = if keep { Link::HomeBase } else { Link::LandAtHomeBase };
    set_link(h, unit, base, LinkedUnit::HomeBase, link, sim_world);
}

/// `SetPatrolGroup(group)`: the unit's patrol group (reference counted).
pub fn set_patrol_group<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    group: u64,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::patrol_group::relink_point(h.world_owner(), UnitHandle::opt_u64(unit), group, sim_world);
    #[cfg(test)]
    {
        let old = h.read_record(unit, Query::PatrolGroup, sim_world) as u64;
        if old != 0 {
            h.patrol_dereference(unit, old, sim_world);
        }
        h.write_record(unit, Change::PatrolGroup(group), sim_world);
    }
}

/// `FindPassenger(id)`: the cargo unit of an id, or 0.
pub fn find_passenger<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    id: i64,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    h.read_record(unit, LinkedUnit::Passenger(id), sim_world)
}

/// `UnloadCargoByID(id, location)`: the cargo unit of an id unloaded at the location; what `UnloadCargoAt` answers,
/// or 0.
pub fn unload_cargo_by_id<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    id: i64,
    location: &[[f32; 4]; 4],
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    #[cfg(not(test))]
    {
        super::cu_cargo::unload_by_id(h.world_owner(), unit, id, location, sim_world)
    }
    #[cfg(test)]
    {
        let index = h.read_record(unit, Query::PassengerIndex(id), sim_world);
        if index < 0 {
            None
        } else {
            h.unload_cargo_at_index(unit, index, location, sim_world)
        }
    }
}

/// The timer and its source stats belong to the same unit generation.
/// Publish the cached table range before the random draw can reenter.
pub(crate) struct Reload {
    owner: Option<crate::ids::UnitId>,
    time: i32,
    limits: (f32, f32),
    check_high: bool,
}

pub(crate) struct ReloadTimer {
    owner: Option<crate::ids::UnitId>,
    timer: i32,
    check_high: bool,
}

impl ReloadTimer {
    /// Commit only to the generation that supplied the timer. A draw can also
    /// change the firing mode, so sample it again before the second draw.
    pub(crate) fn commit(self, step: &mut super::step::UnitStep<'_>) -> Option<Reload> {
        step.change(Change::ReloadTimer { owner: self.owner, timer: self.timer });
        if self.check_high && crate::combat::world::high_shot(step.world, step.handle) {
            Reload::prepare(step, crate::combat::world::ReloadSource::HighShot, Reload::range)
        } else {
            None
        }
    }
}

impl Reload {
    pub(crate) fn range(data: &ee_data::tables::SimulationData) -> (f32, f32) {
        use ee_data::world_constants::EEWorldConstant as W;
        let row = data.entry(W::kWorldReloadTimeRandomRange as u32);
        (row.mFloatValue, row.mFloatValue2)
    }

    pub(crate) fn prepare(
        step: &mut super::step::UnitStep<'_>,
        source: crate::combat::world::ReloadSource,
        range: impl FnOnce(&ee_data::tables::SimulationData) -> (f32, f32),
    ) -> Option<Self> {
        use crate::combat::{store, world::ReloadSource};
        let (time, check_high) = match source {
            ReloadSource::Goal(time) => (time, false),
            _ => {
                let unit = store::unit_of_in(step.world, step.handle).unwrap_or_default();
                // An ordinary shot with time still on its clock skips the
                // first draw. Its high-shot check needs no new borrow.
                let source = if matches!(source, ReloadSource::Expired) && unit.reload_timer != 0 {
                    if !crate::combat::world::high_shot(step.world, step.handle) {
                        return None;
                    }
                    ReloadSource::HighShot
                } else {
                    source
                };
                let time = source.duration(unit.reload_timer, || {
                    store::stats_of_in(step.world, unit.stats).map_or(0, |stats| stats.reload_time)
                })?;
                (time, matches!(source, ReloadSource::Expired))
            }
        };
        let data = &step.world.data;
        let limits = *step.world.reload_range.get_or_insert_with(|| range(data));
        Some(Self { owner: step.key, time, limits, check_high })
    }

    pub(crate) fn sampled(self, draw: f32) -> ReloadTimer {
        let (min, max) = self.limits;
        let factor = draw * (max - min) + min;
        let timer = ee_base::math::um::lrintf(factor * self.time as f32);
        ReloadTimer { owner: self.owner, timer, check_high: self.check_high }
    }
}

#[cfg(test)]
#[path = "cu_world_tests.rs"]
mod tests;
