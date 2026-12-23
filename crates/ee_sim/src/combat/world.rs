//! Reachability, retaliation and shot timing over typed combat queries and actions.
//! World borrows finish before callbacks that may change the current target or class.

use super::damage::{HitKind, HitResult};
use crate::astar::pm_entry::EePathWindow;
use crate::combat::ceil;
#[cfg(test)]
use crate::ids::PlayerHandle;
use crate::ids::{AreaHandle, UnitClassHandle, UnitHandle};
use ee_data::mod_events::SimEvent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackPath {
    pub map: u64,
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub window: EePathWindow,
    pub limit: i32,
}

use crate::combat::reads::{EeCombatQueryHost, QueryHost, Stored};
use ee_base::math::types::Ge3DPoint;
use ee_base::math::um::lrintf;

/// Reload timings are sampled at the instant of each draw. A high shot uses
/// the timer just installed by an ordinary shot, including its random factor.
#[derive(Clone, Copy, Debug)]
pub enum ReloadSource {
    Expired,
    HighShot,
    Goal(i32),
}

impl ReloadSource {
    pub(crate) fn duration(self, timer: i32, base: impl FnOnce() -> i32) -> Option<i32> {
        match self {
            Self::Expired => (timer == 0).then(base),
            Self::HighShot => Some(lrintf(timer as f32 * 1.5)),
            Self::Goal(time) => Some(time),
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct ShotClass {
    pub projectile: bool,
    pub ammunition: bool,
    pub muzzle_flash: bool,
    pub shot_effect: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstruction {
    Unit(UnitHandle),
    Terrain([i32; 2]),
}

// the original's constants (ee/EEUnitClassIDs.h, ee/EEUnitAction.h, ee/EEUnitGoal.h)
const W_TYPE_ROMAN_LEGIONNAIRE: u32 = ee_data::known::unit::X04_ROMAN_LEGIONNAIRE as u32;
const W_TYPE_SP15_CAPITAL_SHIP: u32 = ee_data::known::unit::SP15_CAPITAL_SHIP as u32;
const W_TYPE_CAPITAL_SHIP_YAMATO: u32 = ee_data::known::unit::X_CAPITAL_SHIP_YAMATO as u32;
const W_TYPE_CP_MISSILE_BASE: u32 = ee_data::known::unit::CP_MISSILE_BASE as u32;
pub(super) const W_CATEGORY_LAND_CITIZEN: u32 = 6;
const W_MOVEMENT_LAND_OR_SEA: u32 = 6;

const W_OFF_MAP: i32 = -10000;
const W_IGNORE_TIME: u32 = 30000;
const W_PATH_LIMIT: i32 = 0x23;

/// The world of the bodies here: the reads plus the operations (`EeCombatWorldHost` over the C++, a mock in the tests).
pub trait WorldHost: QueryHost {
    fn other_continent(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        #[cfg(not(test))]
        {
            crate::units::cu_world::is_on_other_continent_than(
                &mut crate::units::cu_body::game::Game::for_owner(self.action_session()),
                UnitHandle::opt_u64(unit),
                UnitHandle::opt_u64(target),
                sim_world,
            )
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
            false
        }
    }
    fn obstruction(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<Obstruction> {
        #[cfg(not(test))]
        {
            crate::combat::cg_world::obstruction(self.action_session(), unit, target, sim_world)
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
            panic!("unexpected obstruction")
        }
    }
    fn wall_spot(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: &mut Ge3DPoint,
        sim_world: &crate::World,
    ) -> bool {
        #[cfg(not(test))]
        {
            crate::combat::cg_world::wall_spot(self.action_session(), unit, target, point, sim_world)
        }
        #[cfg(test)]
        {
            let _ = (unit, target, point);
            panic!("unexpected wall_spot")
        }
    }
    fn retarget_nearby(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            crate::units::uu_body::find_new_target_near_old(
                &mut crate::units::uu_body::game::Game::for_owner(self.action_session()),
                UnitHandle::opt_u64(unit),
                UnitHandle::opt_u64(target),
                sim_world,
            );
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
            panic!("unexpected retarget_nearby")
        }
    }
    #[cfg(test)]
    fn firing_ring(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        range: i32,
        point: &mut Ge3DPoint,
    ) -> bool {
        let _ = (unit, target, range, point);
        panic!("unexpected firing_ring")
    }
    fn goal_location(&mut self, goal: Option<crate::ids::GoalId>, sim_world: &mut crate::World) -> Ge3DPoint {
        #[cfg(not(test))]
        {
            crate::combat::cg_context::goal_location(self.action_session(), goal, sim_world)
        }
        #[cfg(test)]
        {
            let _ = goal;
            panic!("unexpected goal_location")
        }
    }
    fn combat_class(&self) -> Option<UnitClassHandle> {
        None
    }

    #[cfg(test)]
    fn direct_reach(&mut self, _unit: Option<UnitHandle>, _target: Option<UnitHandle>) -> bool {
        panic!("unexpected direct_reach")
    }
    #[cfg(test)]
    fn linked_reach(&mut self, _unit: Option<UnitHandle>, _target: Option<UnitHandle>) -> bool {
        panic!("unexpected linked_reach")
    }

    #[cfg(test)]
    fn corner_blocked(&mut self, _edge: [i32; 4]) -> bool {
        panic!("unexpected corner_blocked")
    }
    #[cfg(test)]
    fn attack_path(
        &mut self,
        _unit: Option<UnitHandle>,
        _target: Option<UnitHandle>,
        _path: AttackPath,
    ) -> Option<(i32, i32)> {
        panic!("unexpected attack_path")
    }

    /// TEST ONLY: a formula's capture record (`tag`, input bytes, output bytes).
    fn capture_bytes(&mut self, _tag: u32, _first: &[u8], _second: &[u8]) {}
    /// TEST ONLY: a damage formula's capture record (`CBDM`).
    fn capture_damage(
        &mut self,
        _unit: Option<UnitHandle>,
        _target: Option<UnitHandle>,
        _input: &crate::combat::EeCombatDamageIn,
        _output: &crate::combat::EeCombatDamageOut,
    ) {
    }
    /// TEST ONLY: an area-damage capture record (`CBAD` + `CBXA`).
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    fn capture_area(
        &mut self,
        _unit: Option<UnitHandle>,
        _target: Option<UnitHandle>,
        _victims: &[UnitHandle],
        _tile: [i32; 2],
        _radius: f32,
        _friendly: bool,
        _sim_world: &crate::World,
    ) {
    }
}

impl<H: WorldHost> WorldHost for Stored<'_, H> {
    fn combat_class(&self) -> Option<UnitClassHandle> {
        self.host.combat_class()
    }

    #[cfg(test)]
    fn direct_reach(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
        self.host.direct_reach(unit, target)
    }
    #[cfg(test)]
    fn linked_reach(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
        self.host.linked_reach(unit, target)
    }
    #[cfg(test)]
    fn corner_blocked(&mut self, edge: [i32; 4]) -> bool {
        self.host.corner_blocked(edge)
    }
    #[cfg(test)]
    fn attack_path(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        path: AttackPath,
    ) -> Option<(i32, i32)> {
        self.host.attack_path(unit, target, path)
    }

    fn capture_bytes(&mut self, tag: u32, first: &[u8], second: &[u8]) {
        if let Some(trace) = &self.trace {
            trace.record_bytes(tag, first, second);
        }
        self.host.capture_bytes(tag, first, second);
    }
    fn capture_damage(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        input: &crate::combat::EeCombatDamageIn,
        output: &crate::combat::EeCombatDamageOut,
    ) {
        if let Some(trace) = &self.trace {
            trace.record(b"CBDM", input, output);
        }
        self.host.capture_damage(unit, target, input, output);
    }
    #[cfg(test)]
    fn capture_area(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        victims: &[UnitHandle],
        tile: [i32; 2],
        radius: f32,
        friendly: bool,
        sim_world: &crate::World,
    ) {
        // The attack's first record read bound the trace to its session. Take the
        // post-hit snapshot only when recording, then release the world before CBXA.
        if let Some(owner) = self.trace.as_ref().and_then(|trace| trace.recording()) {
            let snapshot =
                self.read_records(|w| super::world_views::AreaSnapshot::read(w, unit, target, victims), sim_world);
            snapshot.commit(owner, tile, radius, friendly);
        } else {
            self.host.capture_area(unit, target, victims, tile, radius, friendly, sim_world);
        }
    }
}

#[cfg(test)]
fn tile<H: WorldHost>(h: &mut H, object: Option<UnitHandle>) -> (i32, i32) {
    (h.tile_x(object), h.tile_y(object))
}

// ---- the ignored targets

use super::capture_units::{capture_ignored, IgnoreChange};
pub use crate::world::unit_fields::EeUnitsIgnoredTarget as Ignored;

/// One pair of unit tiles and the simulation time at which the list changes.
struct IgnoreTarget {
    here: (i32, i32),
    from: (i32, i32),
    id: u32,
    now: u32,
}

impl IgnoreTarget {
    fn read(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> Self {
        let tile = |handle| world.units().get_by_handle(handle).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
        Self {
            here: tile(unit),
            from: tile(target),
            id: world.units().get_by_handle(target).map_or(0, |u| u.rts.mUnitID),
            now: world.game_time_ms(),
        }
    }

    /// Only the first matching entry matters. Expiry drops every older entry,
    /// but moving away from the original tiles drops just this one.
    fn check(&self, entries: &mut Vec<Ignored>, check_location: bool) -> bool {
        let Some(index) = entries.iter().position(|e| e.mUnitID == self.id) else { return false };
        let entry = entries[index];
        if entry.mTime <= self.now {
            entries.truncate(index);
            return false;
        }
        if check_location && (self.here != (entry.mTileX, entry.mTileY) || self.from != (entry.mFromX, entry.mFromY)) {
            entries.remove(index);
            return false;
        }
        true
    }

    fn remember(&self, entries: &mut Vec<Ignored>) {
        let time = self.now.wrapping_add(W_IGNORE_TIME);
        if let Some(entry) = entries.iter_mut().find(|e| e.mUnitID == self.id) {
            entry.mTime = time;
        } else {
            entries.insert(
                0,
                Ignored {
                    mTileX: self.here.0,
                    mTileY: self.here.1,
                    mFromX: self.from.0,
                    mFromY: self.from.1,
                    mUnitID: self.id,
                    mTime: time,
                },
            );
        }
    }
}

pub(crate) fn is_target_ignored(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    check_location: bool,
) -> bool {
    let pair = IgnoreTarget::read(world, unit, target);
    let ignored = world
        .units_mut()
        .get_by_handle_mut(unit)
        .is_some_and(|u| pair.check(&mut u.complex.mIgnoredTargets, check_location));
    capture_ignored(world, [unit, target], IgnoreChange::Check { ignored, check_location });
    ignored
}

pub(crate) fn ignore_target(world: &mut crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) {
    let pair = IgnoreTarget::read(world, unit, target);
    if let Some(u) = world.units_mut().get_by_handle_mut(unit) {
        pair.remember(&mut u.complex.mIgnoredTargets);
    }
    capture_ignored(world, [unit, target], IgnoreChange::Remember);
}

// ---- reach

fn linked_reach(
    from: Option<AreaHandle>,
    to: Option<AreaHandle>,
    adjacent: impl FnOnce(AreaHandle, AreaHandle) -> bool,
    connected: impl FnOnce(AreaHandle, AreaHandle) -> bool,
) -> bool {
    from.zip(to).is_some_and(|(from, to)| adjacent(from, to) || connected(from, to))
}

// Resolve both positions and links against the same manager after direct pathfinding finishes.
fn linked_reach_in(world: &crate::World, unit: &crate::world::Unit, target: Option<UnitHandle>) -> bool {
    use crate::astar::continent_grid::TilePoint;
    let Some(r) = crate::units::rec::order_terrain(world) else { return false };
    let continent = |unit: &crate::world::Unit| {
        let (x, y) = (unit.rts.mTileX, unit.rts.mTileY);
        if x as u32 >= r.width || y as u32 >= r.height {
            return None;
        }
        match r.continent_id_at_in(world, TilePoint { x, y }) {
            0 => None,
            id => r.continent_of_id(id),
        }
    };
    let id = |handle: AreaHandle| world.areas().continent(handle).map_or(0, |c| c.rec.id) as usize;
    linked_reach(
        continent(unit),
        world.units().get_by_handle(target).and_then(continent),
        |from, to| r.adjacent(id(from), id(to)),
        |from, to| crate::astar::cm_unit::connected_for_unit_in(world, target, Some(from), Some(to)),
    )
}

/// `EEComplexUnit::CanReachUnit(target)`: the continent manager's direct test, else the two continents' link flag,
/// else their connection for the target's passable terrain.
#[cfg(test)]
pub fn can_reach_unit<H: WorldHost>(h: &mut H, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
    h.direct_reach(unit, target) || h.linked_reach(unit, target)
}

struct AttackTiles {
    from: (i32, i32),
    to: (i32, i32),
    size: i32,
    range: f32,
}

impl AttackTiles {
    fn read(
        world: &crate::World,
        source: &super::store::EeCombatStoredUnit,
        target: &super::store::EeCombatStoredUnit,
    ) -> Self {
        Self {
            from: (source.tile_x, source.tile_y),
            to: (target.tile_x, target.tile_y),
            size: super::query_views::class_value(world, target.object, false, |_, c| c.tile_size() as i32)
                .unwrap_or_default(),
            range: super::store::stats_of_in(world, source.stats).map_or(0., |s| f32::from_bits(s.range)),
        }
    }
    #[cfg(test)]
    fn recorded(
        h: &mut impl WorldHost,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Self {
        Self { from: tile(h, unit), to: tile(h, target), size: h.tile_size(sim_world, target), range: h.range(unit) }
    }
}

/// `EEComplexUnit::IsOnTileBorderingTarget(target)`: a unit of range 1 stands on the target's tile, on a tile along
/// its sides (`EEGetSideTiles`) or on a corner the walls leave open (`EEGetCornerTiles(0, ...)`).
#[cfg(not(test))]
pub(super) fn on_tile_bordering(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
    use super::capture_units::game::{ReadCapture, ReadSample};
    let source = super::store::unit_of_in(world, unit).unwrap_or_default();
    let other = super::store::unit_of_in(world, target).unwrap_or_default();
    let result = bordering_tiles(AttackTiles::read(world, &source, &other), |[x, y, x2, y2]| {
        crate::units::uu_ffi::is_corner_blocked_in(world, [x, y], [x2, y2])
    });
    if let Some(sample) = ReadSample::read(world, source.id, || ReadCapture {
        which: 1,
        func: super::cg_query::EE_COMBAT_XR_BORDERING,
        target,
        result: i32::from(result),
        extra: [0; 3],
    }) {
        sample.commit();
    }
    result
}

#[cfg(test)]
pub fn on_tile_bordering(
    h: &mut impl WorldHost,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    bordering_tiles(AttackTiles::recorded(h, unit, target, sim_world), |edge| h.corner_blocked(edge))
}

fn bordering_tiles(tiles: AttackTiles, mut corner_blocked: impl FnMut([i32; 4]) -> bool) -> bool {
    let AttackTiles { from: (x, y), to: (tx, ty), size, range } = tiles;
    if range != 1.0 {
        return false;
    }
    if x == tx && y == ty {
        return true;
    }
    // EEGetSquareRing(tx, ty, size, size): the left and right columns, then the top and bottom rows
    let bottom = size.wrapping_add(ty);
    let right = tx.wrapping_sub(1).wrapping_add(size);
    let on_side = (ty..bottom).any(|ry| (x == tx.wrapping_sub(1) || x == tx.wrapping_add(size)) && y == ry)
        || (tx..=right).any(|rx| x == rx && (y == ty.wrapping_sub(1) || y == bottom));
    if on_side {
        return true;
    }
    // EEGetRingCorners(0, ...): every corner tested in the original's order (its second test's `inHeight + 1` kept)
    let corner_right = tx.wrapping_add(size);
    let corners = [
        ((tx.wrapping_sub(1), ty, tx, ty.wrapping_sub(1)), (tx.wrapping_sub(1), ty.wrapping_sub(1))),
        ((tx.wrapping_sub(1), bottom.wrapping_sub(1), tx, size.wrapping_add(1)), (tx.wrapping_sub(1), bottom)),
        ((corner_right, ty, corner_right.wrapping_sub(1), ty.wrapping_sub(1)), (corner_right, ty.wrapping_sub(1))),
        ((corner_right.wrapping_sub(1), bottom, corner_right, bottom.wrapping_sub(1)), (corner_right, bottom)),
    ];
    let mut open = [false; 4];
    for (i, ((x1, y1, x2, y2), _)) in corners.iter().enumerate() {
        open[i] = !corner_blocked([*x1, *y1, *x2, *y2]);
    }
    corners.iter().zip(open).any(|((_, corner), open)| open && *corner == (x, y))
}

enum Approach {
    InRange,
    Contained,
    Search(AttackPath, f32),
}

enum Destination {
    Unavailable,
    Flight((i64, i64)),
    Ready(Approach),
}

impl Destination {
    fn read(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> Self {
        use crate::units::cu_world::Continent;
        if super::store::unit_of_in(world, target).is_some_and(|r| r.tile_x == W_OFF_MAP) {
            return Self::Unavailable;
        }
        match Continent::target(world, UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target)) {
            Continent::Different(true) => Self::Unavailable,
            Continent::Different(false) => Self::Ready(Approach::read(world, unit, target)),
            Continent::Flight(tile) => Self::Flight(tile),
        }
    }
}

impl Approach {
    fn read(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> Self {
        use super::query_views::{class_value, distance_squared_in, sight_range};
        let source = super::store::unit_of_in(world, unit).unwrap_or_default();
        let other = super::store::unit_of_in(world, target).unwrap_or_default();
        let AttackTiles { from, mut to, size, mut range } = AttackTiles::read(world, &source, &other);
        if source.unit_type == Some(W_TYPE_ROMAN_LEGIONNAIRE) {
            if let Some(heal) = class_value(world, unit, true, |u, c| {
                u.complex_fields().mIsSpecialAttack.then_some(c.unit_class().fields.mHealRange)
            })
            .flatten()
            {
                range = heal;
            }
        }
        let range = Self::squared_range(range);
        if size > 1 {
            let (_, x, y) = crate::units::eu_body::nearest_footprint_tile(from, to, size);
            to = (x as i32, y as i32);
        }
        if class_value(world, unit, false, |_, c| c.unit_class().fields.mMaxVelocity).unwrap_or_default() == 0.
            || u32::from(source.domains) & W_MOVEMENT_LAND_OR_SEA == 0
            || distance_squared_in(world, unit, target) <= range
        {
            return Self::InRange;
        }
        if source.container != 0 || other.container != 0 {
            return Self::Contained;
        }
        let sight = crate::world::UnitView::from_world_handle(world, unit).map_or(0., |u| sight_range(world, &u));
        let (map, map_size) = world.map().map(|m| (m.as_handle(), m.size() as i32)).unwrap_or_default();
        Self::search(from, to, range, sight, map, map_size)
    }

    #[cfg(test)]
    fn recorded(
        h: &mut impl WorldHost,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Self {
        let AttackTiles { from, mut to, size, mut range } = AttackTiles::recorded(h, unit, target, sim_world);
        if h.unit_type(unit) == W_TYPE_ROMAN_LEGIONNAIRE && h.special_attack(sim_world, unit) {
            range = h.heal_range(sim_world, unit);
        }
        let range = Self::squared_range(range);
        if size > 1 {
            to = h.footprint_tile(target);
        }
        if h.class_max_velocity(sim_world, unit) == 0.
            || h.domains(unit) & W_MOVEMENT_LAND_OR_SEA == 0
            || h.distance_squared(sim_world, target) <= range
        {
            return Self::InRange;
        }
        if h.has_container(unit) || h.has_container(target) {
            return Self::Contained;
        }
        Self::search(from, to, range, h.line_of_sight(sim_world, unit), 0, h.map_size())
    }
    fn squared_range(range: f32) -> f32 {
        let squared = range * range;
        if squared < 2. {
            2.
        } else {
            squared
        }
    }
    fn search(from: (i32, i32), to: (i32, i32), range: f32, sight: f32, map: u64, map_size: i32) -> Self {
        // the bounds: Set(from), Extend(to)
        let (mut left, mut right) = (from.0.min(to.0), from.0.max(to.0));
        let (mut top, mut bottom) = (from.1.min(to.1), from.1.max(to.1));
        let radius = if sight > range { ceil(sight) } else { ceil(range) };
        let margin = radius.wrapping_mul(2);
        top = top.wrapping_sub(margin);
        if top <= 0 {
            top = 0;
        }
        left = left.wrapping_sub(margin);
        if left <= 0 {
            left = 0;
        }
        let last = map_size.wrapping_sub(1);
        bottom = bottom.wrapping_add(margin).min(last);
        right = right.wrapping_add(margin).min(last);
        let mut limit = distance_squared(from, to);
        if margin > limit {
            limit = margin;
        }
        limit = limit.wrapping_mul(2);
        if limit > W_PATH_LIMIT {
            limit = W_PATH_LIMIT;
        }
        let window = EePathWindow { top, left, bottom, right };

        Self::Search(AttackPath { map, from, to, window, limit }, range)
    }
}

pub(super) struct AttackRoute {
    pub target: Option<UnitHandle>,
    pub reachable: bool,
    pub tile: Option<(i32, i32)>,
}

impl AttackRoute {
    /// A missing destination leaves the in/out tile unchanged. A completed
    /// path search without a step explicitly resets it to the origin.
    pub(super) fn write_tile(&self, x: &mut i32, y: &mut i32) -> [u32; 3] {
        if let Some(tile) = self.tile {
            (*x, *y) = tile;
        }
        [*x as u32, *y as u32, 0]
    }

    /// StillReachable always starts the in/out tile at the origin.
    pub(super) fn capture_from_zero(&self) -> (Option<UnitHandle>, [u32; 3]) {
        let (x, y) = self.tile.unwrap_or_default();
        (self.target, [x as u32, y as u32, 0])
    }
}

/// A missing target emits no continent query. Otherwise test its tile
/// first, then use the target's passability for the linked-continent fallback.
#[cfg(not(test))]
pub(super) fn can_reach_unit_in(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
) -> bool {
    let tile = world.units().get_by_handle(target).map(|u| (u.rts.mTileX, u.rts.mTileY));
    tile.is_some_and(|at| crate::astar::cm_unit::can_get_to_in(world, unit, at))
        || world.units().get_by_handle(unit).is_some_and(|source| linked_reach_in(world, source, target))
}

/// Only the bounded search needs to leave the decision borrow. Keep the
/// selected destination and both references through the path callbacks.
#[cfg(not(test))]
pub(super) struct AttackSearch {
    unit: crate::ids::UnitHandle,
    target: Option<UnitHandle>,
    path: AttackPath,
    range: f32,
    modifier: crate::astar::modifier_obj::AttackModifier,
}

#[cfg(not(test))]
impl AttackSearch {
    pub(super) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> AttackRoute {
        let Self { unit, target, path, range, modifier } = self;
        let first = modifier.search(owner, sim_world, |plan, sim_world| {
            crate::astar::pm_entry::find_path_visited(
                owner,
                Some(unit),
                path.map,
                path.from,
                path.to,
                path.window,
                0xb,
                path.limit,
                Some(plan),
                false,
                sim_world,
            )
            .0
            .first()
            .map(|p| (p.x, p.y))
        });
        AttackRoute::from_search(target, path, range, first)
    }
}

impl AttackRoute {
    fn from_search(target: Option<UnitHandle>, path: AttackPath, range: f32, first: Option<(i32, i32)>) -> Self {
        let reachable = first.is_some_and(|tile| distance_squared(tile, path.to) as f32 <= range);
        Self { target, reachable, tile: Some(first.unwrap_or_default()) }
    }

    /// Off-map or different-continent targets preserve the caller's tile.
    #[cfg(not(test))]
    pub(super) fn prepare(
        world: &mut crate::World,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
    ) -> std::ops::ControlFlow<Self, AttackSearch> {
        use std::ops::ControlFlow::{Break, Continue};
        let unavailable = Self { target, reachable: false, tile: None };
        let (Some(walker), Some(enemy)) = (unit, target) else { return Break(unavailable) };
        let approach = match Destination::read(world, unit, target) {
            Destination::Unavailable => return Break(unavailable),
            Destination::Ready(approach) => approach,
            Destination::Flight((x, y)) => {
                if !crate::astar::cm_unit::can_get_to_in(world, Some(walker), (x as i32, y as i32))
                    && crate::units::cu_world::different_planet(
                        world,
                        UnitHandle::opt_u64(unit),
                        UnitHandle::opt_u64(target),
                    )
                {
                    return Break(unavailable);
                }
                Approach::read(world, unit, target)
            }
        };
        match approach {
            Approach::Search(path, range) => Continue(AttackSearch {
                unit: walker,
                target,
                path,
                range,
                modifier: crate::astar::modifier_obj::AttackModifier::retain(world, walker, enemy),
            }),
            Approach::Contained | Approach::InRange => {
                Break(Self { target, reachable: matches!(approach, Approach::InRange), tile: Some((0, 0)) })
            }
        }
    }
}

#[cfg(test)]
pub fn attack_reachable(
    h: &mut impl WorldHost,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> (bool, Option<(i32, i32)>) {
    if h.tile_x(target) == W_OFF_MAP || h.other_continent(unit, target, sim_world) {
        return (false, None);
    }
    let approach = Approach::recorded(h, unit, target, sim_world);
    resolve_approach(h, unit, target, approach)
}

#[cfg(test)]
fn resolve_approach(
    h: &mut impl WorldHost,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    approach: Approach,
) -> (bool, Option<(i32, i32)>) {
    match approach {
        Approach::InRange => (true, Some((0, 0))),
        Approach::Contained => (false, Some((0, 0))),
        Approach::Search(path, range) => {
            let route = AttackRoute::from_search(target, path, range, h.attack_path(unit, target, path));
            (route.reachable, route.tile)
        }
    }
}

/// `U2DPoint<long>::DistanceToSquared`.
fn distance_squared(a: (i32, i32), b: (i32, i32)) -> i32 {
    let dx = a.0.wrapping_sub(b.0);
    let dy = a.1.wrapping_sub(b.1);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

#[cfg(not(test))]
pub(crate) use super::retaliation::attacked;

// ---- the shot

fn capital(unit_type: u32) -> bool {
    unit_type == W_TYPE_SP15_CAPITAL_SHIP || unit_type == W_TYPE_CAPITAL_SHIP_YAMATO
}

/// Facts resolved after the drop-location callback. The firing class can
/// differ from the unit's own class, particularly for a mounted weapon.
pub(crate) struct ShotPlan {
    class: ShotClass,
    check_line: bool,
    turret: bool,
    unit_type: u32,
    special: bool,
}

/// Each graphic is delivered before the next step can observe the unit.
pub(crate) enum ShotEvent {
    Impact(Obstruction),
    Special { target: Option<UnitHandle> },
    Muzzle,
    Trail { target: Option<UnitHandle>, point: [f32; 3] },
    Finish(Option<ShotEnd>),
}

/// The initial number of tags survives every launch and effect callback.
/// Ammunition, current tag and special status are read only at the end.
#[derive(Clone, Copy)]
pub(crate) struct ShotEnd {
    tags: u32,
    uses_ammunition: bool,
}

#[derive(Default, Debug, PartialEq)]
struct ShotChanges {
    ammunition: Option<u32>,
    end_special: bool,
    tag: Option<u32>,
}

impl ShotEnd {
    fn changes(self, capital: bool, special: bool, ammunition: u32, tag: u32) -> ShotChanges {
        let next = if self.tags == 0 {
            0
        } else {
            let next = tag.wrapping_add(1) % self.tags;
            if capital && next == self.tags - 1 {
                0
            } else {
                next
            }
        };
        ShotChanges {
            ammunition: self.uses_ammunition.then_some(ammunition.saturating_sub(1)),
            end_special: special && capital,
            tag: (next != tag).then_some(next),
        }
    }

    fn commit(self, world: &mut crate::World, unit: crate::ids::UnitId) {
        let Some(row) = world.units().get(unit) else { return };
        let class = row.unit.mUnitClass.and_then(|id| world.class(id));
        let (capital, special, ammunition, tag) = class
            .filter(|_| row.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)
            .map(|c| {
                (
                    capital(c.fields.mUnitType),
                    row.complex.mIsSpecialAttack,
                    row.complex.mAmmunition,
                    row.complex.mWeaponTagPoint,
                )
            })
            .unwrap_or_default();
        let change = self.changes(capital, special, ammunition, tag);
        let Some(row) = world.units_mut().get_mut(unit) else { return };
        if let Some(left) = change.ammunition {
            row.complex.mAmmunition = left;
            if left == 0 {
                row.complex.mFlightTime = 0;
            }
        }
        if change.end_special {
            row.complex.mIsSpecialAttack = false;
        }
        if let Some(next) = change.tag {
            row.complex.mWeaponTagPoint = next;
        }
    }
}

pub(super) fn weapon_tags(world: &crate::World, unit: Option<UnitHandle>) -> (u32, u32) {
    let Some(record) = world.units().get_by_handle(unit) else { return (0, 0) };
    let class = record.unit.mUnitClass.and_then(|id| world.class(id));
    let graphic = crate::units::uu_body::linked_graphic(world, record, class);
    let count = world.graphics().weapon_count(graphic.raw() as u64, record.complex.mAnimation as usize);
    let tag = super::query_views::class_value(world, unit, true, |u, _| u.complex_fields().mWeaponTagPoint)
        .unwrap_or_default();
    (count.unwrap_or_default(), tag)
}

pub(crate) fn high_shot(world: &crate::World, unit: Option<UnitHandle>) -> bool {
    super::store::unit_of_in(world, unit)
        .and_then(|r| super::store::stats_of_in(world, r.stats))
        .is_some_and(|stats| stats.can_fire_over_walls != 0)
        && super::query_views::class_value(world, unit, true, |u, _| u.complex_fields().mIsFiringHigh)
            .unwrap_or_default()
}

/// Animation delivery can change the frame and even replace the shooter's
/// class. Resolve both with weapon and reload data from the new generation.
pub(crate) enum ShotTrigger {
    Direct { class: Option<UnitClassHandle> },
    Animation { sound: i32, reload: i32 },
}

#[derive(Debug, PartialEq, Eq)]
struct ShotLaunch {
    class: Option<UnitClassHandle>,
    tags: Option<u32>,
}

enum ShotStart {
    MissingClass,
    Reload(crate::units::cu_world::Reload),
    Stored { class: Option<UnitClassHandle> },
    Fire { class: Option<UnitClassHandle>, tags: u32, draw: Option<crate::units::cu_world::Reload> },
}

impl ShotTrigger {
    fn prepare(self, step: &mut crate::units::step::UnitStep<'_>) -> (i32, ShotStart) {
        use crate::units::cu_world::Reload;
        let (frame, class) = match self {
            Self::Direct { class } => (0, class),
            Self::Animation { sound, reload } => {
                let view = step.key.and_then(|id| crate::world::UnitView::from_world_id(step.world, id));
                let frame = view.as_ref().map_or(0, |u| u.model_frame_in(step.world) as i32);
                if frame != sound {
                    let draw = Reload::prepare(step, ReloadSource::Goal(reload), Reload::range)
                        .expect("a goal supplies its own reload time");
                    return (frame, ShotStart::Reload(draw));
                }
                let Some(class) = view.and_then(|u| u.class_in(step.world)) else {
                    return (frame, ShotStart::MissingClass);
                };
                (frame, Some(class.handle()))
            }
        };
        let (tags, _) = weapon_tags(step.world, UnitHandle::from_u64(step.handle));
        if super::store::unit_of_in(step.world, UnitHandle::from_u64(step.handle))
            .is_some_and(|r| r.unit_type == Some(W_TYPE_CP_MISSILE_BASE))
        {
            return (frame, ShotStart::Stored { class });
        }
        let draw = Reload::prepare(step, ReloadSource::Expired, Reload::range);
        (frame, ShotStart::Fire { class, tags, draw })
    }

    /// Resolve the animation, timer writes and firing mode on either side of
    /// each physics draw. The tags belong to the animation at entry.
    fn timing(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (i32, Option<ShotLaunch>) {
        use crate::units::{cu_world::Reload, step::UnitStep};
        use crate::world::game_hooks::DrawStep::{Done, Wait};
        let mut trigger = Some(self);
        let mut frame = 0;
        let mut launch = None;
        let result = owner.draw_phase(
            |world, resumed: Option<(Reload, f32)>| {
                let mut step = UnitStep::for_tick(world, unit);
                let mut pending = match resumed {
                    Some((reload, value)) => reload.sampled(value).commit(&mut step),
                    None => {
                        let (current, start) = trigger.take().expect("one shot start").prepare(&mut step);
                        frame = current;
                        match start {
                            ShotStart::MissingClass => None,
                            ShotStart::Reload(draw) => Some(draw),
                            ShotStart::Stored { class } => {
                                launch = Some(ShotLaunch { class, tags: None });
                                None
                            }
                            ShotStart::Fire { class, tags, draw } => {
                                launch = Some(ShotLaunch { class, tags: Some(tags) });
                                draw
                            }
                        }
                    }
                };
                while let Some(reload) = pending {
                    match step.world.try_gameplay_draw() {
                        Ok(draw) => pending = reload.sampled(draw).commit(&mut step),
                        Err(wait) => return Wait(reload, wait),
                    }
                }
                Done(launch.take())
            },
            sim_world,
        );
        (frame, result)
    }

    #[cfg(not(test))]
    pub(crate) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> i32 {
        let (frame, launch) = self.timing(owner, unit, sim_world);
        if let Some(ShotLaunch { class, tags }) = launch {
            super::cg_context::with_stored_query_for(owner, unit, class, |host| fire_shot(host, unit, tags, sim_world));
        }
        frame
    }
}

pub(crate) trait ShotHost: WorldHost {
    fn apply_hit(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        kind: HitKind,
        sim_world: &mut crate::World,
    ) -> HitResult;
    fn launch_stored(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);

    fn launch(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: [f32; 3],
        turret: bool,
        sim_world: &mut crate::World,
    );
    fn idle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn aim(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, [f32; 3], ShotPlan);
    fn emit(&mut self, unit: Option<UnitHandle>, events: impl Iterator<Item = ShotEvent>, sim_world: &mut crate::World);
}

#[cfg(not(test))]
impl<H: WorldHost> ShotHost for Stored<'_, H> {
    fn apply_hit(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        kind: HitKind,
        sim_world: &mut crate::World,
    ) -> HitResult {
        super::damage::apply_hit(self, unit, target, kind, sim_world)
    }
    fn launch_stored(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::ucs_shots::launch_stored(
            &mut crate::units::uc_body::game::Game::for_owner(self.action_session()),
            self.combat_class(),
            UnitHandle::opt_u64(unit),
            sim_world,
        );
    }
    fn launch(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: [f32; 3],
        turret: bool,
        sim_world: &mut crate::World,
    ) {
        let game = &mut crate::units::uc_body::game::Game::for_owner(self.action_session());
        if turret {
            crate::units::uc_create::launch_from_turret(
                game,
                self.combat_class(),
                UnitHandle::opt_u64(unit),
                UnitHandle::opt_u64(target),
                point,
                sim_world,
            );
        } else {
            crate::units::uc_create::launch_shot(
                game,
                self.combat_class(),
                UnitHandle::opt_u64(unit),
                UnitHandle::opt_u64(target),
                point,
                0,
                sim_world,
            );
        }
    }
    fn idle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        const ACTION_IDLE: i64 = 5000;
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_session()),
            UnitHandle::opt_u64(unit),
            ACTION_IDLE,
            sim_world,
        );
    }

    fn aim(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, [f32; 3], ShotPlan) {
        let class = self.combat_class();
        super::leaves::DropPlan::aim(
            self,
            unit,
            None,
            |w| {
                let class = super::cg_view::shot_class(w, class);
                let record = super::store::unit_of_in(w, unit).unwrap_or_default();
                let check_line = !class.projectile
                    && super::store::stats_of_in(w, record.stats)
                        .is_some_and(|stats| f32::from_bits(stats.range) > 1. && stats.can_fire_over_walls == 0);
                let special = class.projectile
                    && super::query_views::class_value(w, unit, true, |u, _| u.complex_fields().mIsSpecialAttack)
                        .unwrap_or_default();
                let unit_type = record.unit_type.unwrap_or(u32::MAX);
                let turret = class.projectile && unit_type != W_TYPE_ROMAN_LEGIONNAIRE && !capital(unit_type) && {
                    let model = crate::units::host_fwd::UnitModel::linked(w, w.units().get_by_handle(unit));
                    model.graphics.turret_count(model.handle) != 0
                };
                ShotPlan { class, check_line, unit_type, special, turret }
            },
            sim_world,
        )
    }

    fn emit(
        &mut self,
        unit: Option<UnitHandle>,
        events: impl Iterator<Item = ShotEvent>,
        sim_world: &mut crate::World,
    ) {
        use super::capture_units::game::ActionSample;
        use super::cg_query::{shot_target_in, EE_COMBAT_XA_FIRE_SHOT};
        let class = self.combat_class();
        let mut events = events.peekable();
        while events.peek().is_some() {
            let sample = self.action_session().update_in(sim_world, |world| {
                let mut step = crate::units::step::UnitStep::for_tick(world, unit);
                if ShotEvent::advance(&mut step, class, &mut events) && step.capture {
                    ActionSample::read(step.world, unit, shot_target_in(step.world, unit))
                } else {
                    None
                }
            });
            if let Some(sample) = sample {
                sample.commit(EE_COMBAT_XA_FIRE_SHOT, 0);
            }
        }
    }
}

impl ShotEvent {
    /// Only emitted effects can reenter. Skip absent graphics in the
    /// current edit, but deliver every queued request before reading the
    /// next tag, ammunition count or class. Finish requests a capture.
    fn advance(
        step: &mut crate::units::step::UnitStep<'_>,
        class: Option<UnitClassHandle>,
        events: &mut impl Iterator<Item = Self>,
    ) -> bool {
        use super::world_views;
        let unit = step.handle;
        for event in events {
            match event {
                Self::Impact(obstacle) => world_views::impact_sparks(step.world, obstacle),
                Self::Special { target } => {
                    let (count, tag) = weapon_tags(step.world, UnitHandle::from_u64(unit));
                    let last = count.wrapping_sub(1);
                    if tag != last {
                        if let Some(u) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                            u.complex.mWeaponTagPoint = last;
                        }
                    }
                    world_views::special_effect(step.world, class, UnitHandle::from_u64(unit), target);
                }
                Self::Muzzle => world_views::flash(step.world, class, UnitHandle::from_u64(unit)),
                #[cfg(not(test))]
                Self::Trail { .. }
                    if super::store::unit_of_in(step.world, UnitHandle::from_u64(unit))
                        .is_some_and(|r| r.category == W_CATEGORY_LAND_CITIZEN)
                        && !crate::units::host_fwd::high_tech_tools(step.world, unit) => {}
                Self::Trail { target, point } => {
                    world_views::shot_effect(step.world, class, UnitHandle::from_u64(unit), target, point)
                }
                Self::Finish(end) => {
                    if let (Some(key), Some(end)) = (step.key, end) {
                        end.commit(step.world, key);
                    }
                    return true;
                }
            }
            if step.world.has_outputs() {
                break;
            }
        }
        false
    }
}

/// `EEUnitClass::FireShot(unit)` (the class: the host's): one shot of the unit's attack: the reload timer drawn (half
/// again when firing high over walls), the target and drop point found; a direct shot hits the target or what blocks
/// the line to it (a friendly blocker only sparks, open ground sparks), a projectile is launched (from the turrets
/// when the model has them), a capital ship's special attack hits from its last tag point; then the muzzle flash and
/// shot effects, the ammunition and the next weapon tag point.
fn fire_shot<H: ShotHost>(h: &mut H, unit: Option<UnitHandle>, tags: Option<u32>, sim_world: &mut crate::World) {
    let Some(count) = tags else {
        h.launch_stored(unit, sim_world);
        h.emit(unit, std::iter::once(ShotEvent::Finish(None)), sim_world);
        return;
    };
    let mut done = false;
    let mut impact = None;
    let (mut target, point, ShotPlan { class, check_line, unit_type, special, turret }) = h.aim(unit, sim_world);
    if !class.projectile {
        let obstacle = if check_line && target.is_some() { h.obstruction(unit, target, sim_world) } else { None };
        match obstacle {
            Some(Obstruction::Unit(blocker)) => {
                target = Some(blocker);
                if h.apply_hit(unit, target, HitKind::Obstacle, sim_world) == HitResult::Friendly {
                    impact = Some(ShotEvent::Impact(Obstruction::Unit(blocker)));
                }
            }
            Some(terrain @ Obstruction::Terrain(_)) => impact = Some(ShotEvent::Impact(terrain)),
            None => {
                h.apply_hit(unit, target, HitKind::Direct, sim_world);
            }
        }
    } else if unit_type != W_TYPE_ROMAN_LEGIONNAIRE && !capital(unit_type) {
        h.launch(unit, target, point, turret, sim_world);
    } else if special {
        if capital(unit_type) {
            h.emit(unit, std::iter::once(ShotEvent::Special { target }), sim_world);
            if h.apply_hit(unit, target, HitKind::CapitalSpecial, sim_world) == HitResult::Idle {
                h.idle(unit, sim_world);
            }
        } else {
            h.launch(unit, target, point, false, sim_world);
        }
        done = true;
    } else {
        h.apply_hit(unit, target, HitKind::Direct, sim_world);
    }
    if sim_world.hears(SimEvent::ShotFired) {
        let target = sim_world.script_unit(target);
        sim_world.announce_unit(SimEvent::ShotFired, unit, &[target]);
    }
    let flash = (count != 0 && class.muzzle_flash).then_some(ShotEvent::Muzzle);
    let trail = (count != 0 && class.shot_effect && !done).then_some(ShotEvent::Trail { target, point });
    let finish = ShotEvent::Finish(Some(ShotEnd { tags: count, uses_ammunition: class.ammunition }));
    h.emit(unit, [impact, flash, trail, Some(finish)].into_iter().flatten(), sim_world);
}

// ---- Query host

/// One query and the class supplying its attack and effect data.
#[derive(Clone, Copy)]
pub struct EeCombatWorldHost<'a> {
    pub query: EeCombatQueryHost<'a>,
    /// the call's class (`EEUnitClass*`: Attacked's or FireShot's, else the unit's)
    pub class: Option<UnitClassHandle>,
}

impl QueryHost for EeCombatWorldHost<'_> {
    #[cfg(not(test))]
    fn action_session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.query.owner
    }

    #[cfg(test)]
    fn world_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        self.query.world_owner()
    }
    #[cfg(test)]
    fn complex_unit(&mut self, object: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        self.query.complex_unit(object, sim_world)
    }
    #[cfg(test)]
    fn unit_owner(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.query.unit_owner(object)
    }
    #[cfg(test)]
    fn goal_target(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.query.goal_target(object)
    }
    #[cfg(test)]
    fn unit_player(&mut self, object: Option<UnitHandle>, sim_world: &crate::World) -> Option<PlayerHandle> {
        self.query.unit_player(object, sim_world)
    }
    #[cfg(test)]
    fn attack_target(&mut self) -> Option<UnitHandle> {
        self.query.attack_target()
    }
    #[cfg(test)]
    fn set_weapon_tag(&mut self, object: Option<UnitHandle>, tag: u32) {
        self.query.set_weapon_tag(object, tag)
    }
    #[cfg(test)]
    fn ignore_target(&mut self, object: Option<UnitHandle>) {
        self.query.ignore_target(object)
    }
    #[cfg(test)]
    fn location(&mut self, object: Option<UnitHandle>) -> ee_base::math::types::GeTransformation {
        self.query.location(object)
    }
    #[cfg(test)]
    fn footprint_tile(&mut self, object: Option<UnitHandle>) -> (i32, i32) {
        self.query.footprint_tile(object)
    }
}

impl WorldHost for EeCombatWorldHost<'_> {
    fn combat_class(&self) -> Option<UnitClassHandle> {
        self.class
    }

    #[cfg(test)]
    fn attack_path(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        path: AttackPath,
    ) -> Option<(i32, i32)> {
        self.query.ctx?.borrow_mut().fixture.as_deref_mut()?.attack_path(unit, target, path)
    }
}

#[cfg(test)]
#[path = "world_tests.rs"]
pub(crate) mod tests;
