//! The reads behind the goals' and shots' hosts (R5b.2, seventh round): `EEUnitClass::FindImpactUnit`,
//! `FacesPoint` with `TurretsFacePoint`, `EEComplexUnit::IsInReach`, `EEUGAttackUnit::IsStillReachable` and
//! `IsGateClosed`, `EEIsEnemyWithinRange`.
//!
//! Each body is the original's statements over a host table of the world's reads ([`QueryHost`], the C++'s
//! `EeCombatQueryHost`): every handle is an `EEUnit*` (a player's: `EEPlayer*`); a read is about the
//! object it names and the call's unit (the host's context: the unit whose read this is, its goal). Reads are made
//! where and when the original makes them (several reach C++ code that records captures of its own). The facing test
//! is plain arithmetic over a record ([`EeCombatFacingIn`]) and its turret parts.

use crate::world::UnitView;
use std::cell::RefCell;
#[cfg(test)]
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq, PartialOrd, Ord)]
pub(crate) enum Link {
    Complex,
    Owner,
    GoalTarget,
}
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Effect {
    FiringHigh(Option<UnitHandle>),
    WeaponTag(Option<UnitHandle>, u32),
    Ignore(Option<UnitHandle>),
}

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um::um_arccos;

use crate::combat::cg_query::QueryContext;
use crate::ids::{PlayerHandle, UnitHandle};

use crate::combat::geometry::matrix;
use crate::combat::query_views::QueryReads;
use crate::combat::store::{
    self, EE_COMBAT_STORED_COMPLEX_NONE, EE_COMBAT_STORED_COMPLEX_SELF, EE_COMBAT_STORED_COMPLEX_UNIT,
};

pub const EE_COMBAT_CLASS_WALL: u32 = 1;
pub const EE_COMBAT_CLASS_PROJECTILE: u32 = 2;
pub const EE_COMBAT_CLASS_PARATROOPER_BOMBER: u32 = 4;
pub const EE_COMBAT_CLASS_MELEE: u32 = 8;

// the constants the bodies compare with (ee/EEUnitClassIDs.h, ee/EEUnitAction.h, EEUnitClass.cpp)
const TYPE_FLAMING_ARROW: u32 = ee_data::known::unit::FLAMING_ARROW as u32;
const TYPE_SP15_CAPITAL_SHIP: i32 = ee_data::known::unit::SP15_CAPITAL_SHIP;
#[cfg(test)]
const TYPE_ROMAN_LEGIONNAIRE: u32 = ee_data::known::unit::X04_ROMAN_LEGIONNAIRE as u32;
const TYPE_PILUM: u32 = ee_data::known::unit::PILUM as u32;
const TYPE_ICBM: u32 = ee_data::known::unit::CP_ICBM as u32;
const TYPE_METEOR: u32 = ee_data::known::unit::METEOR as u32;
const TYPE_CAPITAL_SHIP_YAMATO: i32 = ee_data::known::unit::X_CAPITAL_SHIP_YAMATO;
const TYPE_RES_FISH: u32 = ee_data::known::unit::RES_FISH as u32;
const CATEGORY_BUILDING: u32 = 2;
#[cfg(test)]
const CATEGORY_PROJECTILE: u32 = 9;
const CATEGORY_BOMB: u32 = 0xb;
const CATEGORY_BUILDING19: u32 = 0x13;
const CATEGORY_MINING_BUILDING: u32 = 0x18;
const CATEGORY_GATE: u32 = 0x19;
const CATEGORY_FORTRESS: u32 = 0x1d;
const ACTION_CLOSED: u32 = 15001;
/// the unit set a hit on which (not the target) makes the launcher fire high
const SET_FIRE_HIGH: i32 = 0x2a;
const LARGE_UNIT_SCALE: f32 = 1.5;
const MIN_CONSTRUCTION_SCALE: f32 = 0.1;
const FACING_TOLERANCE: f32 = 0.043633234;
// the C++'s literal 0.5235988f (kept as written)
#[allow(clippy::approx_constant)]
const SPECIAL_ARC: f32 = 0.5235988;
const FULL_ARC: f32 = 6.2831855;
// the C++'s literal 3.1415927f: the same f32
const PI: f32 = std::f32::consts::PI;

/// The world's reads of the bodies here (`EeCombatQueryHost` over the C++, a mock in the tests).
pub trait QueryHost: QueryReads {
    #[cfg(not(test))]
    fn action_session(&self) -> &dyn crate::world::game_hooks::GameWorld;
    #[cfg(test)]
    fn action_session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.world_owner().expect("fixture requires a session")
    }

    #[cfg(test)]
    fn world_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        None
    }
    #[cfg(test)]
    fn complex_unit(&mut self, object: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle>;
    #[cfg(test)]
    fn unit_owner(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle>;
    #[cfg(test)]
    fn goal_target(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle>;
    #[cfg(test)]
    fn unit_player(&mut self, object: Option<UnitHandle>, sim_world: &crate::World) -> Option<PlayerHandle>;
    #[cfg(test)]
    fn attack_target(&mut self) -> Option<UnitHandle>;
    #[cfg(test)]
    fn set_weapon_tag(&mut self, object: Option<UnitHandle>, tag: u32);
    #[cfg(test)]
    fn ignore_target(&mut self, object: Option<UnitHandle>);
    /// a complex unit's `mPhysicalModel.GetLocation()`.
    #[cfg(test)]
    fn location(&mut self, object: Option<UnitHandle>) -> GeTransformation;
    /// a complex unit's location's x, y, z (the location's translation).
    #[cfg(test)]
    fn position(&mut self, object: Option<UnitHandle>, _sim_world: &crate::World) -> Ge3DPoint {
        let t = self.location(object);
        Ge3DPoint { x: t.x(), y: t.y(), z: t.z() }
    }
    /// the call's unit's `GetNearestFootprintTile(<object>, &x, &y)`.
    #[cfg(test)]
    fn footprint_tile(&mut self, object: Option<UnitHandle>) -> (i32, i32);
}

/// A broken link ends the walk at the last live part.
fn first_part_in(world: &crate::World, mut unit: Option<UnitHandle>) -> Option<UnitHandle> {
    while let Some(previous) =
        world.units().get_by_handle(unit).and_then(|u| u.complex.mPreviousPart).and_then(|id| world.units().key_of(id))
    {
        unit = Some(previous);
    }
    unit
}

pub(crate) fn moves_freely_in(world: &crate::World, unit: &crate::world::Unit) -> bool {
    super::retaliation::Behavior::read(world, unit).is_some_and(|behavior| behavior.moves_freely)
}

pub(crate) fn side_part_in(w: &crate::World, u: &UnitView<'_>) -> Option<bool> {
    let g = u.complex_unit_in(w)?;
    let (next, previous) = (g.next_part_id(), g.previous_part_id());
    let after_next = next.and_then(|nid| UnitView::from_world_id(w, nid)?.next_part_id());
    let middle = next.is_some() && after_next.is_none() && previous.is_some();
    Some((next.is_none() && previous.is_some()) || middle)
}

/// A candidate's combat and upgrade fields, resolved once against the
/// projectile's world. Geometry is looked up only after filtering the body.
#[derive(Default)]
struct Body {
    complex: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    category: u32,
    unit_type: u32,
    flags: u32,
    model: bool,
    scale: f32,
    built: bool,
    hp: i32,
    max_hp: i32,
    high: bool,
    over_walls: bool,
}

trait ImpactWalk {
    fn body(&self, object: Option<UnitHandle>) -> Body;
    fn at(&self, object: Option<UnitHandle>) -> Ge3DPoint;
    fn region(&self, unit: Option<UnitHandle>) -> Option<Vec<Option<UnitHandle>>>;
    fn targetable(&self, candidate: Option<UnitHandle>) -> bool;
    fn passable(&self, candidate: Option<UnitHandle>, unit: Option<UnitHandle>) -> bool;
    fn carrier(&self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    fn enemies(&self, player: Option<PlayerHandle>, other: Option<PlayerHandle>) -> bool;
    fn fire_high_set(&self, unit: Option<UnitHandle>) -> bool;
    fn raise_fire(&mut self, owner: Option<UnitHandle>);
    fn collides(
        &mut self,
        unit: Option<UnitHandle>,
        candidate: Option<UnitHandle>,
        line: Option<&Ge3DLine>,
        lod: u32,
        scale: f32,
    ) -> bool;
}

pub(super) fn targetable_in(world: &crate::World, attacker: Option<UnitHandle>, object: Option<UnitHandle>) -> bool {
    crate::world::UnitView::from_world_handle(world, object).and_then(|u| u.class_in(world)).is_some_and(|class| {
        super::leaves::targetable(&crate::units::uh_body::targetable_input(world, UnitHandle::opt_u64(attacker), class))
    })
}

pub(super) fn impact_region(world: &crate::World, unit: Option<UnitHandle>) -> Option<Vec<Option<UnitHandle>>> {
    let table = world.map()?.unit_regions_ref()?;
    let u = world.units().get_by_handle(unit)?;
    let size = table.size();
    table.region(u.rts.mTileX.wrapping_div(size) as u32, u.rts.mTileY.wrapping_div(size) as u32).cloned()
}

impl ImpactWalk for crate::World {
    fn body(&self, object: Option<UnitHandle>) -> Body {
        let Some(r) = store::unit_of_in(self, object) else { return Body::default() };
        let stats = store::stats_of_in(self, r.stats);
        Body {
            complex: complex_in(self, object, r.complex),
            player: r.player,
            category: r.category,
            unit_type: r.unit_type.unwrap_or(u32::MAX),
            flags: r.class_flags as u32,
            model: self
                .units()
                .get_by_handle(object)
                .is_some_and(|u| u.physical_model.model.is_some() || u.physical_model.built.is_some()),
            scale: stats.as_ref().map_or(0., |s| f32::from_bits(s.scale)),
            built: r.built != 0,
            hp: r.hit_points,
            max_hp: stats.as_ref().map_or(0, |s| s.max_hit_points),
            high: super::query_views::class_value(self, object, true, |u, _| u.complex_fields().mIsFiringHigh)
                .unwrap_or(false),
            over_walls: stats.is_some_and(|s| s.can_fire_over_walls != 0),
        }
    }

    fn at(&self, object: Option<UnitHandle>) -> Ge3DPoint {
        if let Some(r) = store::unit_of_in(self, object).filter(|r| r.object_kind == EE_COMBAT_STORED_COMPLEX_UNIT) {
            let [x, y, z] = r.location.map(f32::from_bits);
            return Ge3DPoint { x, y, z };
        }
        let [x, y, z] =
            crate::world::UnitView::from_world_handle(self, object).map_or([0.; 3], |u| u.location_in(self));
        Ge3DPoint { x, y, z }
    }

    fn region(&self, unit: Option<UnitHandle>) -> Option<Vec<Option<UnitHandle>>> {
        impact_region(self, unit)
    }

    fn targetable(&self, candidate: Option<UnitHandle>) -> bool {
        targetable_in(self, None, candidate)
    }
    fn passable(&self, candidate: Option<UnitHandle>, unit: Option<UnitHandle>) -> bool {
        crate::units::rec::unit_and_class_in(self, UnitHandle::opt_u64(candidate))
            .is_some_and(|(u, c)| crate::units::unit_calls::unit_is_passable_by(self, u, c, UnitHandle::opt_u64(unit)))
    }
    fn carrier(&self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        first_part_in(self, unit)
    }
    fn enemies(&self, player: Option<PlayerHandle>, other: Option<PlayerHandle>) -> bool {
        let id = store::player_of_in(self, other).map_or(0, |p| p.id);
        store::player_of_in(self, player).is_some_and(|p| p.enemies.get(id as usize).is_some_and(|&v| v != 0))
    }
    fn fire_high_set(&self, unit: Option<UnitHandle>) -> bool {
        self.units()
            .get_by_handle(unit)
            .and_then(|u| self.class(u.unit.mUnitClass?))
            .is_some_and(|c| crate::app::unit_sets::contains_in(self, SET_FIRE_HIGH as usize, c.fields.mUnitType))
    }
    fn raise_fire(&mut self, owner: Option<UnitHandle>) {
        if let Some(u) = self.units_mut().get_by_handle_mut(owner) {
            u.complex.mIsFiringHigh = true;
        }
    }
    fn collides(
        &mut self,
        unit: Option<UnitHandle>,
        candidate: Option<UnitHandle>,
        line: Option<&Ge3DLine>,
        lod: u32,
        scale: f32,
    ) -> bool {
        let (Some(a), Some(b)) = (self.units().get_by_handle(unit), self.units().get_by_handle(candidate)) else {
            return false;
        };
        let rows = line.map(|line| {
            [line.start.x, line.start.y, line.start.z, line.direction.x, line.direction.y, line.direction.z]
        });
        crate::geom::collision::units_scaled_walk(self.graphics().models(), a, b, rows.as_ref(), lod, scale)
    }
}

pub(super) fn complex_in(world: &crate::World, object: Option<UnitHandle>, kind: u8) -> Option<UnitHandle> {
    match kind {
        EE_COMBAT_STORED_COMPLEX_SELF => object,
        EE_COMBAT_STORED_COMPLEX_NONE => None,
        _ => crate::world::UnitView::from_world_handle(world, object)?.complex_key_in(world),
    }
}

impl Body {
    fn hits(
        &self,
        h: &mut impl ImpactWalk,
        unit: Option<UnitHandle>,
        candidate: Option<UnitHandle>,
        line: Option<&Ge3DLine>,
        lod: u32,
    ) -> bool {
        let mut scale = 1.;
        if !self.built {
            scale = self.hp as f32 / self.max_hp as f32;
            if scale == 0. {
                return false;
            }
            if scale < MIN_CONSTRUCTION_SCALE {
                scale = MIN_CONSTRUCTION_SCALE;
            }
        }
        h.collides(unit, candidate, line, lod, scale)
    }
}

/// The impact walk tests geometry and unit records without mutating the
/// launcher until a hit has been selected.
#[derive(Default)]
struct Projectile {
    position: Ge3DPoint,
    goal: Ge3DPoint,
    scale: f32,
    owner: Option<UnitHandle>,
    /// the goal's target, for a shot that has an attack goal
    attack: bool,
    target: Option<UnitHandle>,
}
impl Projectile {
    fn read(world: &crate::World, unit: Option<UnitHandle>) -> Self {
        let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return Self::default() };
        let [x, y, z] = u.location_in(world);
        let position = Ge3DPoint { x, y, z };
        let [x, y, z] = u.contact_location();
        let goal = Ge3DPoint { x, y, z };
        let attack = u.class_in(world).is_some() && u.goal_in(world).is_some_and(|g| g.0 == 2);
        Self {
            position,
            goal,
            scale: u.model_scale_in(world),
            owner: u.owner_id().and_then(|id| world.units().key_of(id)),
            attack,
            target: if attack { super::cg_query::shot_target_in(world, unit) } else { None },
        }
    }
}

pub(crate) fn impact_in(world: &mut crate::World, unit: Option<UnitHandle>) -> Option<UnitHandle> {
    let shot = Projectile::read(world, unit);
    impact(world, unit, shot)
}

/// `EEUnitClass::FindImpactUnit(unit)`: the unit a shot hits, its attack target first, then its region's units in
/// storage order (walls, enemies); a hit on a fire-high set unit that is not the target makes the launcher fire high.
fn impact(h: &mut impl ImpactWalk, unit: Option<UnitHandle>, shot: Projectile) -> Option<UnitHandle> {
    let Projectile { position, goal, scale, owner, attack, target: goal_target } = shot;
    let target = goal_target.and_then(|_| h.body(goal_target).complex);
    let direction = GeVector { x: goal.x - position.x, y: goal.y - position.y, z: goal.z - position.z };
    let segment = direction.magnitude_squared() > scale * scale;
    let line = Ge3DLine { start: position, direction };
    let line = segment.then_some(&line);
    let source = h.body(unit);
    let mut result = None;
    if target.is_some() {
        let body = h.body(target);
        if body.model {
            let to = h.at(target);
            let (dz, dy, dx) = (position.z - to.z, position.y - to.y, position.x - to.x);
            let distance = dx * dx + dy * dy + dz * dz;
            let reach = source.scale + body.scale;
            if distance <= reach * reach {
                let lod = if body.scale < LARGE_UNIT_SCALE { 1 } else { 2 };
                if body.hits(h, unit, target, line, lod) {
                    result = target;
                }
            }
        }
    }
    let launcher = h.body(owner);
    if result.is_none() {
        if matches!(source.unit_type, TYPE_FLAMING_ARROW | TYPE_PILUM | TYPE_ICBM) {
            return None;
        }
        let region = h.region(unit)?;
        for candidate in region {
            if !h.targetable(candidate) || candidate == owner {
                continue;
            }
            let body = h.body(candidate);
            if body.flags & launcher.flags & EE_COMBAT_CLASS_PARATROOPER_BOMBER != 0 || !body.model {
                continue;
            }
            let lod = if body.scale >= LARGE_UNIT_SCALE { 2 } else { 1 };
            if body.flags & EE_COMBAT_CLASS_WALL != 0 {
                if h.passable(candidate, unit) {
                    continue;
                }
                let goal_carrier = if target.is_some() { h.carrier(target) } else { None };
                if goal_carrier != h.carrier(candidate) && launcher.over_walls && launcher.high {
                    continue;
                }
            } else {
                if body.player == source.player
                    || !h.enemies(source.player, body.player)
                    || body.hp <= 0
                    || body.flags & EE_COMBAT_CLASS_PROJECTILE != 0
                {
                    continue;
                }
                if (source.category != CATEGORY_BOMB
                    && source.unit_type != TYPE_METEOR
                    && matches!(
                        body.category,
                        CATEGORY_BUILDING | CATEGORY_BUILDING19 | CATEGORY_MINING_BUILDING | CATEGORY_FORTRESS
                    ))
                    || body.unit_type == TYPE_RES_FISH
                {
                    continue;
                }
            }
            if body.hits(h, unit, candidate, line, lod) {
                result = candidate;
                break;
            }
        }
    }
    if result.is_some()
        && attack
        && owner.is_some()
        && result != goal_target
        && h.fire_high_set(result)
        && !launcher.high
    {
        h.raise_fire(owner);
    }
    result
}

/// Snapshot the weapon and its initial tag before any trajectory or
/// location callback. Range-only conversion checks do not emit CBQR.
#[cfg(not(test))]
pub(super) struct WeaponReach {
    sample: super::leaves::ReachSample,
    before: Option<u32>,
    trace: super::captured::FormulaTrace,
}

#[cfg(not(test))]
impl WeaponReach {
    pub(super) fn read(w: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> Self {
        Self {
            sample: super::leaves::ReachSample::read(w, unit, target, super::leaves::ReachUse::Check),
            before: Some(w.units().get_by_handle(unit).map_or(0, |u| u.complex.mWeaponTagPoint)),
            trace: super::captured::FormulaTrace::for_session(&w.shared),
        }
    }
    pub(super) fn conversion(w: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> Self {
        Self {
            sample: super::leaves::ReachSample::Direct(super::leaves::RangeSample::read(w, unit, target)),
            before: None,
            trace: super::captured::FormulaTrace::for_session(&w.shared),
        }
    }
    pub(super) fn resolve(
        self,
        h: &mut Stored<'_, impl super::world::WorldHost>,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        scope: super::cg_query::CaptureScope,
        sim_world: &mut crate::World,
    ) -> bool {
        use super::capture_units::game::{capture_read_with, ReadCapture};
        h.trace = Some(self.trace);
        let reach = in_reach(h, unit, target, self.sample, sim_world);
        if let Some(before) = self.before.filter(|_| !scope.query) {
            capture_read_with(
                h.action_session(),
                unit,
                |view| ReadCapture {
                    which: 0,
                    func: super::cg_query::EE_COMBAT_HR_IN_REACH,
                    target,
                    result: i32::from(reach),
                    extra: [before, view.map_or(0, |u| u.complex.mWeaponTagPoint), 0],
                },
                sim_world,
            );
        }
        reach
    }
}

/// `EEComplexUnit::IsInReach(target)` of `unit`: melee contact, the range test, or a ballistic shot from any weapon
/// tag point (it leaves the point that hit, or the first); a legionnaire's special attack uses its heal range.
fn in_reach(
    #[cfg(not(test))] h: &mut Stored<'_, impl super::world::WorldHost>,
    #[cfg(test)] h: &mut impl QueryHost,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    #[cfg(not(test))] sample: super::leaves::ReachSample,
    sim_world: &mut crate::World,
) -> bool {
    use super::leaves::ReachUse;
    #[cfg(not(test))]
    {
        use super::leaves::ReachResult;
        match sample.resolve(h, unit, target, ReachUse::Check, sim_world) {
            ReachResult::Contact(result) | ReachResult::Direct(result) => return result,
            ReachResult::Ballistic(false) => return false,
            ReachResult::Ballistic(true) => {}
        }
    }
    #[cfg(test)]
    {
        use super::leaves::ReachKind;
        match ReachKind::recorded(h, unit, target, ReachUse::Check, sim_world) {
            ReachKind::Unavailable => return false,
            ReachKind::Melee => {
                let distance = h.hit_distance_squared(sim_world, target);
                return h.in_contact_range(sim_world, target, distance);
            }
            ReachKind::Direct => return h.in_range_to_hit(sim_world, target),
            ReachKind::Ballistic { radius, reach } => {
                if !(h.hit_distance_squared(sim_world, target) <= (radius + reach) * (radius + reach)) {
                    return false;
                }
            }
        }
    }
    let mut cycle: Option<WeaponCycle> = None;
    loop {
        #[cfg(not(test))]
        let (mut attempt, result) = {
            use crate::units::{uu_body, uu_fill::AttachPose, uu_line};
            let owner = h.action_session();
            let mut line = uu_line::game::Game::for_owner(owner);
            // The previous trajectory may have changed tags. Read its
            // successor's pose before resolving geometry outside the edit.
            let (attempt, pose) = {
                let world = &mut *sim_world;
                let attempt = WeaponCycle::select_in(world, unit, cycle);
                (attempt, AttachPose::read(&line, world, UnitHandle::opt_u64(unit)))
            };
            let (_, tag) = pose.resolve(&mut line);
            (
                attempt,
                uu_body::game::ballistic_from(
                    &mut line,
                    UnitHandle::opt_u64(unit),
                    UnitHandle::opt_u64(target),
                    tag,
                    sim_world,
                ),
            )
        };
        #[cfg(test)]
        let (mut attempt, result) = {
            let attempt = cycle.unwrap_or_else(|| {
                WeaponCycle::new(h.weapon_tag_count(sim_world, unit), h.weapon_tag(sim_world, unit))
            });
            if h.weapon_tag(sim_world, unit) != attempt.index {
                h.set_weapon_tag(unit, attempt.index);
            }
            (attempt, h.ballistic_hit(sim_world, target))
        };
        if result || !attempt.advance() {
            return result;
        }
        cycle = Some(attempt);
    }
}

/// Keep the initial count and starting point even if a callback changes
/// the animation or the selected tag during an attempt.
struct WeaponCycle {
    count: u32,
    first: u32,
    index: u32,
}
impl WeaponCycle {
    fn new(count: u32, first: u32) -> Self {
        Self { count, first, index: first }
    }
    #[cfg(not(test))]
    fn select_in(world: &mut crate::World, unit: Option<UnitHandle>, next: Option<Self>) -> Self {
        let Some(attempt) = next else {
            let (count, first) = super::world::weapon_tags(world, unit);
            return Self::new(count, first);
        };
        let current = super::query_views::class_value(world, unit, true, |u, _| u.complex_fields().mWeaponTagPoint)
            .unwrap_or_default();
        if current != attempt.index {
            if let Some(u) = world.units_mut().get_by_handle_mut(unit) {
                u.complex.mWeaponTagPoint = attempt.index;
            }
        }
        attempt
    }
    fn advance(&mut self) -> bool {
        if self.count <= 1 {
            return false;
        }
        self.index = self.index.wrapping_add(1) % self.count;
        self.index != self.first
    }
}

/// `EEUGAttackUnit::IsStillReachable(unit)`: a melee unit must reach the target, any unit find an attack spot, at
/// most 25 path attempts; if not, the unit starts ignoring the target (unless it already does).
#[cfg(test)]
pub fn still_reachable(h: &mut impl QueryHost, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
    let (target, melee) = (h.attack_target(), h.class_flags(unit) & EE_COMBAT_CLASS_MELEE != 0);
    let mut result = false;
    if !melee || h.can_reach_unit(sim_world, target) {
        let complex = h.complex_unit(target, sim_world);
        result = h.attack_reachable(sim_world, complex);
        if result {
            result = h.path_attempts(sim_world, unit) <= 0x19;
            if result {
                return result;
            }
        }
    }
    let complex = h.complex_unit(target, sim_world);
    if complex.is_some() && !h.target_ignored(sim_world, complex) {
        h.ignore_target(complex);
    }
    result
}

/// Read the carrier command and record CBQR against the same goal generation.
pub(super) fn gate_closed(goal: super::goal_objects::GoalRecord<'_>, unit: Option<UnitHandle>) -> bool {
    let world = goal.world;
    let target = goal.attack().target;
    let result = gate_closed_in(world, target);
    super::capture_units::capture_gate(world, [unit, target], result);
    result
}

/// `EEUGAttackUnit::IsGateClosed(unit)`: the target is a gate's middle part whose gate is not closed (despite the
/// name).
fn gate_closed_in(world: &crate::World, target: Option<UnitHandle>) -> bool {
    let Some(record) = store::unit_of_in(world, target) else { return false };
    if record.category != CATEGORY_GATE
        || UnitView::from_world_handle(world, target).and_then(|u| side_part_in(world, &u)).unwrap_or(false)
    {
        return false;
    }
    let complex = complex_in(world, target, record.complex);
    let carrier = first_part_in(world, complex);
    store::unit_of_in(world, carrier).is_none_or(|r| r.command != ACTION_CLOSED)
}

/// A single goal read supplies both the current class range and the positions.
/// Simple units still use the transformation even though their combat record
/// has no stored location.
pub(crate) fn heal_in_range(world: &crate::World, healer: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
    let range = super::query_views::class_value(world, healer, false, |_, class| class.unit_class().fields.mHealRange)
        .unwrap_or_default();
    let position = |object| {
        let m = world.units().get_by_handle(object).map_or([[0.; 4]; 4], |u| u.physical_model.location.m);
        Ge3DPoint { x: m[0][3], y: m[1][3], z: m[2][3] }
    };
    crate::combat::within_range(position(healer).distance_to_squared(position(target)), range) != 0
}

#[derive(Default)]
struct SearchTile {
    xy: (i32, i32),
    player: Option<PlayerHandle>,
    hp: i32,
    complex: Option<UnitHandle>,
    previous: Option<UnitHandle>,
    next: Option<UnitHandle>,
    timer: i32,
}

trait EnemyWalk {
    fn tile(&self, object: Option<UnitHandle>) -> SearchTile;
    fn dummy(&self, object: Option<UnitHandle>) -> bool;
    fn sight(&self, unit: Option<UnitHandle>) -> f32;
    fn hostile(&self, player: Option<PlayerHandle>, other: Option<PlayerHandle>) -> bool;
    fn targetable_by(&self, unit: Option<UnitHandle>, candidate: Option<UnitHandle>) -> bool;
    fn visible(&self, unit: Option<UnitHandle>, seen: Option<UnitHandle>) -> bool;
    fn footprint(&self, unit: Option<UnitHandle>, candidate: Option<UnitHandle>) -> (i32, i32);
}

#[cfg(not(test))]
impl EnemyWalk for crate::World {
    fn tile(&self, object: Option<UnitHandle>) -> SearchTile {
        let Some(u) = self.units().get_by_handle(object) else { return SearchTile::default() };
        let r = store::unit_record(self, u);
        SearchTile {
            xy: (r.tile_x, r.tile_y),
            player: r.player,
            hp: r.hit_points,
            complex: complex_in(self, object, r.complex),
            previous: u.tile_node.and_then(|node| UnitHandle::from_raw(node.prev as usize)),
            next: u.tile_node.and_then(|node| UnitHandle::from_raw(node.next as usize)),
            timer: r.target_search_timer,
        }
    }
    fn dummy(&self, object: Option<UnitHandle>) -> bool {
        crate::units::host_fwd::is_dummy_head(UnitHandle::opt_u64(object))
    }
    fn sight(&self, unit: Option<UnitHandle>) -> f32 {
        UnitView::from_world_handle(self, unit).map_or(0., |u| super::query_views::sight_range(self, &u))
    }
    fn hostile(&self, player: Option<PlayerHandle>, other: Option<PlayerHandle>) -> bool {
        let id = store::player_of_in(self, other).map_or(0, |p| p.id);
        id != 0
            && store::player_of_in(self, player).is_some_and(|p| p.enemies.get(id as usize).is_some_and(|&v| v != 0))
    }
    fn targetable_by(&self, unit: Option<UnitHandle>, candidate: Option<UnitHandle>) -> bool {
        targetable_in(self, unit, candidate)
    }
    fn visible(&self, unit: Option<UnitHandle>, seen: Option<UnitHandle>) -> bool {
        let player = UnitView::from_world_handle(self, unit).and_then(|u| u.player_in(self)).map(|p| p.key());
        super::leaves::seen_by_in(self, seen, Some(player), true)
    }
    fn footprint(&self, unit: Option<UnitHandle>, candidate: Option<UnitHandle>) -> (i32, i32) {
        let (_, x, y) = crate::units::eu_body::game::nearest_tile_in(
            self,
            (UnitHandle::opt_u64(unit), UnitHandle::opt_u64(candidate)),
        );
        (x as i32, y as i32)
    }
}

/// Walk the x-sorted list in alternating order. The first link's complex
/// unit remains the visibility subject on each side, even as we advance.
/// Visibility can record a footprint, so keep it after the HP check.
fn enemy_in_range(w: &impl EnemyWalk, unit: Option<UnitHandle>) -> bool {
    let source = w.tile(unit);
    if source.timer > 0 {
        return false;
    }
    let (x, y) = source.xy;
    let reach = w.sight(unit);
    let outer = (reach + 4.) * (reach + 4.);
    let reach_squared = reach * reach;
    let mut links = [source.previous, source.next];
    let seen = links.map(|link| link.and_then(|_| w.tile(link).complex));
    while links != [None, None] {
        for (side, link) in links.iter_mut().enumerate() {
            let candidate = *link;
            if candidate.is_none() {
                continue;
            }
            let forward = side == 0;
            if forward && w.dummy(candidate) {
                *link = None;
                continue;
            }
            let tile = w.tile(candidate);
            let dx = x.wrapping_sub(tile.xy.0);
            let distance = dx.wrapping_mul(dx) as f32;
            // Preserve the original distinct comparisons for unordered ranges.
            if (forward && !(distance <= outer)) || (!forward && outer < distance) {
                *link = None;
                continue;
            }
            *link = if forward { tile.previous } else { tile.next };
            if tile.player == source.player
                || !w.hostile(source.player, tile.player)
                || !w.targetable_by(unit, candidate)
                || tile.hp <= 1
                || !w.visible(unit, seen[side])
            {
                continue;
            }
            let (tx, ty) = w.footprint(unit, candidate);
            let dx = x.wrapping_sub(tx);
            let dy = y.wrapping_sub(ty);
            if !(reach_squared < dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx)) as f32) {
                return true;
            }
        }
    }
    false
}

/// Visibility records precede CBQR, which includes the raw post-search timer.
#[cfg(not(test))]
pub(super) fn search_enemies(world: &crate::World, source: &crate::world::Unit) -> bool {
    let result = enemy_in_range(world, source.key());
    super::capture_units::capture_enemy(world, source, result);
    result
}

// ---- the facing test

/// `FacesPoint`'s reads (plain): the unit's location, the point, the class's arc, offset and broadside flag, the unit's
/// type and special attack, its model's turret part count and its stats' scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatFacingIn {
    /// `mPhysicalModel.GetLocation()` (`mMatrix`, row by row)
    pub location: [f32; 16],
    /// the point's x, y
    pub point: [f32; 2],
    pub use_tolerance: i32,
    /// the class (`this`)'s `mFiringArc`, `mFacingOffset`, `mFiresBroadside`
    pub firing_arc: f32,
    pub facing_offset: f32,
    pub fires_broadside: i32,
    /// the unit's `mUnitClass->GetUnitType()`, `mIsSpecialAttack`
    pub unit_type: i32,
    pub special_attack: i32,
    /// `GetModel()->GetNumParts()` (its `mTurretParts.size()`)
    pub turrets: i32,
    /// `mStats->GetScale()`
    pub scale: f32,
}

/// One turret part: its `mPosition`, the model's `GetTurretPartTransformation(i)`, the unit's `mTurretAngles[i]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatTurret {
    pub position: [f32; 3],
    pub transformation: [f32; 16],
    pub angle: f32,
}

/// `EEUnitClass::FacesPoint`: the unit (or its turrets) faces the point within its firing arc (`use_tolerance`) or
/// the fixed tolerance; a broadside ship also counts its opposite side. `turret(i)` reads turret part `i`.
pub fn faces_point(i: &EeCombatFacingIn, turret: impl FnMut(i32) -> EeCombatTurret) -> bool {
    let location = matrix(&i.location);
    let position = Ge3DPoint { x: location.x(), y: location.y(), z: location.z() };
    let mut tolerance = i.firing_arc;
    if (i.unit_type == TYPE_SP15_CAPITAL_SHIP || i.unit_type == TYPE_CAPITAL_SHIP_YAMATO) && i.special_attack != 0 {
        tolerance = SPECIAL_ARC;
    }
    if i.turrets > 0 {
        return turrets_face_point(i, &location, turret);
    }
    if (i.point[0] == position.x && i.point[1] == position.y) || tolerance == FULL_ARC {
        return true;
    }
    let mut direction = GeVector { x: i.point[0] - position.x, y: i.point[1] - position.y, z: 0.0 };
    direction.normalize();
    let mut rotation = GeTransformation::IDENTITY;
    rotation.set_orientation(RotationOrder::Ypr, i.facing_offset, 0.0, 0.0);
    let rotated = rotation.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
    let mut forward = location.apply_vector(rotated);
    forward.z = 0.0;
    forward.normalize();
    // the C++'s two tests (a NaN stays NaN, as with clamp)
    let dot = forward.dot(direction).clamp(-1.0, 1.0);
    let angle = um_arccos(dot).abs();
    if i.fires_broadside == 0 {
        if i.use_tolerance != 0 {
            return angle <= tolerance * 0.5;
        }
        return angle <= FACING_TOLERANCE;
    }
    let opposite = (angle - PI).abs();
    if i.use_tolerance != 0 {
        let half = tolerance * 0.5;
        return angle <= half || opposite <= half;
    }
    angle <= FACING_TOLERANCE || opposite <= FACING_TOLERANCE
}

/// `EEUnitClass::TurretsFacePoint`: every turret part faces the point within the class's arc (`use_tolerance`, the
/// arc itself, not the special one) or the fixed tolerance.
fn turrets_face_point(
    i: &EeCombatFacingIn,
    location: &GeTransformation,
    mut turret: impl FnMut(i32) -> EeCombatTurret,
) -> bool {
    let mut result = true;
    for index in 0..i.turrets.max(0) {
        if !result {
            return false;
        }
        let part = turret(index);
        let offset =
            Ge3DPoint { x: i.scale * part.position[0], y: i.scale * part.position[1], z: i.scale * part.position[2] };
        let world = location.apply_point(offset);
        let mut direction = GeVector { x: i.point[0] - world.x, y: i.point[1] - world.y, z: 0.0 };
        direction.normalize();
        let mut rotation = GeTransformation::IDENTITY;
        rotation.set_orientation(RotationOrder::Ypr, part.angle, 0.0, 0.0);
        let rotated = rotation.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
        let part_facing = matrix(&part.transformation).apply_vector(rotated);
        let mut facing = location.apply_vector(part_facing);
        facing.z = 0.0;
        facing.normalize();
        let mut dot = facing.z * direction.z + facing.y * direction.y + direction.x * facing.x;
        if dot > 1.0 {
            dot = 1.0;
        } else if !(dot >= -1.0) {
            dot = -1.0;
        }
        let mut angle = um_arccos(dot);
        if !(angle >= 0.0) {
            angle = -angle;
        }
        result = if i.use_tolerance != 0 { !(angle > i.firing_arc * 0.5) } else { !(angle > FACING_TOLERANCE) };
    }
    result
}

// ---- the plain reads from the unit store (R5b.4's ee_units store, step 4 of the combat plan)

/// A host whose plain reads of a unit come from the core lane's unit store ([`crate::store`]: the record of the object,
/// the store's own or, for a unit out of every list, filled from the object) and whose player reads come from the
/// players' tables; the other reads go to the host (and these too when there is no record: no object, or a test's
/// store without it).
pub struct Stored<'a, H: QueryHost> {
    // The first formula input binds this query to its source session.
    pub(super) trace: Option<super::captured::FormulaTrace>,
    #[cfg(test)]
    world: Option<&'a crate::World>,
    pub host: &'a mut H,
}

impl<'a, H: QueryHost> Stored<'a, H> {
    pub fn new(host: &'a mut H) -> Self {
        Stored {
            trace: None,
            host,
            #[cfg(test)]
            world: None,
        }
    }

    #[cfg(test)]
    pub(super) fn with_world(host: &'a mut H, world: &'a crate::World) -> Self {
        Self { host, world: Some(world), trace: None }
    }

    #[cfg(test)]
    pub(super) fn fixture_records<R>(&mut self, f: impl FnOnce(&crate::World) -> R) -> R {
        if let Some(world) = self.world {
            return self.read_records(f, world);
        }
        let owner = self.host.world_owner().expect("fixture owner");
        owner.inspect(|world| {
            self.trace.get_or_insert_with(|| super::captured::FormulaTrace::for_session(&world.shared));
            f(world)
        })
    }
    pub(super) fn read_records<R>(&mut self, f: impl FnOnce(&crate::World) -> R, sim_world: &crate::World) -> R {
        let trace = &mut self.trace;
        let read = |w: &crate::World| {
            trace.get_or_insert_with(|| super::captured::FormulaTrace::for_session(&w.shared));
            f(w)
        };
        #[cfg(test)]
        if let Some(world) = self.world {
            return read(world);
        }
        #[cfg(test)]
        let _owner = self.host.world_owner().expect("record fixture requires an owner or a borrowed world");
        #[cfg(not(test))]
        let _owner = self.host.action_session();
        read(sim_world)
    }
}

/// Read both owners from one arena generation, including dying units that
/// are absent from player lists. Missing records have no owner.
pub(super) fn owners(world: &crate::World, units: [Option<UnitHandle>; 2]) -> [Option<PlayerHandle>; 2] {
    units.map(|unit| store::unit_of_in(world, unit)?.player)
}

pub(super) fn friendly_blocker(world: &crate::World, unit: Option<UnitHandle>, blocker: Option<UnitHandle>) -> bool {
    let [other, player] = owners(world, [blocker, unit]);
    other == player || !world.enemies(player, other)
}

/// The complex unit that the combat record names. The outer `None`: no record, or a link the record leaves to the arena.
pub(super) fn stored_complex(world: &crate::World, object: Option<UnitHandle>) -> Option<Option<UnitHandle>> {
    match store::unit_of_in(world, object)?.complex {
        EE_COMBAT_STORED_COMPLEX_SELF => Some(object),
        EE_COMBAT_STORED_COMPLEX_NONE => Some(None),
        _ => None,
    }
}

impl<H: QueryHost> QueryHost for Stored<'_, H> {
    fn action_session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.host.action_session()
    }

    #[cfg(test)]
    fn world_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        self.host.world_owner()
    }
    #[cfg(test)]
    fn complex_unit(&mut self, object: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        self.read_records(|w| stored_complex(w, object), sim_world)
            .unwrap_or_else(|| self.host.complex_unit(object, sim_world))
    }
    #[cfg(test)]
    fn unit_owner(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.host.unit_owner(object)
    }
    #[cfg(test)]
    fn goal_target(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.host.goal_target(object)
    }
    #[cfg(test)]
    fn unit_player(&mut self, object: Option<UnitHandle>, sim_world: &crate::World) -> Option<PlayerHandle> {
        self.read_records(|w| store::unit_of_in(w, object).map(|r| r.player), sim_world)
            .unwrap_or_else(|| self.host.unit_player(object, sim_world))
    }
    #[cfg(test)]
    fn attack_target(&mut self) -> Option<UnitHandle> {
        self.host.attack_target()
    }
    #[cfg(test)]
    fn set_weapon_tag(&mut self, object: Option<UnitHandle>, tag: u32) {
        self.host.set_weapon_tag(object, tag)
    }
    #[cfg(test)]
    fn ignore_target(&mut self, object: Option<UnitHandle>) {
        self.host.ignore_target(object)
    }
    #[cfg(test)]
    fn location(&mut self, object: Option<UnitHandle>) -> GeTransformation {
        self.host.location(object)
    }
    #[cfg(test)]
    fn position(&mut self, object: Option<UnitHandle>, sim_world: &crate::World) -> Ge3DPoint {
        if let Some(r) = self
            .read_records(|w| store::unit_of_in(w, object), sim_world)
            .filter(|r| r.object_kind == EE_COMBAT_STORED_COMPLEX_UNIT)
        {
            return Ge3DPoint {
                x: f32::from_bits(r.location[0]),
                y: f32::from_bits(r.location[1]),
                z: f32::from_bits(r.location[2]),
            };
        }
        self.host.position(object, sim_world)
    }
    #[cfg(test)]
    fn footprint_tile(&mut self, object: Option<UnitHandle>) -> (i32, i32) {
        self.host.footprint_tile(object)
    }
}

/// The internal host of the reads (see [`QueryHost`]; `ctx` is the call's query context).
#[derive(Clone, Copy)]
pub struct EeCombatQueryHost<'a> {
    #[cfg(not(test))]
    pub owner: &'a dyn crate::world::game_hooks::GameWorld,
    #[cfg(test)]
    pub owner: Option<&'a dyn crate::world::game_hooks::GameWorld>,
    pub ctx: Option<&'a RefCell<QueryContext>>,
    /// the location's `mMatrix` row by row
    #[cfg(test)]
    pub location: fn(ctx: Option<&RefCell<QueryContext>>, object: Option<UnitHandle>) -> [f32; 16],
    #[cfg(test)]
    pub footprint_tile: fn(ctx: Option<&RefCell<QueryContext>>, object: Option<UnitHandle>) -> [i32; 2],
}

impl QueryHost for EeCombatQueryHost<'_> {
    #[cfg(not(test))]
    fn action_session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.owner
    }
    #[cfg(test)]
    fn world_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        self.owner
    }
    #[cfg(test)]
    fn complex_unit(&mut self, object: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        self.ctx.unwrap().borrow_mut().fixture.as_deref_mut().unwrap().complex_unit(object, sim_world)
    }
    #[cfg(test)]
    fn unit_owner(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.ctx.unwrap().borrow_mut().fixture.as_deref_mut().unwrap().unit_owner(object)
    }
    #[cfg(test)]
    fn goal_target(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.ctx.unwrap().borrow_mut().fixture.as_deref_mut().unwrap().goal_target(object)
    }
    #[cfg(test)]
    fn unit_player(&mut self, object: Option<UnitHandle>, sim_world: &crate::World) -> Option<PlayerHandle> {
        self.ctx.unwrap().borrow_mut().fixture.as_deref_mut().unwrap().unit_player(object, sim_world)
    }
    #[cfg(test)]
    fn attack_target(&mut self) -> Option<UnitHandle> {
        self.ctx.unwrap().borrow_mut().fixture.as_deref_mut().unwrap().attack_target()
    }
    #[cfg(test)]
    fn set_weapon_tag(&mut self, _object: Option<UnitHandle>, _tag: u32) {}
    #[cfg(test)]
    fn ignore_target(&mut self, _object: Option<UnitHandle>) {}
    #[cfg(test)]
    fn location(&mut self, object: Option<UnitHandle>) -> GeTransformation {
        matrix(&(self.location)(self.ctx, object))
    }
    #[cfg(test)]
    fn footprint_tile(&mut self, object: Option<UnitHandle>) -> (i32, i32) {
        let out = (self.footprint_tile)(self.ctx, object);
        (out[0], out[1])
    }
}

#[cfg(test)]
#[path = "reads_tests.rs"]
mod tests;
