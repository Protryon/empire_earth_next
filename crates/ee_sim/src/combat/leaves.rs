//! Range, lead position, visibility and drop point calculations.
//! Keep captures at the point of each decision and preserve the original order of
//! float operations, including double-precision square roots.

use crate::combat::decide::{
    drop_point, EeCombatDropIn, DROP_KIND_GOAL, DROP_KIND_MODEL, DROP_KIND_NONE, DROP_KIND_TILE,
};
use crate::combat::reads::{QueryHost, Stored, EE_COMBAT_CLASS_MELEE, EE_COMBAT_CLASS_WALL};
use crate::ids::{PlayerHandle, UnitHandle};

use crate::combat::screen::{hit_distance as screen_hit_distance, EeCombatHitDistanceIn};
use crate::combat::world::WorldHost;
use crate::combat::{can_reach, range, EeCombatRangeIn, EeCombatReachIn, CONTACT_MARGIN};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um::{sqrt, um_quadratic};

/// The tags of the captures made here.
const TAG_RANGE: u32 = u32::from_le_bytes(*b"CBRH");
const TAG_REACH: u32 = u32::from_le_bytes(*b"CBRC");

/// The categories and unit types the bodies compare (ee/EEUnitClassIDs.h).
const CATEGORY_PROJECTILE: i32 = 9;
const CATEGORY_BOMB: i32 = 0xb;
const CATEGORY_MISSILE: i32 = 0xc;
const CATEGORY_TORPEDO: i32 = 0x14;
const CATEGORY_GATE: u32 = 0x19;
const TYPE_ROMAN_LEGIONNAIRE: u32 = ee_data::known::unit::X04_ROMAN_LEGIONNAIRE as u32;
const TYPE_BALLOON_OBSERVATION: u32 = ee_data::known::unit::A_BALLOON10_OBSERVATION_BALLOON as u32;
const TYPE_HURRICANE: u32 = ee_data::known::unit::HURRICANE as u32;
const TYPE_WAYPOINT: u32 = ee_data::known::unit::WAYPOINT as u32;
const TYPE_TANK_OBSTACLE: u32 = ee_data::known::unit::B_TANK_OBSTACLE as u32;
const TYPE_VOLCANO: u32 = ee_data::known::unit::VOLCANO as u32;
const TYPE_X11_PROPHET: u32 = ee_data::known::unit::X11_HAUPTMANN_DURER_PROPHET as u32;
const TYPE_FLARE2: u32 = ee_data::known::unit::X_FLARE_2 as u32;
const TYPE_BALLOON_HOT_AIR: u32 = ee_data::known::unit::A_BALLOON09_HOT_AIR_BALLOON as u32;
const TYPE_ANTI_MATTER_STORM: u32 = ee_data::known::unit::ANTI_MATTER_STORM as u32;
/// the anti-air ammunition (`mAmmoType` 0x3c): its targets by the damage table
pub(crate) const AMMO_ANTI_AIR: i32 = 0x3c;

/// The capture record of a formula (the input's and the output's bytes), as `EECombatCapture` wrote it.
fn capture<H: WorldHost, I: crate::combat::captured::CaptureBytes, O: crate::combat::captured::CaptureBytes>(
    h: &mut H,
    tag: u32,
    input: &I,
    output: &O,
) {
    let first = crate::combat::captured::bytes_of(input);
    let second = crate::combat::captured::bytes_of(output);
    h.capture_bytes(tag, &first, &second);
}

#[cfg(test)]
fn hit_distance<H: WorldHost>(h: &mut H, target: Option<UnitHandle>, sim_world: &mut crate::World) -> f32 {
    h.hit_distance_squared(sim_world, target)
}

fn sphere(w: &crate::World, object: Option<UnitHandle>) -> f32 {
    super::query_views::class_value(w, object, false, |_, c| c.unit_class().fields.mInnerCollisionSphere)
        .unwrap_or_default()
}

fn range_target(w: &crate::World, target: Option<UnitHandle>, input: &mut EeCombatRangeIn) {
    input.building = i32::from(super::store::unit_of_in(w, target).is_some_and(|u| u.land_building != 0));
    input.inner_sphere = if input.building != 0 { sphere(w, target) } else { 0. };
}

fn range_input(w: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> EeCombatRangeIn {
    let source = super::store::unit_of_in(w, unit).unwrap_or_default();
    let mut input = EeCombatRangeIn {
        range: super::store::stats_of_in(w, source.stats).map_or(0., |s| f32::from_bits(s.range)),
        crusader: i32::from(source.crusader != 0),
        ..Default::default()
    };
    if input.crusader != 0 {
        input.heal_range = super::query_views::class_value(w, unit, false, |_, c| c.unit_class().fields.mHealRange)
            .unwrap_or_default();
    }
    range_target(w, target, &mut input);
    input
}

pub(crate) fn through_walls(w: &crate::World, unit: Option<UnitHandle>) -> bool {
    super::query_views::class_value(w, unit, false, |_, c| c.unit_class().fields.mShootsHigh).unwrap_or_default()
        || super::store::unit_of_in(w, unit)
            .and_then(|r| super::store::stats_of_in(w, r.stats))
            .is_some_and(|s| s.can_fire_over_walls != 0)
}

/// `EEIsInRangeToHit(unit, target)`: within range (a crusader's heal range; half a land building's inner sphere
/// off), on the same continent, and (unless the unit shoots high or over walls) a clear line.
#[cfg(test)]
pub fn in_range_to_hit<H: WorldHost>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    let input = {
        let mut input = EeCombatRangeIn { range: h.range(unit), ..Default::default() };
        input.crusader = i32::from(h.is_crusader(unit));
        if input.crusader != 0 {
            input.heal_range = h.heal_range(sim_world, unit);
        }
        input.distance_squared = hit_distance(h, target, sim_world);
        input.building = i32::from(h.land_building(target));
        if input.building != 0 {
            input.inner_sphere = h.inner_sphere(sim_world, target);
        }
        input
    };
    finish_range(h, unit, target, input, sim_world)
}

fn finish_range<H: WorldHost>(
    #[cfg(not(test))] h: &mut Stored<'_, H>,
    #[cfg(test)] h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    input: EeCombatRangeIn,
    sim_world: &mut crate::World,
) -> bool {
    let out = range(&input);
    capture(h, TAG_RANGE, &input, &out);
    if out == 0 {
        return false;
    }
    if h.other_continent(unit, target, sim_world) {
        return false;
    }
    // Flight reachability can change the class. Check wall clearance
    // together with the line endpoints only after that call returns.
    #[cfg(not(test))]
    {
        !crate::units::uu_line::game::range_blocked(
            h.action_session(),
            UnitHandle::opt_u64(unit),
            UnitHandle::opt_u64(target),
            sim_world,
        )
    }
    #[cfg(test)]
    {
        h.shoots_high(sim_world, unit) || h.fire_over_walls(unit) || h.obstruction(unit, target, sim_world).is_none()
    }
}

fn contact_input(
    w: &crate::World,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    distance: f32,
    radius: f32,
) -> EeCombatReachIn {
    let wall =
        super::store::unit_of_in(w, target).is_some_and(|r| u32::from(r.class_flags) & EE_COMBAT_CLASS_WALL != 0);
    EeCombatReachIn {
        distance_squared: distance,
        radius: sphere(w, unit),
        other_radius: if wall { 1. } else { radius },
        scale: CONTACT_MARGIN,
        flag_a: 0,
        flag_b: 0,
    }
}

/// `EEIsInContactRange(unit, target, distance_squared)`: the two inner spheres (a wall's 1) reach across the
/// distance (the hit distance when it is negative) with the contact margin.
#[cfg(test)]
pub fn in_contact_range<H: WorldHost>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    distance: f32,
    sim_world: &mut crate::World,
) -> bool {
    let input = {
        let mut d = distance;
        let mut radius = h.inner_sphere(sim_world, target);
        if distance < 0.0 {
            d = hit_distance(h, target, sim_world);
        }
        if h.class_flags(target) & EE_COMBAT_CLASS_WALL != 0 {
            radius = 1.0;
        }
        EeCombatReachIn {
            distance_squared: d,
            radius: h.inner_sphere(sim_world, unit),
            other_radius: radius,
            scale: CONTACT_MARGIN,
            flag_a: 0,
            flag_b: 0,
        }
    };
    finish_contact(h, input)
}

/// Calamity goals already hold their world while testing the range.
pub(crate) fn goal_contact(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
    let distance =
        crate::units::goal_split::contact_distance(world, UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target));
    let input = contact_input(world, unit, target, distance, sphere(world, target));
    let out = can_reach(&input);
    super::captured::FormulaTrace::for_session(&world.shared).record(b"CBRC", &input, &out);
    out != 0
}

fn finish_contact(h: &mut impl WorldHost, input: EeCombatReachIn) -> bool {
    let out = can_reach(&input);
    capture(h, TAG_REACH, &input, &out);
    out != 0
}

/// `EEIsAttackedBy(unit, target)`: the target's complex unit attacks the unit (never for a tower).
pub fn is_attacked_by(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
    use super::query_views::class_value;
    if class_value(world, unit, false, |_, c| c.unit_class().fields.mIsTower).unwrap_or(false) {
        return false;
    }
    let Some(record) = super::store::unit_of_in(world, target) else { return false };
    let complex = super::reads::complex_in(world, target, record.complex);
    complex.is_some()
        && class_value(world, complex, true, |u, _| u.goal_in(world).is_some_and(|g| g.0 == 2)).unwrap_or(false)
        && super::cg_query::shot_target_in(world, complex) == unit
}

fn translation(t: &GeTransformation) -> Ge3DPoint {
    Ge3DPoint { x: t.x(), y: t.y(), z: t.z() }
}

/// `EEGetLeadPosition(attacker, target, out)`: where the attacker aims at a moving target (more than one waypoint):
/// the intercept point along the target's heading (the quadratic of the two speeds) when it lies on the map, else the
/// target's location. `out` is the caller's point (read by the map test when no root is found, as the original's).
pub(super) fn lead_position(
    world: &crate::World,
    attacker: Option<UnitHandle>,
    complex: Option<UnitHandle>,
    out: &mut Ge3DPoint,
) {
    let location = |handle| GeTransformation {
        m: crate::world::view::UnitView::from_world_handle(world, handle)
            .map_or([[0.; 4]; 4], |u| u.transform_in(world)),
    };
    let from = translation(&location(attacker));
    let transform = location(complex);
    let position = translation(&transform);
    let path = world.units().get_by_handle(complex).and_then(|u| u.waypoints.as_deref());
    if let Some(path) = path.filter(|p| complex.is_some() && attacker.is_some() && p.len() as i32 > 1) {
        let distance = from.distance_to(position);
        let speed = |handle| {
            world
                .units()
                .get_by_handle(handle)
                .map_or(0., |unit| crate::units::pm_flight::rates_in(world, unit).linear.max)
        };
        let (speed, target_speed) = (speed(attacker), speed(complex));
        let [x, y, z] = path.path_start().map(|(point, _)| point).unwrap_or_default();
        let next = Ge3DPoint { x, y, z };
        let (move_x, move_y, move_z) = (next.x - position.x, next.y - position.y, next.z - position.z);
        let (to_x, to_y, to_z) = (from.x - position.x, from.y - position.y, from.z - position.z);
        let to_length = sqrt(to_y * to_y + to_x * to_x + to_z * to_z);
        let dot = move_y * to_y + move_z * to_z + move_x * to_x;
        let cosine = dot / (sqrt(move_z * move_z + move_y * move_y + move_x * move_x) * to_length);
        let qa = if speed != target_speed { speed * speed - target_speed * target_speed } else { 0.0 };
        let mut result = false;
        if let Some((first, second)) = um_quadratic(qa, cosine * target_speed * distance * 2.0, -(distance * distance))
        {
            result = true;
            if first >= 0.0 {
                *out = transform.apply_point(Ge3DPoint { x: 0.0, y: first * target_speed, z: 0.0 });
            } else if second >= 0.0 {
                *out = transform.apply_point(Ge3DPoint { x: 0.0, y: second * target_speed, z: 0.0 });
            } else {
                result = false;
            }
        }
        // `U2DPoint<long>((long)x, (long)y)`: truncation
        if !world.map().is_some_and(|m| m.tile(i64::from(out.x as i32), i64::from(out.y as i32)).is_some()) {
            result = false;
        }
        if result {
            return;
        }
    }
    *out = position;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ReachKind {
    Unavailable,
    Melee,
    Direct,
    Ballistic { radius: f32, reach: f32 },
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum ReachUse {
    Check,
    FiringPosition,
}

impl ReachKind {
    pub(super) fn read(
        w: &crate::World,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        purpose: ReachUse,
    ) -> Self {
        use super::query_views::class_value;
        let source = super::store::unit_of_in(w, unit).unwrap_or_default();
        let special = source.unit_type == Some(TYPE_ROMAN_LEGIONNAIRE)
            && class_value(w, unit, true, |u, _| u.complex_fields().mIsSpecialAttack).unwrap_or_default();
        let reach = if special {
            class_value(w, unit, false, |_, c| c.unit_class().fields.mHealRange).unwrap_or_default()
        } else {
            super::store::stats_of_in(w, source.stats).map_or(0., |s| f32::from_bits(s.range))
        };
        if purpose == ReachUse::Check
            && (reach == 0. || super::store::unit_of_in(w, target).is_none_or(|r| r.hit_points <= 0))
        {
            return Self::Unavailable;
        }
        if u32::from(source.class_flags) & EE_COMBAT_CLASS_MELEE != 0 && !special {
            return Self::Melee;
        }
        let category = crate::world::UnitView::from_world_handle(w, unit)
            .and_then(|u| u.class_in(w)?.links().mProjectileClass)
            .and_then(|id| w.class(id))
            .map(|c| c.fields.mCategory as i32);
        if !matches!(category, Some(CATEGORY_PROJECTILE | CATEGORY_BOMB)) {
            return Self::Direct;
        }
        let radius = match purpose {
            ReachUse::Check => {
                class_value(w, unit, true, |u, _| u.complex_fields().mCollisionRadius).unwrap_or_default()
            }
            ReachUse::FiringPosition => sphere(w, unit),
        };
        Self::Ballistic { radius, reach }
    }
    #[cfg(test)]
    pub(super) fn recorded(
        h: &mut impl QueryHost,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        purpose: ReachUse,
        sim_world: &mut crate::World,
    ) -> Self {
        let special = h.unit_type(unit) == TYPE_ROMAN_LEGIONNAIRE && h.special_attack(sim_world, unit);
        let reach = if special { h.heal_range(sim_world, unit) } else { h.range(unit) };
        if purpose == ReachUse::Check && (reach == 0. || h.hit_points(target) <= 0) {
            return Self::Unavailable;
        }
        if h.class_flags(unit) & EE_COMBAT_CLASS_MELEE != 0 && !special {
            return Self::Melee;
        }
        if !matches!(h.projectile_category(sim_world, unit) as i32, CATEGORY_PROJECTILE | CATEGORY_BOMB) {
            return Self::Direct;
        }
        let radius = match purpose {
            ReachUse::Check => h.collision_radius(sim_world, unit),
            ReachUse::FiringPosition => h.inner_sphere(sim_world, unit),
        };
        Self::Ballistic { radius, reach }
    }
}

pub(super) struct RangeSample {
    input: EeCombatRangeIn,
    positions: (Ge3DPoint, HitAim),
}
impl RangeSample {
    pub(super) fn read(w: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> Self {
        Self { input: range_input(w, unit, target), positions: hit_positions(w, unit, target) }
    }

    #[cfg(not(test))]
    fn resolve(mut self, h: &mut Stored<'_, impl WorldHost>, sim_world: &mut crate::World) -> EeCombatRangeIn {
        self.input.distance_squared = hit_distance_squared(h, -10000., -10000., self.positions, sim_world);
        // Only target zero can invoke a location goal. Its building
        // and sphere fields are always zero, even if the goal changed.
        self.input
    }
}

/// Classification and hit geometry are sampled together. The resolution
/// phase is free to invoke goals, pathfinding and captures after release.
pub(super) enum ReachSample {
    Unavailable,
    Contact(EeCombatReachIn, (Ge3DPoint, HitAim)),
    Direct(RangeSample),
    Ballistic { radius: f32, reach: f32, positions: (Ge3DPoint, HitAim) },
}

pub(super) enum ReachResult {
    Contact(bool),
    Direct(bool),
    Ballistic(bool),
}

impl ReachSample {
    pub(super) fn read(
        w: &crate::World,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        purpose: ReachUse,
    ) -> Self {
        match ReachKind::read(w, unit, target, purpose) {
            ReachKind::Unavailable => Self::Unavailable,
            ReachKind::Melee => {
                Self::Contact(contact_input(w, unit, target, -1., sphere(w, target)), hit_positions(w, unit, target))
            }
            ReachKind::Direct => Self::Direct(RangeSample::read(w, unit, target)),
            ReachKind::Ballistic { radius, reach } => {
                Self::Ballistic { radius, reach, positions: hit_positions(w, unit, target) }
            }
        }
    }

    #[cfg(not(test))]
    pub(super) fn resolve(
        self,
        h: &mut Stored<'_, impl WorldHost>,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        purpose: ReachUse,
        sim_world: &mut crate::World,
    ) -> ReachResult {
        match self {
            Self::Unavailable => ReachResult::Direct(false),
            Self::Contact(mut input, positions) => {
                // Melee always measures to the unit, never a reentrant drop goal.
                input.distance_squared = hit_distance_squared(h, -10000., -10000., positions, sim_world);
                ReachResult::Contact(finish_contact(h, input))
            }
            Self::Direct(sample) => {
                let input = sample.resolve(h, sim_world);
                ReachResult::Direct(finish_range(h, unit, target, input, sim_world))
            }
            Self::Ballistic { radius, reach, positions } => {
                let distance = hit_distance_squared(h, -10000., -10000., positions, sim_world);
                let second_radius = if purpose == ReachUse::FiringPosition
                    && matches!(positions.1, HitAim::Ranged(DropPlan::Goal(_)))
                {
                    h.read_records(|w| sphere(w, unit), sim_world)
                } else {
                    radius
                };
                ReachResult::Ballistic(distance <= (radius + reach) * (second_radius + reach))
            }
        }
    }
}

/// Sample the origin and half-range with the two placement rings. The
/// reachability query before this point may have changed the class.
pub(crate) fn firing_ring_in(
    w: &crate::World,
    attacker: Option<UnitHandle>,
    target: Option<UnitHandle>,
) -> ([f32; 3], i32) {
    let reach = super::store::unit_of_in(w, attacker)
        .and_then(|r| super::store::stats_of_in(w, r.stats))
        .map_or(0, |s| f32::from_bits(s.range) as i32);
    let size = super::query_views::class_value(w, target, false, |_, c| c.tile_size() as i32).unwrap_or_default();
    let origin = physical_position(w, attacker);
    ([origin.x, origin.y, origin.z], reach.wrapping_sub(size).max(0) / 2)
}

fn physical_position(w: &crate::World, unit: Option<UnitHandle>) -> Ge3DPoint {
    w.units()
        .get_by_handle(unit)
        .map_or_else(|| Ge3DPoint::new(0., 0., 0.), |u| translation(&u.physical_model.location))
}

/// Only ring and wall searches produce an immediate point. Otherwise
/// resolve the live model or tile alongside the destination update after
/// all callbacks. The tile fallback preserves the caller's height.
pub(super) enum FiringPoint {
    Ready,
    Model(Option<UnitHandle>),
    Tile(Option<UnitHandle>),
}

impl FiringPoint {
    pub(super) fn resolve(self, w: &crate::World, mut point: [u32; 3]) -> [u32; 3] {
        match self {
            Self::Ready => point,
            Self::Model(unit) => {
                let at = physical_position(w, unit);
                [at.x, at.y, at.z].map(f32::to_bits)
            }
            Self::Tile(target) => {
                let (x, y) = super::store::unit_of_in(w, target).map(|r| (r.tile_x, r.tile_y)).unwrap_or_default();
                point[0] = (x as f32 + 0.5).to_bits();
                point[1] = (y as f32 + 0.5).to_bits();
                point
            }
        }
    }
}

/// `EEGetFiringPosition(attacker, target, out)`: where the attacker stands to fire: where it is when it already
/// reaches (contact for melee, the ballistic reach for a projectile or bomb launcher, else the range to hit), a melee
/// unit's wall spot (else it looks for a new target near the old one), else a tile of the ring at half its range
/// around the target, else the target's position (an unplaced target's tile centre). `out` is the caller's point:
/// the paths that set only part of it (the tile centre, a failed wall spot) leave the rest as it was.
pub(super) fn firing_position<H: WorldHost>(
    #[cfg(not(test))] h: &mut Stored<'_, H>,
    #[cfg(test)] h: &mut H,
    attacker: Option<UnitHandle>,
    target: Option<UnitHandle>,
    #[cfg(not(test))] (target_unit, sample): (Option<UnitHandle>, ReachSample),
    out: &mut Ge3DPoint,
    sim_world: &mut crate::World,
) -> FiringPoint {
    #[cfg(not(test))]
    use super::query_views::QueryReads;
    #[cfg(not(test))]
    let result = sample.resolve(h, attacker, target, ReachUse::FiringPosition, sim_world);
    #[cfg(test)]
    let target_unit = h.complex_unit(target, sim_world);
    #[cfg(test)]
    let result = match ReachKind::recorded(h, attacker, target, ReachUse::FiringPosition, sim_world) {
        ReachKind::Melee => ReachResult::Contact(in_contact_range(h, attacker, target, -1., sim_world)),
        ReachKind::Ballistic { radius, reach } => ReachResult::Ballistic(
            hit_distance(h, target, sim_world) <= (radius + reach) * (h.inner_sphere(sim_world, attacker) + reach),
        ),
        _ => ReachResult::Direct(in_range_to_hit(h, attacker, target, sim_world)),
    };
    match result {
        ReachResult::Contact(false) => {
            if !h.wall_spot(attacker, target, out, sim_world) {
                h.retarget_nearby(attacker, target_unit, sim_world);
            }
            return FiringPoint::Ready;
        }
        ReachResult::Direct(false) | ReachResult::Ballistic(false) => {}
        ReachResult::Ballistic(true) if !h.ballistic_hit(sim_world, target) => {}
        _ => {
            #[cfg(not(test))]
            return FiringPoint::Model(attacker);
            #[cfg(test)]
            {
                *out = translation(&h.location(attacker));
                return FiringPoint::Ready;
            }
        }
    }
    #[cfg(not(test))]
    if !super::cg_world::firing_ring(h.action_session(), attacker, target, out, sim_world) {
        return if target_unit.is_none() { FiringPoint::Tile(target) } else { FiringPoint::Model(target_unit) };
    }
    #[cfg(test)]
    {
        let range = (h.range(attacker) as i32).wrapping_sub(h.tile_size(sim_world, target)).max(0) / 2;
        if h.firing_ring(attacker, target, range, out) {
            return FiringPoint::Ready;
        }
        if target_unit.is_some() {
            *out = h.position(target_unit, sim_world);
        } else {
            out.x = h.tile_x(target) as f32 + 0.5;
            out.y = h.tile_y(target) as f32 + 0.5;
        }
    }
    FiringPoint::Ready
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sight {
    Visible(bool),
    Footprint(PlayerHandle),
}

/// Resolve the viewer, cloak diplomacy and single-tile visibility together.
/// Only a large unit or gate needs the separately recorded footprint call.
pub(super) fn sight_in(
    world: &crate::World,
    unit: Option<UnitHandle>,
    viewer: Option<Option<PlayerHandle>>,
    explored: bool,
) -> Sight {
    use super::store::{player_of_in, unit_of_in, EE_COMBAT_STORED_COMPLEX_SELF};
    let tracked = || {
        world.map()?;
        let viewer = match viewer {
            Some(player) => player?,
            None => crate::world::WorldView::from_world(world)?.current_player()?.key(),
        };
        world.player(world.player_id_of_addr(viewer)?)?.rts.mSaveVisMap.then_some(viewer)
    };
    let Some(player) = tracked() else { return Sight::Visible(true) };
    let record = unit_of_in(world, unit).unwrap_or_default();
    if record.complex == EE_COMBAT_STORED_COMPLEX_SELF
        && record.cloakable != 0
        && record.cloaked != 0
        && record.player != Some(player)
    {
        let id = player_of_in(world, record.player).map_or(0, |p| p.id) as usize;
        if player_of_in(world, Some(player)).is_some_and(|p| p.enemies.get(id).is_some_and(|&v| v != 0)) {
            return Sight::Visible(false);
        }
    }
    let large = crate::world::UnitView::from_world_handle(world, unit)
        .filter(|u| u.is_unit())
        .and_then(|u| u.class_in(world))
        .is_some_and(|c| c.tile_size() > 1);
    if large || record.category == CATEGORY_GATE {
        return Sight::Footprint(player);
    }
    Sight::Visible(crate::units::tile_sight::sees_tile_in(
        world,
        player.raw_u64(),
        [record.tile_x, record.tile_y],
        explored,
    ))
}

pub(super) fn footprint_seen(
    world: &crate::World,
    player: PlayerHandle,
    tiles: impl IntoIterator<Item = [i32; 2]>,
    explored: bool,
) -> bool {
    tiles.into_iter().any(|at| crate::units::tile_sight::sees_tile_in(world, player.raw_u64(), at, explored))
}

/// Include the footprint capture in the same read as the single-tile test.
pub(crate) fn seen_by_in(
    world: &crate::World,
    unit: Option<UnitHandle>,
    player: Option<Option<PlayerHandle>>,
    explored: bool,
) -> bool {
    sight_in(world, unit, player, explored).resolve(world, unit, explored)
}

/// Scenario admission is a query, before the actual visibility test.
#[cfg(not(test))]
pub(crate) fn preview_visibility(world: &crate::World, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> bool {
    sight_in(world, unit, Some(player), false).resolve_in(
        world,
        unit,
        false,
        crate::astar::area_ops::GeometryCapture::Suppressed,
    )
}

impl Sight {
    pub(super) fn resolve(self, world: &crate::World, unit: Option<UnitHandle>, explored: bool) -> bool {
        self.resolve_in(world, unit, explored, crate::astar::area_ops::GeometryCapture::TopLevel)
    }

    fn resolve_in(
        self,
        world: &crate::World,
        unit: Option<UnitHandle>,
        explored: bool,
        capture: crate::astar::area_ops::GeometryCapture,
    ) -> bool {
        use crate::astar::area_ops::GeometryCapture;
        match self {
            Sight::Visible(seen) => seen,
            Sight::Footprint(viewer) => {
                let tiles = match capture {
                    GeometryCapture::TopLevel => {
                        crate::units::uu_direct::footprint_in(world, UnitHandle::opt_u64(unit))
                    }
                    GeometryCapture::Suppressed => {
                        crate::units::uu_direct::footprint_unrecorded(world, UnitHandle::opt_u64(unit))
                    }
                };
                footprint_seen(world, viewer, tiles, explored)
            }
        }
    }
}

/// `EEIsSeenBy(unit, player, explored)` over `host`.
pub fn host_is_seen_by(
    unit: Option<UnitHandle>,
    player: Option<Option<PlayerHandle>>,
    explored: bool,
    host: &crate::combat::world::EeCombatWorldHost,
    sim_world: &crate::World,
) -> bool {
    let mut world = *host;
    let h = &mut Stored::new(&mut world);
    h.read_records(|w| seen_by_in(w, unit, player, explored), sim_world)
}

// ---- the drop location and the hit distance (R5b.2, fifteenth round)

const TAG_DROP: u32 = u32::from_le_bytes(*b"CBDP");
const TAG_HIT_DISTANCE: u32 = u32::from_le_bytes(*b"CBHD");
/// `kGoalAttackUnit`
const GOAL_ATTACK_UNIT: u32 = 2;

/// CBDP's output: the point, then the target's id (-1: none).
struct DropRecord {
    x: f32,
    y: f32,
    z: f32,
    target: i32,
}

impl crate::combat::captured::CaptureBytes for DropRecord {
    fn write_capture_bytes(&self, out: &mut Vec<u8>) {
        self.x.write_capture_bytes(out);
        self.y.write_capture_bytes(out);
        self.z.write_capture_bytes(out);
        self.target.write_capture_bytes(out);
    }
}

/// Collect model or terrain data before the drop calculation and its capture.
pub(super) fn drop_input_in(
    world: &crate::World,
    target: Option<UnitHandle>,
    complex: Option<UnitHandle>,
    offset: Option<[f32; 3]>,
) -> EeCombatDropIn {
    use super::store::{stats_of_in, unit_of_in};
    use crate::world::view::UnitView;
    let record = unit_of_in(world, target).unwrap_or_default();
    if let Some(offset) = offset {
        let model = UnitView::from_world_handle(world, complex);
        let built = if target == complex { record.built } else { unit_of_in(world, complex).map_or(0, |r| r.built) };
        EeCombatDropIn {
            kind: DROP_KIND_MODEL,
            offset,
            scale: model.as_ref().map_or(0., |u| u.model_scale_in(world)),
            built: i32::from(built != 0),
            hit_points: record.hit_points,
            max_hit_points: stats_of_in(world, record.stats).map_or(0, |stats| stats.max_hit_points),
            transformation: model.map_or([[0.; 4]; 4], |u| u.transform_in(world)),
            ..Default::default()
        }
    } else if let Some(tile) = UnitView::from_world_handle(world, target).and_then(|u| u.tile_in(world)) {
        EeCombatDropIn {
            kind: DROP_KIND_TILE,
            tile_x: record.tile_x,
            tile_y: record.tile_y,
            tile_height: tile.height(),
            ..Default::default()
        }
    } else {
        EeCombatDropIn { kind: DROP_KIND_NONE, ..Default::default() }
    }
}

/// A location goal can reenter the world. An attack target, its model,
/// and its capture ID instead belong to the same borrowed prediction.
#[derive(Clone, Copy)]
pub(crate) enum DropPlan {
    Goal(Option<crate::ids::GoalId>),
    Target { target: Option<UnitHandle>, id: i32, input: EeCombatDropIn },
}

enum DropRequest {
    Target(Option<UnitHandle>),
    StoredMissile,
}

impl DropPlan {
    fn read(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> Self {
        let target = if target.is_some() {
            target
        } else {
            let source = crate::world::UnitView::from_world_handle(world, unit).filter(|u| u.is_complex());
            let goal = source.as_ref().and_then(|u| u.active_goal_id());
            let kind = source
                .and_then(|u| {
                    u.class_in(world)?;
                    u.active_goal_in(world)
                })
                .map(|g| u32::from(g.0));
            if kind != Some(GOAL_ATTACK_UNIT) {
                return Self::Goal(goal);
            }
            super::goal_objects::GoalRecord::in_world(world, goal).attack().target
        };
        let (id, input) = Self::target_input(world, target);
        Self::Target { target, id, input }
    }

    /// A carrier with no cargo must neither evaluate its active goal nor
    /// emit a drop record. Resolve the goal and capture after the guard's
    /// arena borrow has ended, before unloading the first passenger.
    pub(crate) fn stored_missile(
        h: &mut Stored<'_, impl WorldHost>,
        carrier: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<(Option<UnitHandle>, [f32; 3])> {
        let (plan, _) = Self::predict(h, carrier, DropRequest::StoredMissile, |_| (), sim_world)?;
        let (target, at) = plan.resolve(h, sim_world);
        Some((target, [at.x, at.y, at.z]))
    }

    fn target_input(world: &crate::World, target: Option<UnitHandle>) -> (i32, EeCombatDropIn) {
        use super::store::{unit_of_in, EE_COMBAT_STORED_COMPLEX_SELF};
        let row = unit_of_in(world, target).unwrap_or_default();
        // Stored combat links identify the current model whenever a complex
        // link is present, including units that are parts of another unit.
        let complex = target.filter(|_| row.complex == EE_COMBAT_STORED_COMPLEX_SELF);
        #[cfg(not(test))]
        let offset = if complex.is_none() {
            None
        } else {
            let model = crate::units::host_fwd::UnitModel::linked(world, world.units().get_by_handle(target));
            model.graphics.shared_default(model.handle)
        };
        #[cfg(test)]
        let offset = None;
        let input = drop_input_in(world, target, complex, offset);
        (row.id as i32, input)
    }

    /// An explicit target and a unit attack goal are pure predictions. A
    /// location goal can run gameplay, so defer reading the shooter's state.
    fn predict<R>(
        h: &mut Stored<'_, impl WorldHost>,
        unit: Option<UnitHandle>,
        request: DropRequest,
        source: impl FnOnce(&crate::World) -> R,
        sim_world: &crate::World,
    ) -> Option<(Self, Option<R>)> {
        h.read_records(
            |w| {
                let target = match request {
                    DropRequest::Target(target) => target,
                    DropRequest::StoredMissile => {
                        if w.units().get_by_handle(unit)?.complex.mCargo.is_empty() {
                            return None;
                        }
                        None
                    }
                };
                let plan = Self::read(w, unit, target);
                let sample = match plan {
                    Self::Target { .. } => Some(source(w)),
                    Self::Goal(_) => None,
                };
                Some((plan, sample))
            },
            sim_world,
        )
    }

    pub(crate) fn aim<R>(
        h: &mut Stored<'_, impl WorldHost>,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        source: impl Fn(&crate::World) -> R,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, [f32; 3], R) {
        let (plan, sample) = Self::predict(h, unit, DropRequest::Target(target), &source, sim_world)
            .expect("only an empty carrier skips prediction");
        let (victim, point) = plan.resolve(h, sim_world);
        let sample = sample.unwrap_or_else(|| h.read_records(source, sim_world));
        (victim, [point.x, point.y, point.z], sample)
    }

    fn target_point(
        target: Option<UnitHandle>,
        id: i32,
        input: &EeCombatDropIn,
    ) -> (Option<UnitHandle>, i32, Ge3DPoint) {
        if input.kind == DROP_KIND_NONE {
            return (None, -1, Ge3DPoint::default());
        }
        let p = drop_point(input);
        (target, if target.is_none() { -1 } else { id }, Ge3DPoint::new(p.x, p.y, p.z))
    }

    /// A spell with an explicit live victim cannot follow a location goal.
    /// Keep prediction and CBDP in the borrow that admitted the caster.
    pub(crate) fn explicit_in(world: &crate::World, target: UnitHandle) -> (Option<UnitHandle>, Ge3DPoint) {
        let target = Some(target);
        let (id, input) = Self::target_input(world, target);
        let (victim, id, point) = Self::target_point(target, id, &input);
        super::captured::FormulaTrace::for_session(&world.shared).record(
            b"CBDP",
            &input,
            &DropRecord { x: point.x, y: point.y, z: point.z, target: id },
        );
        (victim, point)
    }

    fn resolve(self, h: &mut impl WorldHost, sim_world: &mut crate::World) -> (Option<UnitHandle>, Ge3DPoint) {
        let (target, id, input, location) = match self {
            Self::Goal(goal) => (
                None,
                -1,
                EeCombatDropIn { kind: DROP_KIND_GOAL, ..Default::default() },
                h.goal_location(goal, sim_world),
            ),
            Self::Target { target, id, input } => {
                let (victim, id, location) = Self::target_point(target, id, &input);
                (victim, id, input, location)
            }
        };
        capture(h, TAG_DROP, &input, &DropRecord { x: location.x, y: location.y, z: location.z, target: id });
        (target, location)
    }
}

fn hit_position(w: &crate::World, target: Option<UnitHandle>) -> Ge3DPoint {
    let [x, y, z] = crate::world::UnitView::from_world_handle(w, target)
        .map(|u| {
            if u.is_complex() {
                return u.location_in(w);
            }
            let (x, y) = u.tile_xy();
            crate::units::unit_geom::tile_position(x, y, u.tile_in(w).map_or(0., |t| t.height()))
        })
        .unwrap_or_default();
    Ge3DPoint { x, y, z }
}

#[derive(Clone, Copy)]
pub(super) enum HitAim {
    Melee(Ge3DPoint),
    Ranged(DropPlan),
}

fn hit_positions(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> (Ge3DPoint, HitAim) {
    let [x, y, z] =
        crate::world::UnitView::from_world_handle(world, unit).map(|u| u.location_in(world)).unwrap_or_default();
    let melee =
        super::store::unit_of_in(world, unit).is_some_and(|r| u32::from(r.class_flags) & EE_COMBAT_CLASS_MELEE != 0);
    let aim = if melee {
        HitAim::Melee(hit_position(world, target))
    } else {
        HitAim::Ranged(DropPlan::read(world, unit, target))
    };
    (Ge3DPoint { x, y, z }, aim)
}

/// Drop resolution can call into goals and must record CBDP before CBHD.
fn hit_distance_squared(
    h: &mut impl WorldHost,
    x: f32,
    y: f32,
    (from, aim): (Ge3DPoint, HitAim),
    sim_world: &mut crate::World,
) -> f32 {
    let to = match aim {
        HitAim::Melee(to) => to,
        HitAim::Ranged(plan) => plan.resolve(h, sim_world).1,
    };
    let input = EeCombatHitDistanceIn { from: [from.x, from.y, from.z], to: [to.x, to.y, to.z], x, y };
    let distance = screen_hit_distance(&input);
    capture(h, TAG_HIT_DISTANCE, &input, &distance);
    distance
}

/// `EEFindDropLocation` of `unit` on `target` (0: its goal's) over `host`: the target out, the point in `point`.
pub fn host_find_drop_location(
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    host: &crate::combat::world::EeCombatWorldHost,
    point: &mut [f32; 3],
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let mut world = *host;
    let h = &mut Stored::new(&mut world);
    let (plan, _) = DropPlan::predict(h, unit, DropRequest::Target(target), |_| (), sim_world)
        .expect("only an empty carrier skips prediction");
    let (target, location) = plan.resolve(h, sim_world);
    *point = [location.x, location.y, location.z];
    target
}

/// `EEGetHitDistanceSquared(unit, target, x, y)` over `host`.
pub fn host_hit_distance_squared(
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    x: f32,
    y: f32,
    host: &crate::combat::world::EeCombatWorldHost,
    sim_world: &mut crate::World,
) -> f32 {
    let mut world = *host;
    let h = &mut Stored::new(&mut world);
    let positions = h.read_records(|w| hit_positions(w, unit, target), sim_world);
    hit_distance_squared(h, x, y, positions, sim_world)
}

/// Class and attacker facts resolved from a single world snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatTargetableIn {
    /// an attacker is given; its class's `mAmmoType`, `IsLandBuilding()`, its player's `mComputerPlayer != NULL`
    pub attacker: i32,
    pub ammo_type: i32,
    pub land_building: i32,
    pub computer: i32,
    /// the class's `mCategory`, `mUnitType`, `mFamily`, `CanBeAttacked()`
    pub category: i32,
    pub unit_type: u32,
    pub anti_air_damage: f32,
    pub can_be_attacked: i32,
}

/// `EEUUGetIsUnitClassTargetable(attacker, class)` of a class: anti-air ammunition only what it can damage, any other
/// no shot; never the storms, waypoints, tank obstacles, volcanoes, flares.
pub fn targetable(i: &EeCombatTargetableIn) -> bool {
    if i.attacker != 0 && i.ammo_type == AMMO_ANTI_AIR {
        if i.can_be_attacked == 0 || i.anti_air_damage <= 0.0 {
            return false;
        }
    } else if matches!(i.category, CATEGORY_PROJECTILE | CATEGORY_BOMB | CATEGORY_MISSILE | CATEGORY_TORPEDO) {
        return false;
    }
    let t = i.unit_type;
    if t == TYPE_HURRICANE || t == TYPE_WAYPOINT || t == TYPE_TANK_OBSTACLE || t == TYPE_VOLCANO {
        return false;
    }
    !(t > TYPE_X11_PROPHET && (t <= TYPE_FLARE2 || t == TYPE_ANTI_MATTER_STORM))
}

/// `EECanTargetClass(unit, class)`: targetable, and the balloons only by buildings or computer players.
pub fn can_target_class(i: &EeCombatTargetableIn) -> bool {
    let result = targetable(i);
    if !result || i.attacker == 0 || (i.unit_type != TYPE_BALLOON_OBSERVATION && i.unit_type != TYPE_BALLOON_HOT_AIR) {
        return result;
    }
    i.land_building != 0 || i.computer != 0
}

#[cfg(test)]
#[path = "leaves_tests.rs"]
mod tests;
