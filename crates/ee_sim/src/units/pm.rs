//! The physics models whole in Rust (the physics models' lane, round 1; were `EEPhysicsModel` 0x5543b7..0x556df8 and
//! the twelve `EEPM*` subclasses, Physics Thread/EEPM*.cpp 0x556df8..0x56066d).
//!
//! The models are stateless (the original's `gPhysicsModels[12]`, one per kind; `EEUnitClass::mPhysicsModel` names
//! one): every value they read or write is the unit's. So the move is the classes' virtual dispatch and their bodies:
//! `Step` (by the unit's physics action, then `AfterStep`), every `Step0`..`Step5`, `Move`, `Collide`, `Push`,
//! `PushMoving`, `ClipStep`, the bobs, the turns, the speed and pitch modes and the displayed pitch and roll, each
//! kind's override chosen as its vtable chose it ([`Kind`]). Aircraft death rolls use the same arithmetic with a
//! motion sample borrowed during the class update.
//!
//! The unit's plain members are its records (`EeUnitsRtsUnitFields`, `EeUnitsUnitFields`,
//! `EeUnitsComplexUnitFields`, the C++ object's bases): read and written in place through [`EeUnitsPmUnit`]'s
//! pointers, one field at a time, never as a reference held across a host call. Everything else (the location's
//! transformation, the angular velocity and orientation, the path, the goals, the map, the tiles' units, the effects,
//! the class's virtuals) is a [`PmHost`] call, made where the C++ made it. The transformation arithmetic is ee_ge's
//! (the C++'s `Apply`, `SetOrientationYPR`, `Revolve`, the `UM*` tables forward there).
//!
//! Determinism (RUST_PLAN 2.1): the C++'s `f32` statements in their order and association; the random draws
//! (`EEPMBuilding::Step2`'s two) in order; the USST notes of the arithmetic leaves (physics.rs, motion.rs) with the
//! same words, so the capture's digests stay equal.
//!
//! Projectile and missile steps start in the borrowed unit dispatch (pm_flight.rs: ee_combat's
//! flight arithmetic and the combat lane's captures CBPJ, CBPS, CBMA, CBMH); the carrier planes' deck walk reads the
//! carrier model's tag points through the host.

// the C++'s statements as written: its negated tests (NaN goes their way), its compound assignments, its constants
#![allow(
    clippy::neg_cmp_op_on_partial_ord,
    clippy::assign_op_pattern,
    clippy::manual_clamp,
    clippy::approx_constant,
    clippy::too_many_arguments,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::needless_late_init,
    clippy::nonminimal_bool,
    // `c_long` is `i32` on Windows and `i64` on Linux: a cast is needed on one of them
    clippy::unnecessary_cast
)]

use crate::ids::{TileHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPlane, Ge3DPoint, GeOrientation, GeTransformation, GeVector};
use ee_base::math::um::{floor, um_arccos, um_arctan2};
use std::ops::ControlFlow::{Break, Continue};

pub(crate) use crate::units::physics::MotionMode;
use crate::units::physics::{self, EeUnitsPitchIn, EeUnitsSpeedIn, EeUnitsTurnIn};
use crate::units::rec::UnitRef;
use crate::units::unit_fields::EeUnitsComplexUnitFields;

/// A physics model's kind (its `gPhysicsModels[]` index).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Kind {
    Land,
    Airplane,
    Helicopter,
    Hovercraft,
    Naval,
    SubmergedNaval,
    Projectile,
    Missile,
    Building,
    SeaAnimal,
    AirAnimal,
    Spaceship,
}

impl Kind {
    pub fn from_index(index: i32) -> Option<Kind> {
        MODELS.get(index as usize).copied()
    }

    /// The submarine's bodies (`EEPMSeaAnimal` derives from `EEPMSubmergedNaval`).
    pub(crate) fn is_submerged(self) -> bool {
        matches!(self, Kind::SubmergedNaval | Kind::SeaAnimal)
    }
}

/// A complex unit handle.
#[derive(Clone, Copy, Debug)]
pub struct EeUnitsPmUnit {
    /// the unit's handle
    pub obj: UnitHandle,
}

/// Clock, collision settings and movement constants for one simulation step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPmTick {
    /// `tick_seconds`, `ticks_per_game_second`, `GetTickTime()` (the tick in game ms, a float)
    pub tick_seconds: f32,
    pub ticks_per_second: f32,
    pub tick_time: f32,
    /// `game_time`
    pub game_time: i32,
    /// Session collision interval and flags.
    pub collision_period: u32,
    pub detection_flags: u32,
    /// `gPhysicsModelsF` (world table entry 79: the trample's minimum squared distance), `kHeightEpsilon`
    pub trample_min: f32,
    pub height_epsilon: f32,
}

/// The route's command and yaw precede any carrier move. Its pose and
/// scale belong to the aircraft that survives the tile and dock callbacks.
#[derive(Clone, Copy, Default)]
pub struct AircraftStart {
    pub command: u32,
    pub yaw_rate: f32,
    pub pose: GeTransformation,
}

impl AircraftStart {
    pub(super) fn from_route(route: &AirRoute) -> Self {
        Self { command: route.command, yaw_rate: route.yaw_rate, ..Self::default() }
    }
}

/// One aircraft and the home base linked at the time of a docking or speed decision.
#[derive(Default)]
pub struct AirRoute {
    pub carrier: Option<UnitHandle>,
    pub carrier_pose: GeTransformation,
    pub carrier_speed: f32,
    pub yaw_rate: f32,
    pub location: GeTransformation,
    pub traffic: i32,
    pub command: u32,
    pub clearance: bool,
    pub waypoints: i32,
    pub next: Ge3DPoint,
    pub max_velocity: f32,
}

impl AirRoute {
    pub(super) fn read(target: super::unit_queries::Target<'_>) -> Self {
        let Some(u) = target.unit() else { return Self::default() };
        let world = target.world;
        let class = u.unit.unit_class.and_then(|id| world.class(id));
        let carrier = u.complex.home_base.and_then(|home| world.units().get(home));
        let view = target.view();
        let path = u.waypoints.as_deref();
        Self {
            carrier: carrier.and_then(crate::world::Unit::key),
            carrier_pose: carrier.map_or_else(GeTransformation::default, |c| c.physical_model.location),
            carrier_speed: carrier.map_or(0., |c| c.complex.velocity),
            yaw_rate: u.complex.angular_velocity.yaw,
            location: u.physical_model.location,
            traffic: class.map_or(0, |c| c.fields.air_traffic_type),
            command: view.as_ref().map_or(0, |u| u.command_type()),
            clearance: u.complex.is_clearance_granted,
            waypoints: path.map_or(0, |p| p.len() as i32),
            next: path.and_then(|p| p.front()).map_or_else(Ge3DPoint::default, |wp| {
                let [x, y, z] = wp.location;
                Ge3DPoint { x, y, z }
            }),
            max_velocity: view.and_then(|u| u.stats()).map_or(0., |s| s.upgrade().fields.max_velocity),
        }
    }
}

/// A unit class's values the models read (`EEUnitClass`'s getters and members; the three effects: set or not).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPmClass {
    pub category: EEUnitCategory,
    pub unit_type: u32,
    pub tile_size: i32,
    pub pitches_with_terrain: u8,
    pub rolls_with_terrain: u8,
    pub fires_broadside: u8,
    pub is_melee: u8,
    pub has_splash_effect: u8,
    pub has_death_effect: u8,
    pub has_shell_hole_effect: u8,
    /// `GetCruiseAltitude()`, `slope_speed_penalty`, `GetBobPitch()`, `GetBobHeight()`, `GetScale()`, `max_velocity`
    /// (`GetMaxVelocity()`), `max_roll`, `inner_collision_sphere`, `GetFacingOffset()`, `GetAngularAcceleration()`,
    /// `GetMaxAngularVelocity()`
    pub cruise_altitude: f32,
    pub slope_penalty: f32,
    pub bob_pitch: f32,
    pub bob_height: f32,
    pub scale: f32,
    pub max_velocity: f32,
    pub max_roll: f32,
    pub inner_collision_sphere: f32,
    pub facing_offset: f32,
    pub angular_acceleration: f32,
    pub max_angular_velocity: f32,
}

/// A unit's statistics (`stats`: `EEUnitClassUpgrade`'s getters).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPmStats {
    pub max_velocity: f32,
    pub acceleration: f32,
    pub angular_acceleration: f32,
    pub max_angular_velocity: f32,
    pub scale: f32,
}

/// A tile's values (`RTSTile`'s; zeros for no tile).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPmTile {
    pub terrain_type: i32,
    pub height: f32,
}

/// Falling planes keep the unit's tile when sinking or moving off-map.
/// Helicopters use the tile under their starting pose instead.
pub struct AircraftFall {
    pub plane: Option<UnitHandle>,
    pub from: Ge3DPoint,
    pub moved: bool,
}

impl AircraftFall {
    pub(super) fn resolve(
        &self,
        at: &mut Ge3DPoint,
        mut tile: impl FnMut(i32, i32) -> Option<TileHandle>,
        unit_tile: impl FnOnce(UnitHandle) -> Option<TileHandle>,
    ) -> Option<TileHandle> {
        if self.moved {
            let dest = tile(floor(at.x), floor(at.y));
            if dest.is_some() {
                return dest;
            }
            at.x = self.from.x;
            at.y = self.from.y;
        }
        match self.plane {
            Some(obj) => unit_tile(obj),
            None => tile(floor(self.from.x), floor(self.from.y)),
        }
    }
}

/// The landing model decides when the aircraft crosses sea level. The
/// surface and velocity must then be resolved together on the live map.
#[derive(Clone, Copy, Debug, Default)]
pub struct AircraftContact {
    pub tile: Option<TileHandle>,
    pub at: Ge3DPoint,
    pub plane: bool,
    pub splash: bool,
    pub death: bool,
    pub decal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SurfaceHit {
    Clear,
    Splash,
    Stop { death: bool, decal: bool },
}

impl AircraftContact {
    pub(super) fn resolve(self, tile: EeUnitsPmTile) -> SurfaceHit {
        if self.splash && tile.height < 0. {
            return SurfaceHit::Splash;
        }
        if self.at.z < tile.height && (!self.plane || tile.terrain_type != TERRAIN_SPACE) {
            return SurfaceHit::Stop { death: tile.height >= 0. && self.death, decal: tile.height >= 0. && self.decal };
        }
        SurfaceHit::Clear
    }
}

/// A clipping attempt reads the position, terrain permissions and map
/// edge together. Each retry uses the updated coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepTile {
    #[default]
    Missing,
    Current,
    Blocked,
    Open(i8),
}

impl StepTile {
    pub(super) fn read(world: &crate::World, map: &crate::world::Map, obj: UnitHandle, [x, y]: [i32; 2]) -> Self {
        let Some(tile) = map.tile(i64::from(x), i64::from(y)) else { return Self::Missing };
        let Some(unit) = world.units().get_by_handle(obj) else { return Self::Blocked };
        if unit.rts.tile.and_then(|pos| map.tile_at_pos(pos)).is_some_and(|old| old.key() == tile.key()) {
            return Self::Current;
        }
        let Some(class) = unit.unit.unit_class.and_then(|id| world.class(id)) else { return Self::Blocked };
        let stats = world.upgrade(unit.unit.stats);
        if !crate::units::cls_answers::can_move_on_terrain(&class.fields, stats.map(|s| &s.fields), tile.terrain_type())
            || crate::units::rec::MapSource::Order
                .select(world)
                .is_some_and(|selected| crate::terrain::ground::is_edge_tile(&selected.rts, x, y))
        {
            return Self::Blocked;
        }
        Self::Open(tile.ai_value())
    }
}

/// Land units use their cruise altitude while swimming. Descending aircraft
/// always test against the mesh itself.
pub enum GroundSurface {
    Land { unit: UnitHandle, cruise_altitude: f32 },
    Mesh,
}

/// A motion decision uses one generation of the pose and waypoint list.
#[derive(Clone, Copy)]
pub struct RouteLeg {
    pub location: GeTransformation,
    pub target: Ge3DPoint,
    pub count: i32,
    pub remaining: f32,
}

impl RouteLeg {
    pub(super) fn read(unit: &crate::world::Unit) -> Option<Self> {
        let path = unit.waypoints.as_deref()?;
        let ([x, y, z], remaining) = path.path_start()?;
        Some(Self {
            location: unit.physical_model.location,
            target: Ge3DPoint::new(x, y, z),
            count: path.len() as i32,
            remaining,
        })
    }
}

/// A carrier's animated deck and the start of the taxi path in world space.
pub struct CarrierDeck {
    pub deck: Ge3DPoint,
    pub start: Option<Ge3DPoint>,
}

/// Braking needs the linked model to decide between turning and spinning down.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TurnSource {
    Direction { facing: bool },
    Braking,
}
impl TurnSource {
    pub(super) fn facing(self) -> bool {
        !matches!(self, Self::Direction { facing: false })
    }
}

#[derive(Default)]
pub struct TurnSample {
    pub input: EeUnitsTurnIn,
    pub location: GeTransformation,
    pub has_parts: bool,
}

/// Steady turns use individual statistics, even in a group moving together.
#[derive(Clone, Copy, Debug, Default)]
pub struct SteadyTurnInputs {
    pub accel: f32,
    pub max: f32,
    pub rate: f32,
    pub order: u32,
    pub command: u32,
    pub location: GeTransformation,
}

/// Values used to decide how two contacting units push one another.
/// Sample each contact independently, after gate and citizen callbacks.
#[derive(Clone, Copy, Debug, Default)]
pub struct CollisionMotion {
    pub location: GeTransformation,
    pub radius: f32,
    pub velocity: f32,
    pub state: u16,
    pub immune_until: u32,
    pub max_velocity: f32,
    pub melee: bool,
    pub goal_kind: Option<EEUnitGoalKind>,
}

/// Turning follows the complex unit's position or the plain target's tile centre.
#[derive(Clone, Copy, Debug, Default)]
pub struct AttackTarget {
    pub unit: Option<UnitHandle>,
    pub point: Ge3DPoint,
    pub complex: bool,
    pub planet: bool,
}

impl AttackTarget {
    pub(super) fn read(world: &crate::World, unit: Option<UnitHandle>) -> Self {
        if let Some((_, body)) = crate::world::unit::UnitKey::ComplexOf(unit).resolve(world) {
            let t = &body.physical_model.location;
            let planet = body
                .unit
                .unit_class
                .and_then(|id| world.class(id))
                .is_some_and(|c| c.fields.category == EEUnitCategory::kUnitCategoryPlanetSpaceship);
            return Self { unit, point: Ge3DPoint::new(t.x(), t.y(), 0.), complex: true, planet };
        }
        let (x, y) = super::rec::unit_in(world, unit).map_or((0, 0), |u| (u.rts.tile_x, u.rts.tile_y));
        Self { unit, point: Ge3DPoint::new(x as f32 + 0.5, y as f32 + 0.5, 0.), ..Default::default() }
    }
}

/// A location callback is needed only for turns without a direct target
/// and for melee pushes against another attacker.
#[derive(Clone, Copy)]
pub enum MotionAim {
    Inspect,
    Turn { with_tile: bool, calamity: bool },
    Melee,
    AfterClear,
}

/// One goal generation supplies both the kind and its linked target.
/// Location handlers that can reenter still run after the read.
#[derive(Clone, Copy, Default)]
pub struct MotionGoal {
    pub kind: Option<EEUnitGoalKind>,
    pub attack: AttackTarget,
    pub heal: Option<Ge3DPoint>,
    pub facing: Option<(f32, f32)>,
    pub work_target: Option<UnitHandle>,
    pub location: Ge3DPoint,
    pub wood: bool,
}

impl MotionGoal {
    pub(super) fn location_action(&self, aim: MotionAim) -> Option<super::rust_goal::GoalAction> {
        use super::rust_goal::GoalAction;
        match aim {
            MotionAim::Turn { with_tile, calamity } => {
                if self.attack.unit.is_some() && (self.attack.complex || with_tile) {
                    None
                } else if calamity && self.kind == Some(EEUnitGoalKind::kGoalCastCalamity) {
                    Some(GoalAction::CalamityTargetLocation)
                } else {
                    self.heal.is_none().then_some(GoalAction::Location)
                }
            }
            MotionAim::Melee if self.kind == Some(EEUnitGoalKind::kGoalAttackUnit) => Some(GoalAction::Location),
            _ => None,
        }
    }

    pub(super) fn read(
        target: super::unit_queries::Target<'_>,
        aim: MotionAim,
    ) -> (Self, Option<super::goal_obj::GoalCall>) {
        let link = target.current_goal();
        let mut goal = Self::linked(&target, &link);
        if matches!(aim, MotionAim::AfterClear)
            && goal.kind == Some(EEUnitGoalKind::kGoalGather)
            && goal.work_target.is_some()
        {
            goal.wood = crate::world::UnitView::from_world_handle(target.world, goal.work_target)
                .is_some_and(|u| u.resource_type() as u32 == RESOURCE_WOOD);
        }
        let call = match goal.location_action(aim).filter(|_| link.id.is_some()) {
            Some(super::rust_goal::GoalAction::Location) => match link.stored_location() {
                Some([x, y, z]) => {
                    goal.location = Ge3DPoint::new(x, y, z);
                    None
                }
                None => Some(link.prepare(super::rust_goal::GoalAction::Location)),
            },
            Some(action) => Some(link.prepare(action)),
            None => None,
        };
        (goal, call)
    }
    fn linked(target: &super::unit_queries::Target<'_>, goal: &super::goal_obj::GoalLink<'_>) -> Self {
        use crate::unit_ids::EEUnitGoalKind;
        use crate::world::GoalKind;
        let Some(record) = goal.record else { return Self::default() };
        let mut out = Self { kind: Some(record.kind), ..Self::default() };
        match &record.state {
            GoalKind::AttackUnit(attack) if record.kind == EEUnitGoalKind::kGoalAttackUnit => {
                out.attack = AttackTarget::read(target.world, attack.target);
            }
            GoalKind::Heal(heal) if goal.is_kind(EEUnitGoalKind::kGoalHealUnit) && heal.target.is_some() => {
                let pose = super::rec::unit_in(target.world, heal.target)
                    .map(|u| u.physical_model.location)
                    .unwrap_or_default();
                out.heal = Some(Ge3DPoint::new(pose.x(), pose.y(), 0.));
            }
            GoalKind::Gather(_) if record.kind == EEUnitGoalKind::kGoalGather => {
                out.work_target = goal.gather_resource()
            }
            GoalKind::Build(build) if record.kind == EEUnitGoalKind::kGoalBuildRepair => {
                out.work_target = build.target()
            }
            _ => {}
        }
        if record.kind == EEUnitGoalKind::kGoalLocation || goal.is_kind(EEUnitGoalKind::kGoalHealUnit) {
            out.facing =
                goal.movement().map(|movement| (movement.yaw, target.unit().map_or(0., |u| u.complex.velocity)));
        }
        out
    }
}

/// Only living, collidable bodies participate in air and underwater pushes.
/// Domain and category come from the tile occupant, radius from its body.
#[derive(Clone, Copy, Debug)]
pub struct CollisionCandidate {
    pub body: UnitHandle,
    pub category: EEUnitCategory,
    pub flies: bool,
    pub radius: f32,
}

impl CollisionCandidate {
    pub(super) fn read(
        world: &crate::World,
        unit: &crate::world::Unit,
        class: Option<&crate::world::UnitClass>,
    ) -> Option<Self> {
        let body = world.units().get(unit.unit.complex_unit?)?;
        if body.complex.is_collidable == 0 || body.unit.hit_points <= 0 {
            return None;
        }
        let class = class?;
        Some(Self {
            body: body.key()?,
            category: class.fields.category,
            flies: super::cls_dispatch::flies_over(class.fields.category, class.fields.domains),
            radius: body.unit.unit_class.and_then(|id| world.class(id)).map_or(0., |c| c.fields.inner_collision_sphere),
        })
    }
}

/// A contact walk filters gates and workers. A direct push
/// has already selected the pair.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PushSource {
    Contact,
    Direct,
}

/// Read both participants after any preceding push. Their motion, final
/// waypoint and player relationship must describe the same pair.
#[derive(Clone, Copy, Debug, Default)]
pub struct PushInputs {
    pub other_reloading: bool,
    pub motion: CollisionMotion,
    pub other: CollisionMotion,
    pub final_waypoint: Option<Ge3DPoint>,
    pub friendly: bool,
}

impl PushInputs {
    /// Whether the contact ends without an effect: a small peer can only be pushed, and only when it overlaps.
    fn near_miss(own: &crate::world::Unit, peer: &crate::world::Unit) -> bool {
        let [radius, other_radius] = [own, peer].map(|u| u.complex.collision_radius);
        let [at, other_at] = [own, peer].map(|u| &u.physical_model.location);
        other_radius < MINIMUM_SPEED && Overlap::apart(at, other_at, (other_radius + radius) * 0.5)
    }

    /// The contacts of `own` from the first one that is not a near miss. Most of a walk's contacts are near misses.
    pub(super) fn after_near_misses<'c>(
        world: &crate::World,
        own: &crate::world::Unit,
        contacts: &'c [UnitHandle],
    ) -> &'c [UnitHandle] {
        let units = world.units();
        let near = |&peer: &UnitHandle| units.get_by_handle(peer).is_some_and(|peer| Self::near_miss(own, peer));
        &contacts[contacts.iter().take_while(|&peer| near(peer)).count()..]
    }

    fn contact_allowed(mover: &super::unit_queries::Target<'_>, peer: &super::unit_queries::Target<'_>) -> bool {
        const GATE_OPEN_COMMAND: u32 = 0x3a99;
        let mut allowed = true;
        if peer.unit().is_some_and(|u| u.complex.is_citizen) {
            let goal = MotionGoal::linked(peer, &peer.current_goal());
            if matches!(goal.kind, Some(EEUnitGoalKind::kGoalGather | EEUnitGoalKind::kGoalBuildRepair)) {
                allowed = mover.unit().is_some_and(|u| u.complex.is_citizen) && {
                    let own = MotionGoal::linked(mover, &mover.current_goal());
                    own.kind == goal.kind && own.work_target == goal.work_target
                };
            }
        }
        let Some(class) = peer.unit().and_then(|u| peer.world.class(u.unit.unit_class?)) else { return allowed };
        if class.fields.category != EEUnitCategory::kUnitCategoryGate {
            return allowed;
        }
        let gate = super::cls_condition::class_kinds(&class.fields).is(super::kinds::ClassKinds::GATE);
        !gate || peer.view().is_some_and(|view| view.command_type() == GATE_OPEN_COMMAND)
    }

    pub(super) fn read(
        mover: super::unit_queries::Target<'_>,
        other: impl Into<UnitRef>,
        source: PushSource,
    ) -> Option<Self> {
        let world = mover.world;
        let peer = super::unit_queries::UnitQueries { unit: other.into(), class: None }.resolve(world);
        if source == PushSource::Contact && !Self::contact_allowed(&mover, &peer) {
            return None;
        }
        let motion = |unit: &crate::world::Unit| {
            CollisionMotion::from_unit(world, unit, unit.unit.unit_class.and_then(|id| world.class(id)))
        };
        let other = peer.unit().map(motion).unwrap_or_default();
        let other_reloading = peer.unit().is_some_and(|u| u.complex.reload_timer != 0);
        let Some(unit) = mover.unit() else { return Some(Self { other, ..Self::default() }) };
        let mine = unit.rts.player;
        let theirs = peer.unit().and_then(|u| u.rts.player);
        let friendly = mine == theirs
            || mine
                .and_then(|id| world.player(id))
                .zip(theirs.and_then(|id| world.player(id)))
                .is_some_and(|(me, them)| me.saved.enemies.get(them.raw_id() as usize) == Some(&0));
        let final_waypoint = unit
            .waypoints
            .as_deref()
            .filter(|p| p.len() == 1)
            .and_then(|p| p.path_start())
            .map(|([x, y, z], _)| Ge3DPoint::new(x, y, z));
        Some(Self { motion: motion(unit), other, final_waypoint, friendly, other_reloading })
    }
}

/// Velocity and acceleration limits along a linear or angular axis.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rates {
    pub accel: f32,
    pub max: f32,
    pub inverse_accel: f32,
}

/// Sample speed, group limits and class modifiers together for a movement decision.
/// A callback may change the active group before the next decision.
#[derive(Clone, Copy, Debug, Default)]
pub struct MotionSample {
    pub angular_velocity: GeOrientation,
    pub speed: f32,
    pub linear: Rates,
    pub angular: Rates,
    pub pitches: bool,
    pub rolls: bool,
    pub max_roll: f32,
    pub slope_penalty: f32,
}

impl MotionSample {
    pub(super) fn read(
        world: &crate::World,
        unit: &crate::world::Unit,
        class: Option<&crate::world::UnitClass>,
    ) -> Self {
        let rates = crate::units::pm_flight::rates_in(world, unit);
        Self {
            angular_velocity: unit.complex.angular_velocity,
            speed: unit.complex.velocity,
            linear: rates.linear,
            angular: rates.angular,
            pitches: class.is_some_and(|class| class.fields.pitches_with_terrain),
            rolls: class.is_some_and(|class| class.fields.rolls_with_terrain),
            max_roll: class.map_or(0., |class| class.fields.max_roll),
            slope_penalty: class.map_or(0., |class| class.fields.slope_speed_penalty),
        }
    }
}

impl CollisionMotion {
    pub(super) fn from_unit(w: &crate::World, u: &crate::world::Unit, cls: Option<&crate::world::UnitClass>) -> Self {
        let cx = &u.complex;
        let max_velocity = crate::units::pm_flight::rates_in(w, u).linear.max;
        Self {
            location: u.physical_model.location,
            radius: cx.collision_radius,
            velocity: cx.velocity,
            state: cx.collision_state,
            immune_until: cx.push_immune_until,
            max_velocity,
            melee: cls.is_some_and(|c| c.fields.is_melee),
            goal_kind: w.goals().kind(cx.goal_state),
        }
    }
}

/// Dispatch-only facts, sampled before a step begins. A moving step or
/// any bob callback invalidates the initial collision state.
#[derive(Clone, Copy, Debug, Default)]
pub struct StepInputs {
    pub action: u32,
    pub stationary: bool,
    pub alive: bool,
    pub after_step_pending: bool,
}

impl StepInputs {
    /// Class dispatch can specify an override. Resolve that exact class in the
    /// same world as the unit and leave the unit's own class untouched.
    pub(super) fn for_class(
        world: &crate::World,
        class: Option<UnitClassHandle>,
        unit: impl Into<UnitRef>,
    ) -> Option<(Kind, Self)> {
        let kind = world.unit_classes().by_handle(class)?.links.physics_model?;
        let input = unit.into().get_in(world.units()).map(Self::from_unit).unwrap_or_default();
        Some((kind, input))
    }

    pub(super) fn from_unit(u: &crate::world::Unit) -> Self {
        let cx = &u.complex;
        let action = cx.current_physics_action;
        Self {
            action,
            stationary: action == 3 && cx.velocity == 0. && cx.angular_velocity.yaw == 0.,
            alive: u.unit.hit_points > 0,
            after_step_pending: cx.roll != 0.
                || cx.collision_resolution_count != 0.
                || (cx.is_collidable != 0 && !u.contacts().is_empty()),
        }
    }
}

/// The C++ the models call. Units are `EEComplexUnit*` (`obj`), plain units `EEUnit*`, tiles `RTSTile*`, nodes the
/// lists' node pointers (walked live, as the C++ walked them).
pub trait PmHost {
    /// the capture runs (the USST notes)
    fn noting(&mut self) -> bool;
    fn note(&mut self, kind: u32, id: u32, words: &[u32], sim_world: &crate::World);
    fn view(&mut self, obj: UnitHandle) -> EeUnitsPmUnit;
    fn with_cx(&mut self, obj: UnitHandle, f: &mut dyn FnMut(&EeUnitsComplexUnitFields), sim_world: &crate::World);
    fn with_cx_mut(
        &mut self,
        obj: UnitHandle,
        f: &mut dyn FnMut(&mut EeUnitsComplexUnitFields),
        sim_world: &mut crate::World,
    );
    /// `(unit_id, tile_x, tile_y)` from `RTSUnit`.
    fn rts_summary(&mut self, obj: UnitHandle, sim_world: &crate::World) -> (u32, i32, i32);
    fn class(&mut self, obj: UnitHandle, sim_world: &crate::World) -> EeUnitsPmClass;
    fn stats(&mut self, obj: UnitHandle, sim_world: &crate::World) -> EeUnitsPmStats;
    /// `mPhysicalModel.GetLocation()`
    fn location(&mut self, obj: UnitHandle, sim_world: &crate::World) -> GeTransformation;
    /// `SetTransformation(t, true)`
    fn set_transformation(&mut self, obj: UnitHandle, t: &GeTransformation, sim_world: &mut crate::World);
    /// `SetTransformation(mPhysicalModel.GetLocation(), true)`
    fn refresh_transformation(&mut self, obj: UnitHandle, sim_world: &mut crate::World);
    /// `mPhysicalModel.SetLocation(t)`
    fn set_location(&mut self, obj: UnitHandle, t: &GeTransformation, sim_world: &mut crate::World);
    /// `SetLocation(point, true)`
    fn set_location_point(&mut self, obj: UnitHandle, p: Ge3DPoint, sim_world: &mut crate::World);
    /// Move past tile/contact callbacks, then update the pose and collision state together.
    fn push_to(&mut self, obj: UnitHandle, push: PushMove, sim_world: &mut crate::World) -> PushResult;
    /// `EEUpdateUnitTile(&t, unit, ...)`
    fn update_tile(&mut self, obj: UnitHandle, t: &GeTransformation, sim_world: &mut crate::World);
    /// Read the pose after any deck movement and scale from its altitude.
    fn aircraft_start(&mut self, obj: UnitHandle, follow: bool, sim_world: &mut crate::World) -> AircraftStart;
    fn motion(&mut self, obj: UnitHandle, sim_world: &crate::World) -> MotionSample;
    fn steady_turn_inputs(&mut self, obj: UnitHandle, sim_world: &crate::World) -> SteadyTurnInputs {
        let stats = self.stats(obj, sim_world);
        let mut rate = 0.;
        let mut order = 0;
        self.with_cx(
            obj,
            &mut |cx| {
                rate = cx.angular_velocity.yaw;
                order = cx.current_physics_order;
            },
            sim_world,
        );
        SteadyTurnInputs {
            accel: stats.angular_acceleration,
            max: stats.max_angular_velocity,
            rate,
            order,
            command: self.command_type(obj, sim_world),
            location: self.location(obj, sim_world),
        }
    }
    /// The instantaneous inputs for one turn. The tick and target come from the caller.
    fn turn_input(&mut self, obj: UnitHandle, source: TurnSource, sim_world: &crate::World) -> TurnSample {
        let facing = source.facing();
        let sample = self.motion(obj, sim_world);
        let Rates { accel, max, inverse_accel } = sample.angular;
        let rate = sample.angular_velocity.yaw;
        let class = self.class(obj, sim_world);
        let input = EeUnitsTurnIn {
            accel,
            max,
            inverse_accel,
            rate,
            use_facing: u8::from(facing),
            broadside: u8::from(facing && class.fires_broadside != 0),
            facing_offset: if facing { class.facing_offset } else { 0. },
            ..Default::default()
        };
        TurnSample { input, location: self.location(obj, sim_world), has_parts: false }
    }
    /// Motion and waypoint inputs, before a terrain query can re-enter the host.
    fn speed_input(&mut self, obj: UnitHandle, helicopter: bool, sim_world: &crate::World) -> EeUnitsSpeedIn {
        let motion = self.motion(obj, sim_world);
        let leg = self.waypoint_leg(obj, sim_world);
        let mut i = EeUnitsSpeedIn {
            speed: motion.speed,
            max_speed: motion.linear.max,
            accel: motion.linear.accel,
            inverse_accel: motion.linear.inverse_accel,
            yaw_rate: motion.angular_velocity.yaw,
            slope_penalty: if helicopter { 0. } else { motion.slope_penalty },
            waypoints: leg.map_or(0, |l| l.count),
            ..Default::default()
        };
        if let Some(leg) = leg.filter(|l| l.count >= 2) {
            i.path_length = leg.remaining;
        }
        i
    }
    fn waypoint_leg(&mut self, obj: UnitHandle, sim_world: &crate::World) -> Option<RouteLeg>;
    /// `mCommand ? mCommand->mType : 0`
    fn command_type(&mut self, obj: UnitHandle, sim_world: &crate::World) -> u32;
    fn fall_tile(&mut self, fall: AircraftFall, at: &mut Ge3DPoint, sim_world: &crate::World) -> Option<TileHandle>;
    fn sample_goal(&mut self, obj: UnitHandle, aim: MotionAim, sim_world: &mut crate::World) -> MotionGoal;
    fn motion_goal(&mut self, obj: UnitHandle, sim_world: &mut crate::World) -> MotionGoal {
        self.sample_goal(obj, MotionAim::Inspect, sim_world)
    }
    fn collision_candidate(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<CollisionCandidate>;
    fn place_on_ground(&mut self, obj: UnitHandle, p: Ge3DPoint, sim_world: &mut crate::World);
    fn movement_end(&mut self, obj: UnitHandle, end: MovementEnd, sim_world: &mut crate::World);
    fn set_animation(&mut self, obj: UnitHandle, a: i32, b: i32, paused: bool, sim_world: &mut crate::World);
    fn blocked(&mut self, obj: UnitHandle, reason: Blocked, sim_world: &mut crate::World);
    /// `EECanStandOn(EETileCoordinate(x, y), unit)`
    fn can_stand_on(&mut self, obj: UnitHandle, x: i32, y: i32, sim_world: &crate::World) -> bool;
    fn resolve_contact(&mut self, pair: Contact, stage: ContactStage, sim_world: &mut crate::World) -> ContactResult;
    /// the trample's damage: `EECombatComputeDamage(kDamageTrample, ...)` and `TakeHit`
    fn trample(&mut self, obj: UnitHandle, other: UnitHandle, sim_world: &mut crate::World);
    fn idle_shuffle(&mut self, obj: UnitHandle, sim_world: &crate::World) -> bool {
        let mut shuffle = false;
        if self.command_type(obj, sim_world) == ACTION_IDLE {
            self.with_cx(obj, &mut |cx| shuffle = cx.animation == 0xd, sim_world);
        }
        shuffle
    }
    /// Collision radius and contact handles in prepend order, detached from the world before collision callbacks.
    /// Near misses may be left out in front.
    fn contact_snapshot(&mut self, obj: UnitHandle, sim_world: &crate::World) -> (f32, ContactList);
    /// The rest of a snapshot, near misses left out in front.
    fn next_contacts<'c>(
        &mut self,
        _obj: UnitHandle,
        contacts: &'c [UnitHandle],
        _sim_world: &crate::World,
    ) -> &'c [UnitHandle] {
        contacts
    }
    fn step_tile(&mut self, obj: UnitHandle, tile: [i32; 2], sim_world: &crate::World) -> StepTile;
    /// Preserve tile order and release the arena before collision callbacks.
    fn occupants(&mut self, x: i32, y: i32, sim_world: &crate::World) -> Vec<UnitHandle>;
    /// `unit->IsPassableBy(obj)`; `unit->mUnitClass->IsLandBuilding() && !unit->mComplexUnit->mIsBuilt`
    fn passable_by(&mut self, unit: UnitHandle, obj: UnitHandle, sim_world: &crate::World) -> bool;
    fn unbuilt_land_building(&mut self, unit: UnitHandle, sim_world: &crate::World) -> bool;
    /// the map's `GetGroundPoint`, `GetTerrainPitch`, `GetTerrainRoll`; the terrain mesh's left, right, front and back
    /// planes; the mesh height at a point (0 off the mesh's tiles: `GetIsValidTile` of the floors)
    fn ground_point(&mut self, p: Ge3DPoint, surface: GroundSurface, sim_world: &crate::World) -> Ge3DPoint;
    fn terrain_slopes(&mut self, t: &GeTransformation, pitch: bool, roll: bool, sim_world: &crate::World)
        -> (f32, f32);
    fn clip_to_map(&mut self, mv: GeVector, io: &mut Ge3DPoint, sim_world: &crate::World) -> bool;
    /// `EEAdjustDiveDepth(unit, io)`
    fn adjust_dive_depth(&mut self, obj: UnitHandle, io: &mut Ge3DPoint, sim_world: &crate::World);
    /// Apply terrain contact and emit splash, death and decal effects in that order.
    fn aircraft_contact(&mut self, obj: UnitHandle, contact: AircraftContact, sim_world: &mut crate::World);
    /// Record the arrival flag before emitting any ripple at a surface crossing.
    fn record_arrival(
        &mut self,
        obj: UnitHandle,
        distance: f32,
        ripple: Option<Ge3DPoint>,
        sim_world: &mut crate::World,
    );
    fn air_route(&mut self, obj: UnitHandle, sim_world: &crate::World) -> AirRoute;
    /// Point two is the deck. A nonempty list also has a taxi start at point zero.
    fn carrier_deck(&mut self, carrier: UnitHandle, sim_world: &crate::World) -> Option<CarrierDeck>;
    fn route_dock_waypoint(&mut self, obj: UnitHandle, orientation: GeOrientation, sim_world: &mut crate::World);
}

// ---- the records, read and written via PmHost

pub(crate) fn read_cx<R: Default>(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    mut f: impl FnMut(&EeUnitsComplexUnitFields) -> R,
    sim_world: &crate::World,
) -> R {
    let mut out = R::default();
    c.h.with_cx(u.obj, &mut |cx| out = f(cx), sim_world);
    out
}

pub(crate) fn write_cx(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    mut f: impl FnMut(&mut EeUnitsComplexUnitFields),
    sim_world: &mut crate::World,
) {
    c.h.with_cx_mut(u.obj, &mut f, sim_world);
}

macro_rules! rd {
    ($world:expr, $c:expr, $u:expr, $f:ident) => {
        crate::units::pm::read_cx($c, $u, |cx| cx.$f, $world)
    };
}
macro_rules! wr {
    ($world:expr, $c:expr, $u:expr, $f:ident, $v:expr) => {{
        let value = $v;
        crate::units::pm::write_cx($c, $u, |cx| cx.$f = value, $world);
    }};
}
/// a `bool` member read as its byte (a byte other than 0 or 1 is a C++ `true`)
macro_rules! rb {
    ($world:expr, $c:expr, $u:expr, $f:ident) => {
        crate::units::pm::read_cx($c, $u, |cx| cx.$f, $world)
    };
}
pub(crate) use {rb, rd, wr};

pub(crate) fn unit_id(c: &mut Ctx, u: EeUnitsPmUnit, sim_world: &crate::World) -> u32 {
    c.h.rts_summary(u.obj, sim_world).0
}

/// The rest threshold uses the base class speed, independent of group travel speed.
pub(super) fn linear_rest(cx: &EeUnitsComplexUnitFields, class_speed: f32) -> bool {
    cx.velocity == 0.
        && (class_speed <= 0.
            || (um_abs(cx.push_velocity_x) < TURN_EPSILON && um_abs(cx.push_velocity_y) < TURN_EPSILON))
}

pub(super) fn add_push(cx: &mut EeUnitsComplexUnitFields, dx: f32, dy: f32) {
    cx.push_velocity_x += dx;
    cx.push_velocity_y += dy;
}

pub(super) fn clear_push(cx: &mut EeUnitsComplexUnitFields) {
    // An unchanged negative zero keeps its original sign bit.
    if cx.push_velocity_x != 0. {
        cx.push_velocity_x = 0.;
    }
    if cx.push_velocity_y != 0. {
        cx.push_velocity_y = 0.;
    }
}

fn nudge_stationary(cx: &mut EeUnitsComplexUnitFields) {
    if um_abs(cx.push_velocity_x) < TURN_EPSILON && um_abs(cx.push_velocity_y) < TURN_EPSILON {
        cx.push_velocity_x = TURN_EPSILON;
        cx.push_velocity_y = TURN_EPSILON;
    }
}

/// `SetVelocity` (written only when it differs: the same value either way)
pub(crate) fn set_velocity(c: &mut Ctx, u: EeUnitsPmUnit, v: f32, sim_world: &mut crate::World) {
    write_cx(c, u, |cx| apply_velocity(cx, v), sim_world);
}

pub(super) fn apply_velocity(cx: &mut EeUnitsComplexUnitFields, v: f32) {
    if v != cx.velocity {
        cx.velocity = v;
    }
}

// ---- the constants, as the C++ spells them

pub(crate) const PI: f32 = 3.141_592_7;
pub(crate) const TWO_PI: f32 = 6.283_185_5;
pub(crate) const HALF_PI: f32 = 1.570_796_4;
/// `kPMTurnEpsilon`, `kPMEdgeOffset`, `kPMFiveDegrees`, `kPMMinimumSpeed`, `kPMContactWindow`
pub(crate) const TURN_EPSILON: f32 = 0.001;
const EDGE_OFFSET: f32 = 0.001;
pub(crate) const FIVE_DEGREES: f32 = 0.087_266_47;
pub(crate) const MINIMUM_SPEED: f32 = 1.0;
pub(crate) const CONTACT_WINDOW: f32 = 0.25;
/// `kMoveDistance` (motion.rs's push past the move distance: the USST note's word)
const MOVE_DISTANCE: f32 = 0.03;

pub(crate) const RESOURCE_WOOD: u32 = 3;
pub(crate) const ACTION_TAXI: u32 = 1002;
pub(crate) const ACTION_DESCEND: u32 = 1012;
pub(crate) const ACTION_CONTINUE_TO_DESCEND: u32 = 1013;
pub(crate) const ACTION_BRAKE: u32 = 1014;
pub(crate) const ACTION_CONTINUE_TO_BRAKE: u32 = 1015;
pub(crate) const ACTION_FIND_NEW_RESOURCE: i32 = 4006;
pub(crate) const ACTION_IDLE: u32 = 5000;
pub(crate) const ACTION_FADING_OUT_IN_SPACE: u32 = 6009;
pub(crate) const TERRAIN_SPACE: i32 = 12;
pub(crate) const UNIT_TYPE_AIRPORT: u32 = ee_data::known::unit::B_AIRPORT as u32;
pub(crate) const UNIT_TYPE_SP15_CAPITAL_SHIP: u32 = ee_data::known::unit::SP15_CAPITAL_SHIP as u32;
pub(crate) const UNIT_TYPE_CAPITAL_SHIP_YAMATO: u32 = ee_data::known::unit::X_CAPITAL_SHIP_YAMATO as u32;

/// The USST kinds of the arithmetic leaves (ee/EEUnitStore.h `EEUnitStateKind`).
const NOTE_ROLL: u32 = 3;
const NOTE_PUSH: u32 = 4;
const NOTE_TURN: u32 = 5;
const NOTE_SPIN_DOWN: u32 = 6;
const NOTE_STEADY_TURN: u32 = 7;
const NOTE_ACCELERATE: u32 = 8;
const NOTE_SPEED_MODE: u32 = 9;
const NOTE_PITCH_MODE: u32 = 10;
const NOTE_APPROACH_PITCH: u32 = 11;

pub(crate) fn um_abs(v: f32) -> f32 {
    if v < 0.0 {
        -v
    } else {
        v
    }
}

fn bits(v: f32) -> u32 {
    v.to_bits()
}

/// The forward vector a transformation points (`Apply(GEVector(0, 1, 0))`).
pub(crate) fn forward(t: &GeTransformation) -> GeVector {
    t.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 })
}

/// `UMArcTan2(-forward.x, forward.y)`: the heading.
pub(crate) fn heading(t: &GeTransformation) -> f32 {
    let r = forward(t);
    um_arctan2(-r.x, r.y)
}

pub(crate) fn position(t: &GeTransformation) -> Ge3DPoint {
    Ge3DPoint { x: t.x(), y: t.y(), z: t.z() }
}

pub(crate) fn set_position(t: &mut GeTransformation, p: Ge3DPoint) {
    t.m[0][3] = p.x;
    t.m[1][3] = p.y;
    t.m[2][3] = p.z;
}

pub(crate) fn ypr(t: &mut GeTransformation, yaw: f32, pitch: f32, roll: f32) {
    t.set_orientation(RotationOrder::Ypr, yaw, pitch, roll);
}

/// A rotation alone: `SetOrientationYPR`, the position 0, the bottom row (0, 0, 0, 1).
pub(crate) fn rotation(yaw: f32, pitch: f32, roll: f32) -> GeTransformation {
    let mut t = GeTransformation::default();
    ypr(&mut t, yaw, pitch, roll);
    t.m[0][3] = 0.0;
    t.m[1][3] = 0.0;
    t.m[2][3] = 0.0;
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
    t
}

pub(crate) fn add(p: Ge3DPoint, v: GeVector) -> Ge3DPoint {
    Ge3DPoint { x: p.x + v.x, y: p.y + v.y, z: p.z + v.z }
}

/// `GEVector(0, y, 0)`
pub(crate) fn fwd(y: f32) -> GeVector {
    GeVector { x: 0.0, y, z: 0.0 }
}

/// The xy distance of the waypoint steps (`(float)sqrt(dx * dx + dy * dy)`, under 0.05 none).
pub(crate) fn flat_distance(target: Ge3DPoint, from: Ge3DPoint) -> f32 {
    let d = (target.x - from.x) * (target.x - from.x) + (target.y - from.y) * (target.y - from.y);
    let d = d.sqrt();
    if d < 0.05 {
        0.0
    } else {
        d
    }
}

/// One call's context: the host and the tick's values.
pub struct Ctx<'a> {
    pub h: &'a mut dyn PmHost,
    pub t: EeUnitsPmTick,
}

impl Ctx<'_> {
    pub(crate) fn note(&mut self, kind: u32, u: EeUnitsPmUnit, words: &[u32], sim_world: &crate::World) {
        if self.h.noting() {
            let id = unit_id(self, u, sim_world);
            self.h.note(kind, id, words, sim_world);
        }
    }

    pub(crate) fn set_has_arrived(&mut self, u: EeUnitsPmUnit, distance: f32, sim_world: &mut crate::World) {
        self.finish_motion(u, distance, None, sim_world);
    }

    pub(crate) fn finish_motion(
        &mut self,
        u: EeUnitsPmUnit,
        distance: f32,
        ripple: Option<Ge3DPoint>,
        sim_world: &mut crate::World,
    ) {
        self.h.record_arrival(u.obj, distance, ripple, sim_world);
    }

    pub(crate) fn set_angular(
        &mut self,
        u: EeUnitsPmUnit,
        yaw: f32,
        pitch: f32,
        roll: f32,
        sim_world: &mut crate::World,
    ) {
        write_cx(self, u, |cx| cx.angular_velocity = GeOrientation { yaw, pitch, roll }, sim_world);
    }

    pub(crate) fn set_heading(
        &mut self,
        u: EeUnitsPmUnit,
        yaw_rate: f32,
        pitch_rate: f32,
        yaw: f32,
        pitch: f32,
        sim_world: &mut crate::World,
    ) {
        write_cx(
            self,
            u,
            |cx| {
                cx.angular_velocity = GeOrientation { yaw: yaw_rate, pitch: pitch_rate, roll: 0. };
                cx.orientation = GeOrientation { yaw, pitch, roll: 0. };
            },
            sim_world,
        );
    }
}

/// A collision stops both velocities while leaving the model facing intact.
pub(super) fn stop_motion(cx: &mut EeUnitsComplexUnitFields) {
    apply_velocity(cx, 0.);
    cx.angular_velocity = GeOrientation::default();
}

// ---- the dispatch (each kind's vtable)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ModelWork {
    Advance,
    Turn,
    Fall,
    Bob,
    Brake,
    Face,
    Contacts,
    Stop,
    Done,
}

impl StepInputs {
    /// A stationary ship still needs its bob callbacks, and a helicopter
    /// brakes even when stationary. Neither may skip the live contact check.
    pub(super) fn work(self, kind: Kind) -> ModelWork {
        match self.action {
            0 => ModelWork::Advance,
            1 => ModelWork::Turn,
            2 if matches!(kind, Kind::Land | Kind::Hovercraft) => ModelWork::Stop,
            2 => ModelWork::Fall,
            3 if self.stationary && kind != Kind::Helicopter => {
                if matches!(kind, Kind::Naval | Kind::Spaceship) {
                    ModelWork::Bob
                } else if self.after_step_pending {
                    ModelWork::Contacts
                } else {
                    ModelWork::Done
                }
            }
            3 | 4 => ModelWork::Brake,
            5 => ModelWork::Face,
            _ if self.alive && self.after_step_pending => ModelWork::Contacts,
            _ => ModelWork::Done,
        }
    }
}

/// `EEPhysicsModel::Step`: work that can run callbacks. A fall never
/// performs the after-step collision pass.
pub(super) fn step_action(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, work: ModelWork, sim_world: &mut crate::World) {
    match work {
        ModelWork::Advance => step0(c, k, u, sim_world),
        ModelWork::Turn => step1(c, k, u, sim_world),
        ModelWork::Fall => step2(c, k, u, sim_world),
        ModelWork::Bob => {
            remove_bob(c, k, u, sim_world);
            apply_bob(c, k, u, sim_world);
        }
        ModelWork::Brake => step4(c, k, u, sim_world),
        ModelWork::Face => step5(c, k, u, sim_world),
        ModelWork::Contacts => {}
        ModelWork::Stop | ModelWork::Done => unreachable!("finished in the opening borrow"),
    }
}

pub(super) fn step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    match k {
        Kind::Land | Kind::Hovercraft => crate::units::pm_ground::land_step0(c, k, u, sim_world),
        Kind::Naval => crate::units::pm_ground::naval_step0(c, k, u, sim_world),
        Kind::SubmergedNaval => crate::units::pm_ground::sub_step0(c, k, u, sim_world),
        Kind::SeaAnimal => crate::units::pm_ground::sea_animal_step0(c, k, u, sim_world),
        Kind::Spaceship => crate::units::pm_ground::spaceship_step0(c, k, u, sim_world),
        Kind::Airplane => crate::units::pm_air::airplane_step0(c, k, u, sim_world),
        Kind::AirAnimal => crate::units::pm_air::air_animal_step0(c, k, u, sim_world),
        Kind::Helicopter => crate::units::pm_air::heli_step0(c, k, u, sim_world),
        Kind::Projectile | Kind::Missile => unreachable!("flight launches are prepared by StepStart"),
        Kind::Building => {}
    }
}

pub(crate) fn step1(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    match k {
        Kind::Land | Kind::Hovercraft => crate::units::pm_ground::land_step1(c, k, u, sim_world),
        Kind::Naval => crate::units::pm_ground::naval_step1(c, k, u, sim_world),
        Kind::SubmergedNaval | Kind::SeaAnimal => crate::units::pm_ground::sub_step1(c, k, u, sim_world),
        Kind::Spaceship => crate::units::pm_ground::spaceship_step1(c, k, u, sim_world),
        Kind::Airplane | Kind::AirAnimal => crate::units::pm_air::airplane_step1(c, k, u, sim_world),
        Kind::Helicopter => crate::units::pm_air::heli_step1(c, k, u, sim_world),
        Kind::Projectile | Kind::Missile | Kind::Building => {}
    }
}

fn step2(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    match k {
        Kind::Land | Kind::Hovercraft => unreachable!("already stopped in the opening borrow"),
        Kind::Naval => crate::units::pm_ground::naval_step2(c, k, u, sim_world),
        Kind::SubmergedNaval | Kind::SeaAnimal => crate::units::pm_ground::sub_step2(c, k, u, sim_world),
        Kind::Building => unreachable!("collapse is prepared by StepStart"),
        Kind::Airplane | Kind::AirAnimal => crate::units::pm_air::airplane_step2(c, k, u, sim_world),
        Kind::Helicopter => crate::units::pm_air::heli_step2(c, k, u, sim_world),
        Kind::Projectile => unreachable!("projectile motion is prepared by StepStart"),
        Kind::Missile | Kind::Spaceship => {}
    }
}

pub(crate) fn step4(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    match k {
        Kind::Land | Kind::Hovercraft => crate::units::pm_ground::land_step4(c, k, u, sim_world),
        Kind::Naval => crate::units::pm_ground::naval_step4(c, k, u, sim_world),
        Kind::SubmergedNaval | Kind::SeaAnimal => crate::units::pm_ground::sub_step4(c, k, u, sim_world),
        Kind::Spaceship => crate::units::pm_ground::spaceship_step4(c, k, u, sim_world),
        Kind::Airplane | Kind::AirAnimal => crate::units::pm_air::airplane_step4(c, k, u, sim_world),
        Kind::Helicopter => crate::units::pm_air::heli_step4(c, k, u, sim_world),
        Kind::Projectile | Kind::Missile | Kind::Building => {}
    }
}

pub(crate) fn step5(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    match k {
        Kind::Land | Kind::Hovercraft => crate::units::pm_ground::land_step5(c, k, u, sim_world),
        Kind::Naval => crate::units::pm_ground::naval_step5(c, k, u, sim_world),
        Kind::SubmergedNaval | Kind::SeaAnimal => crate::units::pm_ground::sub_step5(c, k, u, sim_world),
        Kind::Spaceship => crate::units::pm_ground::spaceship_step5(c, k, u, sim_world),
        Kind::Helicopter => crate::units::pm_air::heli_step5(c, k, u, sim_world),
        Kind::Airplane | Kind::AirAnimal | Kind::Projectile | Kind::Missile | Kind::Building => {}
    }
}

/// The final transform can move or retire a unit. Resolve its next
/// waypoint or bob phase only after the transform callbacks return.
#[derive(Clone, Copy)]
pub enum MovementEnd {
    Naval(f32),
    Hover(f32),
    WaypointHeight,
}

impl MovementEnd {
    pub(super) fn bob(self, mut pose: GeTransformation, phase: &mut f32, height: f32, pitch: f32) -> GeTransformation {
        use ee_base::math::um::{um_cos, um_sin};
        let elapsed = match self {
            Self::Naval(t) | Self::Hover(t) => t,
            Self::WaypointHeight => unreachable!("not a bobbing model"),
        };
        let mut angle = elapsed * 0.001_570_796_5 + *phase;
        while angle > PI {
            angle -= TWO_PI;
        }
        if angle != *phase {
            *phase = angle;
        }
        let mut p = position(&pose);
        if matches!(self, Self::Naval(_)) {
            let yaw = heading(&pose);
            let bob = (um_cos(HALF_PI - angle) + 1.) * 0.5;
            ypr(&mut pose, yaw, (bob - 0.5) * pitch, 0.);
            p.z = -(height * bob);
        } else {
            let bob = (um_sin(angle) + 1.) * 0.5;
            p.z = p.z - height * bob;
        }
        set_position(&mut pose, p);
        pose
    }

    #[cfg(not(test))]
    fn advance(self, world: &mut crate::World, unit: UnitHandle) -> Option<GeTransformation> {
        let (row, class) = super::rec::unit_and_class_in(world, unit)?;
        if matches!(self, Self::WaypointHeight) {
            let next = RouteLeg::read(row)?.target;
            let class = class.map(crate::world::UnitClass::as_handle);
            let height = super::ucn_noted::height_at_in(world, class, Some(unit), [next.x, next.y, next.z]);
            let cx = &mut super::rec::unit_mut_in(world, unit)?.complex;
            if cx.height != height {
                cx.height = height;
            }
            return None;
        }
        let pose = row.physical_model.location;
        let (height, pitch) = class.map_or((0., 0.), |class| (class.fields.bob_height, class.fields.bob_pitch));
        let phase = &mut super::rec::unit_mut_in(world, unit)?.complex.f220;
        Some(self.bob(pose, phase, height, pitch))
    }
}

pub(crate) fn apply_bob(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let end = match k {
        Kind::Naval => MovementEnd::Naval(c.t.tick_time),
        Kind::Helicopter => MovementEnd::Hover(c.t.tick_time),
        _ => return,
    };
    c.h.movement_end(u.obj, end, sim_world);
}

pub(crate) fn remove_bob(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    match k {
        Kind::Naval => crate::units::pm_ground::naval_remove_bob(c, u, sim_world),
        Kind::Spaceship => crate::units::pm_ground::spaceship_remove_bob(c, u, sim_world),
        Kind::Helicopter => crate::units::pm_air::heli_remove_bob(c, u, sim_world),
        _ => {}
    }
}

pub(crate) fn move_unit(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, push: PushMotion, sim_world: &mut crate::World) {
    let p = push_step(c, u, push, sim_world);
    match k {
        Kind::Land | Kind::Hovercraft => move_by_push(c, u, true, p, sim_world),
        Kind::Naval | Kind::Spaceship => move_by_push(c, u, false, p, sim_world),
        Kind::SubmergedNaval | Kind::SeaAnimal => crate::units::pm_ground::sub_move(c, u, p, sim_world),
        Kind::Helicopter => crate::units::pm_air::heli_move(c, u, p, sim_world),
        _ => unreachable!("model has no push phase"),
    }
    #[cfg(test)]
    c.h.with_cx_mut(u.obj, &mut clear_push, sim_world);
}

pub(crate) fn collide(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    match k {
        Kind::Land | Kind::Hovercraft | Kind::Naval | Kind::Building | Kind::Spaceship => {
            collide_base(c, k, u, sim_world)
        }
        Kind::SubmergedNaval | Kind::SeaAnimal => crate::units::pm_ground::sub_collide(c, k, u, sim_world),
        Kind::Helicopter => crate::units::pm_air::heli_collide(c, k, u, sim_world),
        Kind::Airplane | Kind::AirAnimal | Kind::Projectile | Kind::Missile => {}
    }
}

impl ModelWork {
    pub(super) fn checks_contacts(self, kind: Kind) -> bool {
        self != Self::Fall
            && !matches!(kind, Kind::Airplane | Kind::AirAnimal | Kind::Projectile | Kind::Missile | Kind::Building)
    }
}

pub(crate) fn push_moving(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    o: EeUnitsPmUnit,
    sim_world: &mut crate::World,
) -> bool {
    Contact::run(c, u.obj, o.obj, ContactStage::Moving(k), sim_world)
}

/// `ClipStep(unit, move, io, out)`: whether the step stands (`io` moved back or slid when it does not).
pub(crate) fn clip_step(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    mv: GeVector,
    io: &mut Ge3DPoint,
    sim_world: &mut crate::World,
) -> bool {
    let (moved, retried) = match k {
        Kind::Land | Kind::Hovercraft | Kind::Naval | Kind::SubmergedNaval | Kind::SeaAnimal => {
            super::pm_ground::terrain_clip(c, k, u, mv, io, sim_world)
        }
        Kind::Spaceship => super::pm_ground::spaceship_clip_step(c, u, mv, io, sim_world),
        Kind::Helicopter => return super::pm_air::air_clip_step(c, u, mv, io, sim_world),
        Kind::Airplane | Kind::AirAnimal => return super::pm_air::airplane_clip_step(c, u, mv, io, sim_world),
        Kind::Projectile | Kind::Missile | Kind::Building => return clip_step_base(c, mv, io, sim_world),
    };
    if retried {
        // A brief slide lets ships round a coast without a fresh search.
        // Continuing to discount every blocked tick triples the wait for
        // a new path, even when the ship is pinned against a tile edge.
        let elapsed = c.t.tick_time;
        write_cx(
            c,
            u,
            |cx| {
                let grace = matches!(k, Kind::Naval | Kind::Spaceship) && cx.collision_resolution_count < 500.;
                cx.collision_resolution_count += if grace { elapsed * 0.33 } else { elapsed };
            },
            sim_world,
        );
    }
    moved
}

/// `TurnToward(unit, from, to, outA, outB, outC, facing)`: (the angle left, the new rate, the new heading).
pub(crate) fn turn_toward(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    from: Ge3DPoint,
    to: Ge3DPoint,
    facing: bool,
    sim_world: &crate::World,
) -> (f32, f32, f32) {
    match k {
        Kind::Airplane | Kind::Spaceship => {
            if rd!(sim_world, c, u, current_physics_order) == 5 {
                turn_toward_base(c, u, from, to, facing, sim_world)
            } else {
                steady_turn(c, u, sim_world)
            }
        }
        Kind::AirAnimal | Kind::SeaAnimal => crate::units::pm_ground::circling_turn(c, u, from, to, facing, sim_world),
        _ => turn_toward_base(c, u, from, to, facing, sim_world),
    }
}

pub(crate) fn approach_pitch(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    current: f32,
    target: f32,
    sim_world: &crate::World,
) -> (f32, f32) {
    let rate = rd!(sim_world, c, u, angular_velocity).pitch;
    let mode = pitch_mode(c, k, u, rate, target - current, sim_world);
    // EEPMNaval's own: the class's rates; every other kind's the base's over its PitchMode
    approach_pitch_with(c, u, k == Kind::Naval, mode, current, target, sim_world)
}

pub(crate) fn pitch_mode(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    rate: f32,
    angle: f32,
    sim_world: &crate::World,
) -> MotionMode {
    pitch_mode_with(c, u, matches!(k, Kind::Naval | Kind::Spaceship), rate, angle, sim_world)
}

pub(crate) fn accelerate(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    distance: f32,
    turn: f32,
    sim_world: &crate::World,
) -> f32 {
    if k == Kind::SeaAnimal {
        return crate::units::pm_ground::sea_animal_accelerate(c, k, u, distance, turn, sim_world);
    }
    let (speed, max_speed, accel, mode) = if matches!(k, Kind::Airplane | Kind::AirAnimal) {
        let sample = c.h.motion(u.obj, sim_world);
        (sample.speed, sample.linear.max, sample.linear.accel, speed_mode(c, k, u, distance, turn, sim_world))
    } else {
        let helicopter = k == Kind::Helicopter;
        let input = c.h.speed_input(u.obj, helicopter, sim_world);
        let mode = speed_mode_for(c, u, helicopter, distance, turn, input, sim_world);
        (input.speed, input.max_speed, input.accel, mode)
    };
    accelerate_with(c, u, speed, max_speed, accel, distance, mode, sim_world)
}

pub(crate) fn speed_mode(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    distance: f32,
    turn: f32,
    sim_world: &crate::World,
) -> MotionMode {
    match k {
        Kind::Helicopter => speed_mode_with(c, u, true, distance, turn, sim_world),
        Kind::Airplane | Kind::AirAnimal => {
            crate::units::pm_air::airplane_speed_mode(c, k, u, distance, turn, sim_world)
        }
        Kind::SeaAnimal => crate::units::pm_ground::sea_animal_speed_mode(c, u, distance, turn, sim_world),
        _ => speed_mode_with(c, u, false, distance, turn, sim_world),
    }
}

/// `ComputePitch` (the airplanes', the helicopter's, the sea animal's; the others have none: the value).
pub(crate) fn compute_pitch(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, v: f32, sim_world: &crate::World) -> f32 {
    match k {
        Kind::Airplane | Kind::AirAnimal => crate::units::pm_air::displayed_dive(c, u, v, 0.261_799_4, sim_world),
        Kind::SeaAnimal => crate::units::pm_air::displayed_dive(c, u, v, 0.436_332_32, sim_world),
        Kind::Helicopter => crate::units::pm_air::heli_compute_pitch(c, u, v, sim_world),
        _ => v,
    }
}

/// `ComputeRoll` (the airplanes', the helicopter's, the sea animal's; the others have none: 0).
pub fn compute_roll(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, v: f32, sim_world: &crate::World) -> f32 {
    let h = &mut *c.h;
    match k {
        Kind::Airplane | Kind::AirAnimal | Kind::SeaAnimal => crate::units::pm_air::bank_for_turn(
            v,
            h.stats(u.obj, sim_world).max_angular_velocity,
            h.class(u.obj, sim_world).max_roll,
        ),
        Kind::Helicopter => crate::units::pm_air::heli_compute_roll(h.motion(u.obj, sim_world), v),
        _ => 0.0,
    }
}

// ---- the base model's arithmetic leaves (with their USST notes)

/// `TurnTowardAngle`: (the angle left, the new rate, the new heading).
pub(crate) fn turn_toward_angle(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    current: f32,
    target: f32,
    flag: bool,
    sim_world: &crate::World,
) -> (f32, f32, f32) {
    let sample = c.h.turn_input(u.obj, TurnSource::Direction { facing: flag }, sim_world);
    turn_from_sample(c, u, current, target, sample.input, sim_world)
}

fn turn_from_sample(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    current: f32,
    target: f32,
    mut i: EeUnitsTurnIn,
    sim_world: &crate::World,
) -> (f32, f32, f32) {
    i.tick_seconds = c.t.tick_seconds;
    i.ticks_per_second = c.t.ticks_per_second;
    i.current = current;
    i.target = target;
    let t = physics::turn_toward_angle(&i);
    if c.h.noting() {
        let words = [
            bits(i.tick_seconds),
            bits(i.ticks_per_second),
            bits(i.accel),
            bits(i.max),
            bits(i.inverse_accel),
            bits(i.rate),
            bits(current),
            bits(target),
            u32::from(i.use_facing),
            u32::from(i.broadside),
            if i.use_facing != 0 { bits(i.facing_offset) } else { 0 },
            bits(t.delta),
            bits(t.rate),
            bits(t.heading),
        ];
        c.note(NOTE_TURN, u, &words, sim_world);
    }
    (t.delta, t.rate, t.heading)
}

/// `EEPhysicsModel::TurnToward`: toward the bearing from `from` to `to`.
pub(crate) fn turn_toward_base(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    from: Ge3DPoint,
    to: Ge3DPoint,
    facing: bool,
    sim_world: &crate::World,
) -> (f32, f32, f32) {
    let bearing = um_arctan2(-(to.x - from.x), to.y - from.y);
    let sample = c.h.turn_input(u.obj, TurnSource::Direction { facing }, sim_world);
    turn_from_sample(c, u, heading(&sample.location), bearing, sample.input, sim_world)
}

/// `SteadyTurn`: (0, the new rate, the new heading).
pub(crate) fn steady_turn(c: &mut Ctx, u: EeUnitsPmUnit, sim_world: &crate::World) -> (f32, f32, f32) {
    let step = c.t.tick_seconds;
    let SteadyTurnInputs { accel, max, rate, order, command, location } = c.h.steady_turn_inputs(u.obj, sim_world);
    let current = heading(&location);
    let t = physics::steady_turn(rate, current, step, accel, max, order as i32, command);
    if c.h.noting() {
        let words = [
            bits(step),
            bits(accel),
            bits(max),
            bits(rate),
            bits(current),
            order,
            command,
            bits(t.rate),
            bits(t.heading),
        ];
        c.note(NOTE_STEADY_TURN, u, &words, sim_world);
    }
    (0.0, t.rate, t.heading)
}

/// `SpinDown`: (the new rate, the new heading).
pub(crate) fn spin_down(c: &mut Ctx, u: EeUnitsPmUnit, sim_world: &crate::World) -> (f32, f32) {
    let sample = c.h.turn_input(u.obj, TurnSource::Direction { facing: false }, sim_world);
    spin_down_from(c, u, &sample.location, sample.input, sim_world)
}

pub(crate) fn spin_down_at(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    location: &GeTransformation,
    sim_world: &crate::World,
) -> (f32, f32) {
    let sample = c.h.turn_input(u.obj, TurnSource::Direction { facing: false }, sim_world);
    spin_down_from(c, u, location, sample.input, sim_world)
}

/// Resolve the model only after target callbacks. Circling and steady
/// turns still use their own order-dependent dispatch when unmounted.
pub(super) fn braking_turn(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    from: Ge3DPoint,
    to: Ge3DPoint,
    air: bool,
    sim_world: &crate::World,
) -> (f32, f32) {
    let sample = c.h.turn_input(u.obj, TurnSource::Braking, sim_world);
    if sample.has_parts || air {
        return spin_down_from(c, u, &sample.location, sample.input, sim_world);
    }
    let (_, rate, yaw) = if matches!(k, Kind::SeaAnimal | Kind::Spaceship) {
        turn_toward(c, k, u, from, to, true, sim_world)
    } else {
        let bearing = um_arctan2(-(to.x - from.x), to.y - from.y);
        turn_from_sample(c, u, heading(&sample.location), bearing, sample.input, sim_world)
    };
    (rate, yaw)
}

fn spin_down_from(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    location: &GeTransformation,
    input: EeUnitsTurnIn,
    sim_world: &crate::World,
) -> (f32, f32) {
    let step = c.t.tick_seconds;
    let current = heading(location);
    let EeUnitsTurnIn { rate, accel, max, .. } = input;
    let t = physics::spin_down(rate, current, step, accel, max);
    if c.h.noting() {
        let words = [bits(step), bits(accel), bits(max), bits(rate), bits(current), bits(t.rate), bits(t.heading)];
        c.note(NOTE_SPIN_DOWN, u, &words, sim_world);
    }
    (t.rate, t.heading)
}

fn pitch_in(c: &mut Ctx, u: EeUnitsPmUnit, naval: bool, sim_world: &crate::World) -> EeUnitsPitchIn {
    let (Rates { accel, max, inverse_accel }, rate) = if naval {
        let class = c.h.class(u.obj, sim_world);
        let rates = Rates { accel: class.angular_acceleration, max: class.max_angular_velocity, inverse_accel: 0. };
        (rates, rd!(sim_world, c, u, angular_velocity).pitch)
    } else {
        let sample = c.h.motion(u.obj, sim_world);
        (sample.angular, sample.angular_velocity.pitch)
    };
    EeUnitsPitchIn {
        tick_seconds: c.t.tick_seconds,
        ticks_per_second: c.t.ticks_per_second,
        accel,
        max,
        inverse_accel,
        rate,
        naval: u8::from(naval),
    }
}

/// `EEPMPitchMode` (the base's or, `naval`, `EEPMNaval`'s).
fn pitch_mode_with(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    naval: bool,
    rate: f32,
    angle: f32,
    sim_world: &crate::World,
) -> MotionMode {
    let i = pitch_in(c, u, naval, sim_world);
    let mode = physics::pitch_mode(&i, rate, angle);
    if c.h.noting() {
        let words = [
            u32::from(i.naval),
            bits(i.tick_seconds),
            bits(i.ticks_per_second),
            bits(i.accel),
            bits(i.inverse_accel),
            bits(rate),
            bits(angle),
            mode as u32,
        ];
        c.note(NOTE_PITCH_MODE, u, &words, sim_world);
    }
    mode
}

/// `EEPMApproachPitch`: (the new rate, the new pitch).
fn approach_pitch_with(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    naval: bool,
    mode: MotionMode,
    current: f32,
    target: f32,
    sim_world: &crate::World,
) -> (f32, f32) {
    let i = pitch_in(c, u, naval, sim_world);
    let t = physics::approach_pitch(&i, current, target, mode);
    if c.h.noting() {
        let words = [
            u32::from(i.naval),
            bits(i.tick_seconds),
            bits(i.accel),
            bits(i.max),
            bits(i.rate),
            bits(current),
            bits(target),
            mode as u32,
            bits(t.rate),
            bits(t.heading),
        ];
        c.note(NOTE_APPROACH_PITCH, u, &words, sim_world);
    }
    (t.rate, t.heading)
}

/// `PitchTowardSlope`: (the pitch rate, the pitch) toward the slope from `from` to `to`.
pub(crate) fn pitch_toward_slope(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    from: Ge3DPoint,
    to: Ge3DPoint,
    distance: f32,
    sim_world: &crate::World,
) -> (f32, f32) {
    let location = c.h.location(u.obj, sim_world);
    let angle = um_arccos(-forward(&location).z) - HALF_PI;
    if distance > 0.0 {
        let target = um_arccos(-((to.z - from.z) / distance)) - HALF_PI;
        approach_pitch(c, k, u, angle, target, sim_world)
    } else {
        (0.0, angle)
    }
}

/// `EEPMAccelerate`: the speed after the mode.
pub(crate) fn accelerate_with(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    speed: f32,
    max_speed: f32,
    accel: f32,
    distance: f32,
    mode: MotionMode,
    sim_world: &crate::World,
) -> f32 {
    let i = EeUnitsSpeedIn {
        tick_seconds: c.t.tick_seconds,
        speed,
        max_speed,
        accel,
        waypoints: c.h.waypoint_leg(u.obj, sim_world).map_or(0, |l| l.count),
        ..Default::default()
    };
    let result = physics::accelerate(&i, distance, mode);
    if c.h.noting() {
        let words = [
            bits(i.tick_seconds),
            bits(speed),
            bits(max_speed),
            bits(accel),
            i.waypoints as u32,
            bits(distance),
            mode as u32,
            bits(result),
        ];
        c.note(NOTE_ACCELERATE, u, &words, sim_world);
    }
    result
}

/// `EEPMSpeedMode` (`helicopter`: `EEPMHelicopter::SpeedMode`).
pub(crate) fn speed_mode_with(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    helicopter: bool,
    distance: f32,
    turn: f32,
    sim_world: &crate::World,
) -> MotionMode {
    let input = c.h.speed_input(u.obj, helicopter, sim_world);
    speed_mode_for(c, u, helicopter, distance, turn, input, sim_world)
}

fn speed_mode_for(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    helicopter: bool,
    distance: f32,
    turn: f32,
    mut i: EeUnitsSpeedIn,
    sim_world: &crate::World,
) -> MotionMode {
    i.tick_seconds = c.t.tick_seconds;
    i.ticks_per_second = c.t.ticks_per_second;
    if !helicopter && i.slope_penalty < 1.0 {
        let location = c.h.location(u.obj, sim_world);
        i.terrain_pitch = c.h.terrain_slopes(&location, true, false, sim_world).0;
    }
    let mode = physics::speed_mode(&i, distance, turn, helicopter);
    if c.h.noting() {
        let words = [
            u32::from(helicopter),
            bits(i.tick_seconds),
            bits(i.ticks_per_second),
            bits(i.speed),
            bits(i.max_speed),
            bits(i.accel),
            bits(i.inverse_accel),
            bits(i.yaw_rate),
            bits(i.slope_penalty),
            i.waypoints as u32,
            bits(if i.waypoints >= 2 { i.path_length } else { distance }),
            bits(i.terrain_pitch),
            bits(distance),
            bits(turn),
            mode as u32,
        ];
        c.note(NOTE_SPEED_MODE, u, &words, sim_world);
    }
    mode
}

/// A helicopter caps a push by current speed, other models use group-adjusted top speed.
#[derive(Clone, Copy)]
pub enum PushLimit {
    Current,
    Maximum,
}

pub(super) type PushMotion = (crate::units::motion::EeUnitsPushIn, crate::units::motion::EeUnitsPush);

impl crate::units::step::UnitStep<'_> {
    pub(super) fn push_motion(
        self,
        limit: PushLimit,
        tick: &EeUnitsPmTick,
    ) -> (crate::units::motion::EeUnitsPushIn, crate::units::motion::EeUnitsPush) {
        let mut input = crate::units::motion::EeUnitsPushIn {
            period: tick.collision_period,
            tick_seconds: tick.tick_seconds,
            ..Default::default()
        };
        if let Some(u) = self.key.and_then(|k| self.world.units().get(k)) {
            input.max_velocity = match limit {
                PushLimit::Current => u.complex.velocity,
                PushLimit::Maximum => crate::units::pm_flight::rates_in(self.world, u).linear.max,
            };
            input.loc_x = u.physical_model.location.x();
            input.loc_y = u.physical_model.location.y();
            input.push_x = u.complex.push_velocity_x;
            input.push_y = u.complex.push_velocity_y;
        }
        (input, input.motion())
    }

    pub(super) fn level_roll(&mut self, before: f32, elapsed: f32) -> f32 {
        let roll = crate::units::motion::roll_decay(before, elapsed);
        if let Some(u) = self.key.and_then(|k| self.world.units_mut().get_mut(k)) {
            u.complex.roll = roll;
            return roll;
        }
        0.
    }
}

/// `EEPMPush`: the collision push's arithmetic (motion.rs) with its USST note.
fn push_step(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    (input, p): PushMotion,
    sim_world: &crate::World,
) -> crate::units::motion::EeUnitsPush {
    if c.h.noting() {
        let mut words = [
            bits(input.push_x),
            bits(input.push_y),
            input.period,
            bits(input.max_velocity),
            bits(input.tick_seconds),
            bits(input.loc_x),
            bits(input.loc_y),
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        if p.moving != 0 {
            words[7] = 1;
            words[8] = u32::from(p.dy + p.dx > MOVE_DISTANCE);
            words[9] = bits(p.dx);
            words[10] = bits(p.dy);
            words[11] = bits(p.x);
            words[12] = bits(p.y);
        }
        c.note(NOTE_PUSH, u, &words, sim_world);
    }
    p
}

// ---- the base model's bodies

#[derive(Clone, Copy)]
pub enum PushKind {
    Base { time: f32, past_move: bool, on_ground: bool },
    Helicopter,
    Submerged,
}

#[derive(Clone, Copy)]
pub struct PushMove {
    pub xy: [f32; 2],
    pub elapsed: f32,
    pub kind: PushKind,
}

#[derive(Default)]
pub struct PushResult {
    pub point: Option<Ge3DPoint>,
    pub stopped: bool,
}

#[derive(PartialEq, Debug)]
pub(super) enum PushAnimation {
    StartShuffle,
    Stopped,
    Continue,
}

impl PushMove {
    pub(super) fn apply(self, cx: &mut EeUnitsComplexUnitFields, idle: bool, inner_sphere: f32) -> PushAnimation {
        let radius = match self.kind {
            PushKind::Helicopter => inner_sphere,
            _ => cx.collision_radius,
        };
        if cx.current_physics_action == 5 && radius >= MINIMUM_SPEED {
            cx.angular_velocity = GeOrientation::default();
        }
        let PushKind::Base { time, past_move, .. } = self.kind else {
            cx.collision_resolution_count += self.elapsed;
            return PushAnimation::Continue;
        };
        cx.collision_resolution_count = time;
        if !matches!(cx.current_physics_action, 0 | 5) {
            if !past_move {
                return PushAnimation::Stopped;
            }
            if idle && matches!(cx.animation, 0 | 7 | 8) {
                return PushAnimation::StartShuffle;
            }
            if cx.animation == 0xd && cx.is_animation_paused {
                cx.is_animation_paused = false;
            }
        }
        PushAnimation::Continue
    }
}

pub(super) fn finish_push(cx: &mut EeUnitsComplexUnitFields, frame: Option<u32>, elapsed: f32) {
    if let Some(time) = frame {
        cx.is_animation_paused = false;
        cx.animation_time = time;
    }
    cx.collision_resolution_count = elapsed + cx.collision_resolution_count;
}

impl super::step::UnitStep<'_> {
    /// Return None only when an animation change is needed. After that
    /// callback, resume from the new model without resetting the timer.
    #[cfg(not(test))]
    pub(super) fn apply_push(&mut self, push: PushMove, shuffled: bool) -> Option<PushResult> {
        let mut stopped = false;
        if !shuffled {
            if let Some((row, class)) = super::rec::unit_and_class_in(self.world, self.handle) {
                let action = row.complex.current_physics_action;
                let idle = matches!(push.kind, PushKind::Base { past_move: true, .. })
                    && !matches!(action, 0 | 5)
                    && crate::world::UnitView::from_world_handle(self.world, self.handle)
                        .is_some_and(|v| v.command_type() == ACTION_IDLE);
                let sphere = class.map_or(0., |c| c.fields.inner_collision_sphere);
                let row = self.world.units_mut().get_by_handle_mut(self.handle).expect("resolved pushed unit");
                match push.apply(&mut row.complex, idle, sphere) {
                    PushAnimation::StartShuffle => return None,
                    PushAnimation::Stopped => stopped = true,
                    PushAnimation::Continue => {}
                }
            }
        }
        let point = match push.kind {
            PushKind::Base { on_ground, .. } => self
                .finish_push(shuffled, push.elapsed, on_ground)
                .filter(|_| !super::pm_host::is_swimming_in(self.world, self.unit())),
            PushKind::Submerged => {
                self.key.and_then(|id| self.world.units().get(id)).map(|row| position(&row.physical_model.location))
            }
            PushKind::Helicopter => None,
        };
        if let (PushKind::Base { .. }, Some(at)) = (push.kind, point) {
            if !self.world.has_outputs() {
                super::cu_more::place_on_ground(self.world, self.handle, [at.x, at.y, at.z]);
                return Some(PushResult { point: None, stopped });
            }
        }
        Some(PushResult { point, stopped })
    }

    pub(super) fn finish_push(&mut self, started_shuffle: bool, elapsed: f32, on_ground: bool) -> Option<Ge3DPoint> {
        let Some(key) = self.key else { return on_ground.then(|| position(&GeTransformation::default())) };
        let frame = started_shuffle.then(|| {
            let model = super::cu_body::AnimationModel::read(self.world, self.handle);
            self.world.graphics().fields(model.handle).map_or(0, |g| g.frame_times[13] as u32)
        });
        if let Some(u) = self.world.units_mut().get_mut(key) {
            finish_push(&mut u.complex, frame, elapsed);
        }
        if !on_ground {
            return None;
        }
        Some(position(&self.world.units().get(key).map(|u| u.physical_model.location).unwrap_or_default()))
    }
}

/// `EEPhysicsModel::Move` (`on_ground`; `MoveByPush(unit, false)` is EEPMNaval's and EEPMSpaceship's copy): the
/// collision push applied onto a tile the unit can stand on, the idle shuffle started or stopped, the push cleared.
fn move_by_push(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    on_ground: bool,
    p: crate::units::motion::EeUnitsPush,
    sim_world: &mut crate::World,
) {
    let stopped;
    if p.moving != 0 {
        let ty = floor(p.y);
        let tx = floor(p.x);
        let mut free = c.h.can_stand_on(u.obj, tx, ty, sim_world);
        let (_, ux, uy) = c.h.rts_summary(u.obj, sim_world);
        if free
            && (ux as i64 - tx as i64).abs() == 1
            && (uy as i64 - ty as i64).abs() == 1
            && !c.h.can_stand_on(u.obj, tx, uy, sim_world)
            && !c.h.can_stand_on(u.obj, ux, ty, sim_world)
        {
            free = false;
        }
        if free {
            let (mut time, delay) = read_cx(c, u, |cx| (cx.collision_resolution_count, cx.f24c), sim_world);
            let (_, tile_x, tile_y) = c.h.rts_summary(u.obj, sim_world);
            if (tx != tile_x || ty != tile_y) && time == 0.0 && delay != 0.0 {
                time = c.t.tick_time + delay;
            }
            let result = c.h.push_to(
                u.obj,
                PushMove {
                    xy: [p.x, p.y],
                    elapsed: c.t.tick_time,
                    kind: PushKind::Base { time, past_move: p.past_move != 0, on_ground },
                },
                sim_world,
            );
            stopped = result.stopped;
            if let Some(at) = result.point {
                c.h.place_on_ground(u.obj, at, sim_world);
            }
            c.h.refresh_transformation(u.obj, sim_world);
        } else {
            // A rejected lateral move never reaches finish_push. Keep
            // advancing the ship's recovery timer when pinned by terrain.
            if !on_ground {
                let elapsed = c.t.tick_time;
                write_cx(c, u, |cx| cx.collision_resolution_count += elapsed, sim_world);
            }
            stopped = true;
        }
    } else {
        stopped = true;
    }
    if stopped && c.h.idle_shuffle(u.obj, sim_world) {
        c.h.set_animation(u.obj, 7, -1, true, sim_world);
    }
}

#[derive(Debug, PartialEq)]
pub enum AfterMotion {
    Roll { before: f32, after: f32 },
    Done,
    StopShuffle,
    Resolve,
}

/// The stationary melee attack exemption must use the current goal after
/// the roll note. A non-collidable unit never stops the idle shuffle here.
pub(super) fn collision_outcome(
    cx: &EeUnitsComplexUnitFields,
    contacts: bool,
    speed: f32,
    yaw: f32,
    attacking: impl FnOnce() -> bool,
    idle: impl FnOnce() -> bool,
) -> (AfterMotion, bool) {
    let collidable = cx.is_collidable != 0;
    if cx.collision_resolution_count == 0. && !(collidable && contacts) {
        return (AfterMotion::Done, false);
    }
    if collidable {
        if !linear_rest(cx, speed) || yaw != 0. || attacking() {
            return (AfterMotion::Resolve, false);
        }
        if cx.animation == 0xd && idle() {
            return (AfterMotion::StopShuffle, true);
        }
    }
    (AfterMotion::Done, true)
}

impl super::step::UnitStep<'_> {
    pub(super) fn after_motion(&mut self, roll_elapsed: Option<f32>) -> AfterMotion {
        let Some(unit) = self.key.and_then(|id| self.world.units().get(id)) else { return AfterMotion::Done };
        let class = unit.unit.unit_class.and_then(|id| self.world.class(id));
        let cx = &unit.complex;
        let before = cx.roll;
        if let Some(elapsed) = roll_elapsed.filter(|_| before != 0.) {
            return AfterMotion::Roll { before, after: self.level_roll(before, elapsed) };
        }
        let (action, clear) = collision_outcome(
            cx,
            !unit.contacts().is_empty(),
            class.map_or(0., |c| c.fields.max_velocity),
            cx.angular_velocity.yaw,
            || {
                class.is_some_and(|c| c.fields.is_melee)
                    && cx.goal_state.is_some_and(|id| {
                        super::goal_obj::goal_kind_at_in(self.world, id) == Some(EEUnitGoalKind::kGoalAttackUnit)
                    })
            },
            || {
                crate::world::UnitView::from_world_handle(self.world, self.handle)
                    .is_some_and(|v| v.command_type() == ACTION_IDLE)
            },
        );
        // Zero velocity between attempts is normal when a route is blocked.
        // Keep the wait accumulated for the AI until it can request a detour.
        let waiting = cx.current_physics_action == 0
            && cx.collision_state != 0
            && unit.waypoints.as_deref().is_some_and(|path| !path.is_empty());
        if clear && !waiting {
            if let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
                unit.complex.collision_resolution_count = 0.;
            }
        }
        action
    }
}

impl super::step::UnitStep<'_> {
    /// The step's original recorder decides whether a roll note is due.
    /// With no observer, continue to contacts without leaving the unit.
    pub(super) fn contacts(&mut self, elapsed: Option<f32>, noting: bool) -> AfterMotion {
        let result = self.after_motion(elapsed);
        if matches!(result, AfterMotion::Roll { .. }) && !noting && !self.world.has_outputs() {
            self.after_motion(None)
        } else {
            result
        }
    }
}

pub(super) enum CollisionResume {
    Recheck,
    Push(PushLimit),
    Done,
}

impl AfterMotion {
    /// A roll note requires a new contact check. Collisions can change the
    /// moving unit, so sample the push only after those callbacks return.
    pub(super) fn apply(self, c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) -> CollisionResume {
        match self {
            Self::Roll { before, after } => {
                c.note(NOTE_ROLL, u, &[bits(before), bits(c.t.tick_seconds), bits(after)], sim_world);
                return CollisionResume::Recheck;
            }
            Self::Done => {}
            Self::StopShuffle => c.h.set_animation(u.obj, 7, -1, true, sim_world),
            Self::Resolve => {
                collide(c, k, u, sim_world);
                return match k {
                    Kind::Helicopter => CollisionResume::Push(PushLimit::Current),
                    Kind::Land
                    | Kind::Hovercraft
                    | Kind::Naval
                    | Kind::Spaceship
                    | Kind::SubmergedNaval
                    | Kind::SeaAnimal => CollisionResume::Push(PushLimit::Maximum),
                    Kind::Airplane | Kind::AirAnimal | Kind::Projectile | Kind::Missile | Kind::Building => {
                        CollisionResume::Done
                    }
                };
            }
        }
        CollisionResume::Done
    }
}

/// `EEPhysicsModel::Collide`: the unit pushed against each unit it touches (`PushMoving` for two large mobile units,
/// else `Push`) until one is handled; closed gates and citizens working elsewhere skipped.
pub(crate) fn collide_base(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let (radius, contacts) = c.h.contact_snapshot(u.obj, sim_world);
    let mut rest = &contacts[..];
    while let [other, after @ ..] = rest {
        if Contact::run(c, u.obj, *other, ContactStage::Walk(k, radius), sim_world) {
            return;
        }
        // The contact can move any of the units, so look at the rest only now.
        rest = c.h.next_contacts(u.obj, after, sim_world);
    }
}

/// A copy of a unit's contacts for one collision pass. A few of them, the usual case, need no memory of their own.
pub enum ContactList {
    /// The first so many are the contacts. The others only fill the array.
    Few([UnitHandle; 8], usize),
    Many(Vec<UnitHandle>),
}

impl From<&[UnitHandle]> for ContactList {
    fn from(contacts: &[UnitHandle]) -> Self {
        // An empty vector has no memory of its own either.
        let Some(&first) = contacts.first() else { return Self::Many(Vec::new()) };
        let mut few = [first; 8];
        match few.get_mut(..contacts.len()) {
            Some(place) => {
                place.copy_from_slice(contacts);
                Self::Few(few, contacts.len())
            }
            None => Self::Many(contacts.to_vec()),
        }
    }
}

impl std::ops::Deref for ContactList {
    type Target = [UnitHandle];

    fn deref(&self) -> &[UnitHandle] {
        match self {
            Self::Few(contacts, count) => &contacts[..*count],
            Self::Many(contacts) => contacts,
        }
    }
}

/// A collision uses a single arena borrow until a blocker destructor, goal
/// lookup or hit can reenter. Only handles and computed geometry cross a pause.
#[derive(Clone, Copy)]
pub struct Contact {
    pub(super) u: UnitHandle,
    pub(super) o: UnitHandle,
    pub(super) tick: EeUnitsPmTick,
}

pub enum ContactStage {
    Walk(Kind, f32),
    Moving(Kind),
    Direct,
    Yield(YieldMotion),
    Melee(Overlap, Option<Ge3DPoint>),
}

pub enum ContactResult {
    Done(bool),
    Block(Blocked, YieldMotion),
    Aim(Overlap),
    Trample,
}

pub(super) enum ContactEdit {
    Other { dx: f32, dy: f32, stop: bool, tie: Option<f32> },
    Follow(f32),
    Pass { dx: f32, dy: f32, limit: f32, naval: bool },
    Yield(YieldMotion),
    Overlap(Overlap, Option<Ge3DPoint>),
}

pub struct YieldMotion {
    naval: bool,
    slow: f32,
    t: f32,
    sign: f32,
    direction: GeVector,
    gave_up: bool,
}

pub struct Overlap {
    stop: bool,
    radius: f32,
    other_radius: f32,
    distance_squared: f32,
    move_x: f32,
    move_y: f32,
    movable: bool,
    friendly: bool,
}

impl Overlap {
    /// Whether two units are too far from each other on the ground to push.
    fn apart(at: &GeTransformation, other: &GeTransformation, reach: f32) -> bool {
        let dx = at.x() - other.x();
        let dy = at.y() - other.y();
        dy * dy + dx * dx > reach * reach
    }
}

/// Record access limited to the lifetime of a borrowed contact. The mock
/// uses the same collision maths over its own boxed unit fields.
pub(super) trait CollisionUnits {
    fn body(&mut self, unit: UnitHandle) -> Option<&mut EeUnitsComplexUnitFields>;
    fn priority(&mut self, unit: UnitHandle) -> (f32, u32);
    fn pose(&mut self, unit: UnitHandle) -> GeTransformation;
    fn max_speed(&mut self, unit: UnitHandle) -> f32;
    fn inspected_goal(&mut self, unit: UnitHandle) -> MotionGoal;
    fn tile_size(&mut self, unit: UnitHandle) -> i32;
}

/// The world during one contact, with both units already resolved.
pub(super) struct ContactUnits<'w> {
    pub world: &'w mut crate::World,
    pub pair: [UnitRef; 2],
}

impl ContactUnits<'_> {
    fn id(&self, unit: UnitHandle) -> Option<crate::ids::UnitId> {
        self.pair.iter().find(|row| row.handle == Some(unit))?.id
    }

    fn row(&self, unit: UnitHandle) -> Option<&crate::world::Unit> {
        self.world.units().get(self.id(unit)?)
    }
}

impl CollisionUnits for ContactUnits<'_> {
    fn body(&mut self, unit: UnitHandle) -> Option<&mut EeUnitsComplexUnitFields> {
        let id = self.id(unit)?;
        Some(&mut self.world.units_mut().get_mut(id)?.complex)
    }
    fn priority(&mut self, unit: UnitHandle) -> (f32, u32) {
        self.row(unit)
            .map(|r| (RouteLeg::read(r).map_or(0., |l| l.remaining), r.rts.unit_id as u32))
            .unwrap_or_default()
    }
    fn pose(&mut self, unit: UnitHandle) -> GeTransformation {
        self.row(unit).map(|r| r.physical_model.location).unwrap_or_default()
    }
    fn max_speed(&mut self, unit: UnitHandle) -> f32 {
        self.row(unit).map_or(0., |r| super::pm_flight::rates_in(self.world, r).linear.max)
    }
    fn inspected_goal(&mut self, unit: UnitHandle) -> MotionGoal {
        let unit = UnitRef { handle: Some(unit), id: self.id(unit) };
        let target = super::unit_queries::UnitQueries { unit, class: None }.resolve(self.world);
        MotionGoal::read(target, MotionAim::Inspect).0
    }
    fn tile_size(&mut self, unit: UnitHandle) -> i32 {
        let class = self.row(unit).and_then(|u| self.world.class(u.unit.unit_class?));
        class.map_or(0, |c| c.fields.tile_size as i32)
    }
}

impl Contact {
    fn run(c: &mut Ctx, u: UnitHandle, o: UnitHandle, mut stage: ContactStage, sim_world: &mut crate::World) -> bool {
        let pair = Self { u, o, tick: c.t };
        loop {
            stage = match c.h.resolve_contact(pair, stage, sim_world) {
                ContactResult::Done(gave_up) => return gave_up,
                ContactResult::Block(reason, next) => {
                    c.h.blocked(u, reason, sim_world);
                    ContactStage::Yield(next)
                }
                ContactResult::Aim(geometry) => {
                    let goal = c.h.sample_goal(u, MotionAim::Melee, sim_world);
                    ContactStage::Melee(
                        geometry,
                        (goal.kind == Some(EEUnitGoalKind::kGoalAttackUnit)).then_some(goal.location),
                    )
                }
                ContactResult::Trample => {
                    c.h.trample(u, o, sim_world);
                    return false;
                }
            };
        }
    }

    /// Misses, rejected contacts and callback requests are read-only. Leave
    /// pending outputs queued until an actual edit or a callback takes place.
    pub(super) fn prepare(
        self,
        stage: ContactStage,
        inputs: impl FnOnce(PushSource) -> Option<PushInputs>,
    ) -> std::ops::ControlFlow<ContactResult, ContactEdit> {
        let source = match stage {
            ContactStage::Walk(..) => PushSource::Contact,
            ContactStage::Moving(_) | ContactStage::Direct => PushSource::Direct,
            ContactStage::Yield(next) => return Continue(ContactEdit::Yield(next)),
            ContactStage::Melee(geometry, goal) => return Continue(ContactEdit::Overlap(geometry, goal)),
        };
        let Some(pair) = inputs(source) else { return Break(ContactResult::Done(false)) };
        let kind = match stage {
            ContactStage::Walk(kind, radius)
                if radius >= MINIMUM_SPEED && pair.other.radius >= MINIMUM_SPEED && pair.other.max_velocity > 0. =>
            {
                kind
            }
            ContactStage::Moving(kind) => kind,
            _ => return Self::push(pair),
        };
        self.moving(
            pair.motion,
            pair.other,
            matches!(kind, Kind::Naval | Kind::Spaceship),
            pair.friendly
                && (matches!(kind, Kind::Naval | Kind::SubmergedNaval | Kind::Spaceship)
                    || (kind == Kind::Land
                        && (pair.motion.state == 1
                            || (pair.motion.velocity > 0.
                                && pair.motion.velocity < pair.motion.max_velocity * 0.25
                                && pair.other.velocity == 0.)))),
        )
    }
}

impl Contact {
    pub(super) fn apply(self, arena: &mut impl CollisionUnits, edit: ContactEdit) -> ContactResult {
        let Self { u, o, .. } = self;
        match edit {
            ContactEdit::Pass { dx, dy, limit, naval } => {
                if let Some(cx) = arena.body(u) {
                    add_push(cx, dx, dy);
                    if cx.velocity > limit {
                        apply_velocity(cx, limit);
                    }
                    // Surface ships and spacecraft charge the combined push
                    // once in move_by_push, regardless of fleet density.
                    if !naval {
                        cx.collision_resolution_count += self.tick.tick_time;
                    }
                }
                ContactResult::Done(false)
            }
            ContactEdit::Follow(speed) => {
                if let Some(cx) = arena.body(u) {
                    apply_velocity(cx, speed);
                }
                ContactResult::Done(false)
            }
            ContactEdit::Yield(next) => self.yield_motion(arena, next),
            ContactEdit::Overlap(geometry, goal) => self.overlap(arena, geometry, goal),
            ContactEdit::Other { dx, dy, stop, tie } => {
                if let Some(speed) = tie {
                    let (other_left, other_id) = arena.priority(o);
                    let (left, id) = arena.priority(u);
                    if left > other_left || (other_left == left && other_id < id) {
                        if let Some(cx) = arena.body(u) {
                            apply_velocity(cx, speed);
                            cx.collision_resolution_count = 0.;
                        }
                    }
                }
                if let Some(cx) = arena.body(o) {
                    if stop {
                        stop_motion(cx);
                    }
                    add_push(cx, dx, dy);
                }
                ContactResult::Done(false)
            }
        }
    }
}

/// The C++'s `GE3DLine::IntersectsIn2D(other, t, otherT)`: the parameters written only on a crossing.
pub(crate) fn intersect_2d(a: &Ge3DLine, b: &Ge3DLine, t: &mut f32, ot: &mut f32) -> bool {
    match a.intersects_in_2d(b) {
        Some((x, y)) => {
            *t = x;
            *ot = y;
            true
        }
        None => false,
    }
}

impl Contact {
    /// PushMoving uses the same crossing geometry for naval and ground units.
    /// Ships use a wider approach corridor and temporary push immunity.
    fn moving(
        self,
        own: CollisionMotion,
        other: CollisionMotion,
        naval: bool,
        avoid_friendly: bool,
    ) -> std::ops::ControlFlow<ContactResult, ContactEdit> {
        let Self { o, tick, .. } = self;
        let speed = own.radius;
        let other_speed = other.radius;
        let mut slow = 0.75f32;
        let mut t = 0.0f32;
        let mut ot = 0.0f32;
        let mut sign = 1.0f32;
        let mut other_sign = 1.0f32;
        let location = own.location;
        let mut direction = forward(&location);
        let other_location = other.location;
        let mut other_direction = forward(&other_location);
        direction.normalize();
        other_direction.normalize();
        let alignment = direction.dot(other_direction).clamp(-1., 1.);
        // A stopped unit's heading says nothing about its course. Use its
        // actual position and relative velocity to avoid backing both ships
        // into each other. The terrain clip still checks the lateral push.
        if avoid_friendly && own.goal_kind == Some(EEUnitGoalKind::kGoalLocation) {
            let dx = other_location.x() - location.x();
            let dy = other_location.y() - location.y();
            let ahead = dx * direction.x + dy * direction.y;
            let side = dx * direction.y - dy * direction.x;
            let clearance = 0.5 * (own.radius + other.radius);
            let closing = dx * (direction.x * own.velocity - other_direction.x * other.velocity)
                + dy * (direction.y * own.velocity - other_direction.y * other.velocity);
            if own.velocity <= 0. || ahead <= 0. || closing <= 0. {
                return Break(ContactResult::Done(false));
            }
            if ahead >= clearance * 2. {
                return Break(ContactResult::Done(false));
            }
            if alignment > 0.98 && other.velocity >= own.max_velocity * 0.35 {
                return if side.abs() < clearance && own.velocity > other.velocity {
                    Continue(ContactEdit::Follow(other.velocity))
                } else {
                    Break(ContactResult::Done(false))
                };
            }
            if side.abs() < clearance {
                // Keep to the clear side. In a head-on tie both take their own right.
                let lateral = if side > 0.05 { -own.max_velocity } else { own.max_velocity };
                return Continue(ContactEdit::Pass {
                    naval,
                    dx: direction.y * lateral,
                    dy: -direction.x * lateral,
                    limit: own.max_velocity * 0.75,
                });
            }
            return Break(ContactResult::Done(false));
        }
        let mut angle = um_abs(um_arccos(alignment));
        while angle > PI {
            angle -= PI;
        }
        if angle > HALF_PI {
            angle = PI - angle;
        }
        direction.x = direction.x * speed;
        direction.y = direction.y * speed;
        direction.z = direction.z * speed;
        other_direction.x = other_direction.x * other_speed;
        other_direction.y = other_direction.y * other_speed;
        other_direction.z = other_direction.z * other_speed;
        let line = Ge3DLine { start: position(&location), direction };
        let other_line = Ge3DLine { start: position(&other_location), direction: other_direction };
        let crossing = intersect_2d(&line, &other_line, &mut t, &mut ot);
        let x = -other_direction.x;
        other_direction.x = other_direction.y;
        other_direction.y = x;
        let cross_line = Ge3DLine { start: other_line.start, direction: other_direction };
        let (mut cross_t, mut cross_ot) = (0.0f32, 0.0f32);
        let near = if intersect_2d(&line, &cross_line, &mut cross_t, &mut cross_ot)
            && um_abs(cross_ot) * other_speed <= if naval { 0.75 } else { 0.5 }
            && ((cross_t > 0.0 && (naval || cross_t <= (other_speed + speed) * 0.5)) || own.velocity == 0.0)
            && angle <= FIVE_DEGREES
        {
            t = if cross_t > 0.0 { 0.5 } else { -0.5 };
            true
        } else {
            false
        };
        // A friendly ship moving ahead on the same course is a leader,
        // not a crossing obstacle. The normal yield impulse can push the
        // follower forward while repeatedly halving its cruising speed.
        if avoid_friendly
            && naval
            && near
            && alignment > 0.
            && own.velocity > 0.
            && other.velocity > 0.
            && own.state == 0
        {
            return if own.velocity > other.velocity {
                Continue(ContactEdit::Follow(other.velocity))
            } else {
                Break(ContactResult::Done(false))
            };
        }
        if crossing {
            if t > 0.0 && t < CONTACT_WINDOW {
                t = -t;
            }
            if ot > 0.0 && ot < CONTACT_WINDOW {
                ot = -ot;
            }
            sign = if t > 0.0 { -1.0 } else { 1.0 };
            other_sign = if ot > 0.0 { -1.0 } else { 1.0 };
            if t < 0.0 {
                t = -t;
            }
            if ot < 0.0 {
                ot = -ot;
            }
        }
        let close = if naval {
            near || (crossing && !(t >= 0.75 || ot >= 0.75))
        } else {
            near || (crossing && t < 0.75 && ot < 0.75)
        };
        if !close {
            return Break(ContactResult::Done(false));
        }
        let movable = if naval {
            (other.immune_until) < tick.game_time as u32 && other.goal_kind != Some(EEUnitGoalKind::kGoalAttackUnit)
        } else {
            other.max_velocity > 0.
        };
        if other_speed <= speed && !near && movable {
            let (dx, dy) = if naval {
                (
                    other.max_velocity * other_line.direction.x * other_sign,
                    other.max_velocity * (other_line.direction.y * other_sign),
                )
            } else {
                (
                    other.max_velocity * (1.25 - t) * other_line.direction.x * other_sign,
                    other.max_velocity * (1.25 - t) * other_line.direction.y * other_sign,
                )
            };
            let tie = (!naval && own.velocity > 0. && other.velocity > 0. && other_speed == speed)
                .then_some(own.velocity * 0.25);
            return Continue(ContactEdit::Other { dx, dy, tie, stop: naval && other_sign < 0. && ot > t });
        }
        let mut blocked = None;
        if own.velocity > 0. && near {
            if own.state == 2 {
                blocked = Some(Blocked::GiveUp);
            } else if own.state == 0 && other.velocity == 0. {
                blocked = Some(Blocked::Contact(o));
            } else {
                let v = own.velocity;
                slow = (if v < t { t } else { v }) - 0.5;
            }
        }
        let next = YieldMotion {
            naval,
            slow,
            t,
            sign,
            direction: line.direction,
            gave_up: matches!(blocked, Some(Blocked::GiveUp)),
        };
        match blocked {
            Some(reason) => Break(ContactResult::Block(reason, next)),
            None => Continue(ContactEdit::Yield(next)),
        }
    }

    fn yield_motion(self, arena: &mut impl CollisionUnits, next: YieldMotion) -> ContactResult {
        let Self { u, o, tick } = self;
        let YieldMotion { naval, slow, t, sign, direction, gave_up } = next;
        let stationary = |cx: &mut EeUnitsComplexUnitFields| cx.velocity == 0. && cx.angular_velocity.yaw == 0.;
        let rest = naval && arena.body(u).is_none_or(stationary) && arena.body(o).is_none_or(stationary);
        let max = if rest { 0. } else { arena.max_speed(u) };
        if let Some(cx) = arena.body(u) {
            if rest {
                cx.push_velocity_x = TURN_EPSILON;
                cx.push_velocity_y = TURN_EPSILON;
                cx.push_immune_until = tick.game_time.wrapping_add(5000) as u32;
            } else {
                let scale = max * ((slow + 0.5) - t);
                add_push(cx, scale * direction.x * sign, scale * direction.y * sign);
                if naval && sign < 0. {
                    stop_motion(cx);
                }
            }
            if slow > 0. {
                let v = cx.velocity * 0.5;
                apply_velocity(cx, v);
            } else {
                apply_velocity(cx, 0.);
                cx.collision_resolution_count += tick.tick_time;
            }
        }
        if !naval {
            if let Some(cx) = arena.body(o) {
                nudge_stationary(cx);
            }
        }
        ContactResult::Done(gave_up)
    }
}

/// Blocker ownership changes before the collision response. A contact
/// only records the blocker. A blocked waypoint also ends the current step.
#[derive(Clone, Copy)]
pub enum Blocked {
    Contact(UnitHandle),
    Waypoint(UnitHandle),
    GiveUp,
}

impl Blocked {
    pub(super) fn target(self) -> Option<UnitHandle> {
        match self {
            Self::Waypoint(target) | Self::Contact(target) => Some(target),
            Self::GiveUp => None,
        }
    }

    pub(super) fn stop(self, cx: &mut EeUnitsComplexUnitFields) {
        match self {
            Self::Contact(_) => {}
            Self::Waypoint(_) => cx.collision_state = 2,
            Self::GiveUp => {
                cx.collision_resolution_count = 0.;
                apply_velocity(cx, 0.);
                cx.current_physics_action = 6;
            }
        }
    }
}

pub(super) enum BlockerPhase {
    Begin,
    Publish(super::cu_world::PendingLink),
    Stop,
    Cleared,
    Choose,
}

pub(super) enum BlockerCall {
    Outputs,
    ClearGoals,
}

pub(super) struct BlockerChange {
    pub unit: UnitHandle,
    pub reason: Blocked,
    pub phase: BlockerPhase,
}

impl BlockerChange {
    /// The previous blocker's destructor observes the old link and state.
    /// Clearing the queue can change the active gather target, so inspect
    /// it only after that callback and the collision reset have completed.
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
    ) -> std::ops::ControlFlow<Option<i32>, super::cu_transition::Pause<Option<i32>, BlockerCall>> {
        use super::cu_records::{Link, LinkedUnit};
        use super::cu_transition::Pause;
        use super::cu_world::{LinkChange, PendingLink};
        use super::step::UnitStep;

        let unit = self.unit;
        let phase = std::mem::replace(&mut self.phase, BlockerPhase::Stop);
        let transfer = matches!(phase, BlockerPhase::Begin | BlockerPhase::Publish(_));
        match phase {
            BlockerPhase::Begin => {
                let previous = LinkedUnit::Blocking.get(world, unit);
                let change = LinkChange { previous, next: self.reason.target(), link: Link::BlockingUnit };
                if let Some((pending, last)) = PendingLink::begin(UnitStep::for_tick(world, unit), change) {
                    self.phase = BlockerPhase::Publish(pending);
                    return Continue(Pause::Release(last));
                }
            }
            BlockerPhase::Publish(link) => {
                link.finish(UnitStep::for_tick(world, unit));
            }
            BlockerPhase::Stop => {}
            BlockerPhase::Cleared | BlockerPhase::Choose => {
                if matches!(phase, BlockerPhase::Cleared) {
                    if let Some(row) = super::rec::unit_mut_in(world, unit).filter(|r| r.complex.collision_state != 0) {
                        row.complex.collision_state = 0;
                        if world.has_outputs() {
                            self.phase = BlockerPhase::Choose;
                            return Continue(Pause::Call(BlockerCall::Outputs));
                        }
                    }
                }
                let target = super::unit_queries::UnitQueries { unit, class: None }.resolve(world);
                let wood = MotionGoal::read(target, MotionAim::AfterClear).0.wood;
                return Break(Some(if wood { ACTION_FIND_NEW_RESOURCE } else { ACTION_IDLE as i32 }));
            }
        }
        if matches!(self.reason, Blocked::Contact(_)) {
            return Break(None);
        }
        if transfer && world.has_outputs() {
            return Continue(Pause::Call(BlockerCall::Outputs));
        }
        if let Some(row) = super::rec::unit_mut_in(world, unit) {
            self.reason.stop(&mut row.complex);
        }
        if matches!(self.reason, Blocked::GiveUp) {
            self.phase = BlockerPhase::Cleared;
            Continue(Pause::Call(BlockerCall::ClearGoals))
        } else {
            Break(None)
        }
    }
}

/// Push a smaller overlapping unit aside. A successful trample still
/// permits further contacts.
pub(crate) fn push(c: &mut Ctx, u: EeUnitsPmUnit, o: EeUnitsPmUnit, sim_world: &mut crate::World) -> bool {
    Contact::run(c, u.obj, o.obj, ContactStage::Direct, sim_world)
}

impl Contact {
    fn push(pair: PushInputs) -> std::ops::ControlFlow<ContactResult, ContactEdit> {
        let PushInputs { motion: own, other, final_waypoint, friendly, other_reloading } = pair;
        let radius = own.radius;
        let other_radius = other.radius;
        let location = own.location;
        let other_location = other.location;
        let dx = location.x() - other_location.x();
        let dy = location.y() - other_location.y();
        let reach = (other_radius + radius) * 0.5;
        let reach_squared = reach * reach;
        if Overlap::apart(&location, &other_location, reach) {
            return Break(ContactResult::Done(false));
        }
        let mut x_squared = dx * dx;
        let mut y_squared = dy * dy;
        if x_squared == 0.0 && y_squared == 0.0 {
            x_squared = 0.1;
            y_squared = 0.1;
        }
        let distance_squared = y_squared + x_squared;
        let share = x_squared / distance_squared;
        let push = (reach_squared - distance_squared) * (radius / other_radius);
        let move_x = if dx < 0.0 { push * share } else { -(push * share) };
        let move_y = if dy < 0.0 { (1.0 - share) * push } else { -((1.0 - share) * push) };
        let stop = final_waypoint.is_some_and(|next| {
            let other_2d = Ge2DPoint { x: other_location.x(), y: other_location.y() };
            let next_2d = Ge2DPoint { x: next.x, y: next.y };
            let half = other_radius * 0.5;
            next_2d.distance_to_squared(other_2d) < half * half
        });
        let movable = !(other_radius > radius) && other.max_velocity > 0.;
        let geometry = Overlap { radius, other_radius, distance_squared, move_x, move_y, movable, friendly, stop };
        if movable
            && other_radius == radius
            && own.melee
            && friendly
            && !stop
            && own.velocity > 0.
            && other_reloading
            && other.goal_kind == Some(EEUnitGoalKind::kGoalAttackUnit)
        {
            return Break(ContactResult::Aim(geometry));
        }
        Continue(ContactEdit::Overlap(geometry, None))
    }

    fn overlap(self, arena: &mut impl CollisionUnits, geometry: Overlap, goal: Option<Ge3DPoint>) -> ContactResult {
        let Self { u, o, tick } = self;
        let Overlap { radius, other_radius, distance_squared, move_x, move_y, movable, friendly, stop } = geometry;
        if stop {
            if let Some(cx) = arena.body(u) {
                apply_velocity(cx, 0.);
                cx.collision_state = 8;
            }
        }
        if movable {
            if let Some(goal) = goal {
                let location = arena.pose(u);
                let here = position(&location);
                if here.distance_to_squared(goal) < radius + radius + 4.0 {
                    let other_location = arena.pose(o);
                    let there = position(&other_location);
                    let mut to_other = GeVector { x: there.x - here.x, y: there.y - here.y, z: there.z - here.z };
                    to_other.normalize();
                    let mut ahead = forward(&location);
                    ahead.normalize();
                    let speed = arena.body(u).map_or(0., |cx| cx.velocity);
                    ahead.x = speed * ahead.x;
                    ahead.y = speed * ahead.y;
                    ahead.z = speed * ahead.z;
                    let dot = to_other.x * ahead.x + to_other.z * ahead.z + to_other.y * ahead.y;
                    if dot > 0.0 {
                        let turn = rotation(um_arctan2(location.m[1][0], location.m[0][0]), 0.0, 0.0);
                        let velocity = turn.apply_vector(GeVector { x: 0.0, y: speed, z: 0.0 });
                        let scale = dot / (to_other.x * to_other.x + to_other.z * to_other.z + to_other.y * to_other.y);
                        if let Some(cx) = arena.body(u) {
                            cx.push_velocity_x -= velocity.x;
                            cx.push_velocity_y -= velocity.y;
                            cx.push_velocity_x -= to_other.x * scale;
                            cx.push_velocity_y -= to_other.y * scale;
                        }
                    }
                }
            }
            let mut other_move_x = move_x;
            let mut other_move_y = move_y;
            let goal = arena.inspected_goal(u);
            if goal.kind == Some(EEUnitGoalKind::kGoalAttackUnit) && goal.attack.unit == Some(o) {
                other_move_x = move_x * 0.25;
                other_move_y = move_y * 0.25;
            }
            if let Some(cx) = arena.body(o) {
                add_push(cx, other_move_x, other_move_y);
            }
        } else if let Some(cx) = arena.body(o) {
            nudge_stationary(cx);
        }
        let still = arena.body(o).is_none_or(|cx| cx.velocity == 0.);
        if still && (other_radius > radius || arena.max_speed(o) == 0.) {
            if let Some(cx) = arena.body(u) {
                cx.push_velocity_x -= move_x + move_x;
                cx.push_velocity_y -= move_y + move_y;
            }
        }
        if tick.detection_flags & 2 != 0
            && arena.body(u).is_some_and(|cx| cx.velocity > 0.)
            && still
            && arena.tile_size(o) == 1
            && other_radius < radius
            && distance_squared > tick.trample_min
            && !friendly
        {
            return ContactResult::Trample;
        }
        ContactResult::Done(false)
    }
}

/// One of `ClipStep`'s edge planes: a location on or below it is cut back along the move (to the plane, at most the
/// whole move) and nudged inside, then, still on or below it, slid along the plane's normal and nudged again.
fn clip_edge(plane: &Ge3DPlane, move_line: &mut Ge3DLine, io: &mut Ge3DPoint, sx: f32, sy: f32, restart: bool) -> bool {
    if !plane.is_point_on_or_below(*io) {
        return false;
    }
    let mut t = match move_line.intersects_plane(plane) {
        Some(v) if !(v > 0.0 || v < -1.0) => v,
        _ => -1.0,
    };
    *io = move_line.point_at(t);
    io.x = io.x + sx * EDGE_OFFSET;
    io.y = io.y + sy * EDGE_OFFSET;
    if plane.is_point_on_or_below(*io) {
        let edge_line = Ge3DLine { start: *io, direction: plane.normal };
        // a parallel normal leaves the parameter as it was (the C++'s ignored result)
        if let Some(v) = edge_line.intersects_plane(plane) {
            t = v;
        }
        *io = edge_line.point_at(t);
        io.x = io.x + sx * EDGE_OFFSET;
        io.y = io.y + sy * EDGE_OFFSET;
    }
    if restart {
        move_line.start = *io;
    }
    true
}

/// `EEPhysicsModel::ClipStep`: the new location kept on the map (a move off the map undone; one through the
/// terrain's edge planes cut back and slid inside); false when the move was changed.
pub(crate) fn clip_step_base(c: &mut Ctx, mv: GeVector, io: &mut Ge3DPoint, sim_world: &crate::World) -> bool {
    if mv.x == 0. && mv.y == 0. && mv.z == 0. {
        return true;
    }
    c.h.clip_to_map(mv, io, sim_world)
}

pub(super) fn undo_step(mv: GeVector, io: &mut Ge3DPoint) -> bool {
    *io = Ge3DLine { start: *io, direction: mv }.point_at(-1.);
    false
}

/// Grid membership comes from the active map. Only consult the published
/// terrain for moves that end on the active grid.
pub(super) fn clip_to_map(
    mv: GeVector,
    io: &mut Ge3DPoint,
    valid: impl Fn(i32, i32) -> bool,
    edges: impl FnOnce() -> [Ge3DPlane; 4],
) -> bool {
    let x = floor(io.x);
    let y = floor(io.y);
    let mut result = true;
    let mut move_line = Ge3DLine { start: *io, direction: mv };
    if valid(x, y) {
        let planes = edges();
        if !valid(x - 1, y - 1) {
            if clip_edge(&planes[0], &mut move_line, io, 1.0, 1.0, true) {
                result = false;
            }
        } else if !valid(x + 1, y + 1) && clip_edge(&planes[1], &mut move_line, io, -1.0, -1.0, true) {
            result = false;
        }
        if !valid(x - 1, y + 1) {
            if clip_edge(&planes[2], &mut move_line, io, 1.0, -1.0, false) {
                result = false;
            }
        } else if !valid(x + 1, y - 1) && clip_edge(&planes[3], &mut move_line, io, -1.0, 1.0, false) {
            result = false;
        }
    } else {
        return undo_step(mv, io);
    }

    result
}

// ---- the C++ entry points

impl EeUnitsPmTick {
    /// Read the game clock alongside the unit and collision period. The layout
    /// and clock are shared records, independent of the unit arena.
    pub(super) fn from_world(world: &crate::World) -> Self {
        let mut out = EeUnitsPmTick::default();
        if let Some(p) = world.unit_clock() {
            out.tick_seconds = p.tick_seconds;
            out.ticks_per_second = p.ticks_per_game_second;
            out.tick_time = p.tick_time;
            out.game_time = p.game_time;
        }
        out.detection_flags = world.collision_settings.flags();
        out.collision_period = world.collision_period;
        out.trample_min = super::pm_flight::trample_min(world);
        out.height_epsilon = 0.01; // kHeightEpsilon
        out
    }
}

/// Launches store the initial contact before any combat or tile callbacks.
/// The other models use the simulation clock from this same unit step.
pub(super) enum StepStart {
    Query(super::pm_flight::FlightQuery),
    ProjectileMotion(crate::combat::flight::EeCombatFlightIn),
    Flight(super::pm_flight::FlightRecord),
    Movement(EeUnitsPmTick),
    #[cfg(not(test))]
    Aircraft(EeUnitsPmTick, AircraftStart),
    #[cfg(not(test))]
    Contacts(EeUnitsPmTick, AfterMotion),
    #[cfg(not(test))]
    Push(EeUnitsPmTick, PushMotion),
    #[cfg(not(test))]
    Finish(EeUnitsPmTick, Option<GeTransformation>),
    #[cfg(not(test))]
    Pushed,
    Collapse(super::pm_ground::Collapse),
}

impl StepStart {
    pub(super) fn prepare(mut step: super::step::UnitStep<'_>, kind: Kind, action: u32) -> Self {
        use super::pm_flight::{FlightQuery, FlightRecord, FlightResume};
        match (kind, action) {
            (Kind::Projectile, 0) => {
                let input = step.launch_arc();
                if step.capture {
                    Self::Query(FlightQuery::Arc(input))
                } else {
                    Self::Flight(FlightResume::Launch(crate::combat::arc(&input)).finish(step))
                }
            }
            (Kind::Missile, 0) => {
                if step.begin_flight() > 0 {
                    Self::Flight(FlightRecord::missile(step, None))
                } else {
                    Self::Query(FlightQuery::Drop)
                }
            }
            (Kind::Projectile, 2) => Self::ProjectileMotion(step.projectile_motion()),
            (Kind::Building, 2) => Self::Collapse(super::pm_ground::Collapse::begin(step)),
            _ => Self::Movement(EeUnitsPmTick::from_world(step.world)),
        }
    }

    #[cfg(not(test))]
    fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitRef,
        origin: StepOrigin,
        recording: Option<&std::sync::Arc<crate::app::capture::Recording>>,
        sim_world: &mut crate::World,
    ) -> Option<PhysicsStep> {
        let mut host = super::pm_host::Game { owner, recording, unit, aircraft: None, ending: None };
        let obj = unit.handle?;
        let kind = origin.kind;
        match self {
            // Neither flight model has an AfterStep operation.
            Self::Query(query) => {
                return Some(PhysicsStep::Flight { resume: query.resolve(&mut host, obj, sim_world), origin })
            }
            Self::Collapse(part) => return Some(PhysicsStep::Collapse { origin, part: part.draw(owner, sim_world) }),
            Self::ProjectileMotion(input) => super::pm_flight::projectile_step2(&mut host, obj, input, sim_world),
            Self::Flight(record) => record.publish(&mut host, obj, sim_world),
            Self::Movement(t) if origin.aircraft().is_some() => {
                let unit = host.view(obj);
                let mut flight = AircraftStart::default();
                if origin.aircraft().is_some_and(|a| a.follow) {
                    flight = super::pm_air::follow_route(&mut Ctx { h: &mut host, t }, unit, sim_world);
                }
                return Some(PhysicsStep::Carrier { origin, tick: t, flight });
            }
            Self::Aircraft(t, flight) => {
                host.aircraft = Some(flight);
                let unit = host.view(obj);
                step_action(
                    &mut Ctx { h: &mut host, t },
                    kind,
                    unit,
                    origin.work.unwrap_or(ModelWork::Advance),
                    sim_world,
                );
            }
            Self::Movement(t) => {
                let unit = host.view(obj);
                let mut context = Ctx { h: &mut host, t };
                match origin.work {
                    Some(input) => step_action(&mut context, kind, unit, input, sim_world),
                    None => step0(&mut context, kind, unit, sim_world),
                }
                if let Some(end) = host.ending {
                    return Some(PhysicsStep::Finish { origin, tick: t, end });
                }
                if origin.work.is_some_and(|w| w.checks_contacts(kind)) {
                    return Some(PhysicsStep::After { origin, tick: t, roll: true });
                }
            }
            Self::Finish(t, pose) => {
                if let Some(pose) = pose {
                    host.set_transformation(obj, &pose, sim_world);
                }
                if origin.work.is_some_and(|w| w.checks_contacts(kind)) {
                    return Some(PhysicsStep::After { origin, tick: t, roll: true });
                }
            }
            Self::Pushed => {}
            Self::Contacts(t, outcome) => {
                let unit = host.view(obj);
                match outcome.apply(&mut Ctx { h: &mut host, t }, kind, unit, sim_world) {
                    CollisionResume::Recheck => return Some(PhysicsStep::After { origin, tick: t, roll: false }),
                    CollisionResume::Push(limit) => return Some(PhysicsStep::Push { origin, tick: t, limit }),
                    CollisionResume::Done => {}
                }
            }
            Self::Push(t, push) => {
                let unit = host.view(obj);
                move_unit(&mut Ctx { h: &mut host, t }, kind, unit, push, sim_world);
                return Some(PhysicsStep::Pushed(origin));
            }
        }
        None
    }
}

impl ModelWork {
    /// Complete a stop before folding the post-step state, in the same
    /// generation that selected the model and action.
    pub(super) fn finish_in(self, step: &mut super::step::UnitStep<'_>) -> bool {
        match self {
            Self::Done => true,
            Self::Stop => {
                if let Some(unit) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                    stop_motion(&mut unit.complex);
                }
                true
            }
            _ => false,
        }
    }
}

/// PMST belongs to the unit generation that began the step, even when
/// movement or a roll note changes the live unit before collision handling.
#[cfg(not(test))]
#[derive(Clone, Copy)]
struct StepOrigin {
    key: Option<crate::ids::UnitId>,
    kind: Kind,
    work: Option<ModelWork>,
    action: u32,
}

#[cfg(not(test))]
type StepResult = Option<std::ops::ControlFlow<super::pm_note::PmStepOut, (StepStart, StepOrigin)>>;

#[cfg(not(test))]
struct CarrierStep {
    follow: bool,
    animal: bool,
}

#[cfg(not(test))]
impl StepOrigin {
    fn aircraft(self) -> Option<CarrierStep> {
        if !matches!(self.kind, Kind::Airplane | Kind::AirAnimal) {
            return None;
        }
        let work = self.work.unwrap_or(ModelWork::Advance);
        let follow = match work {
            ModelWork::Advance | ModelWork::Brake => true,
            ModelWork::Turn | ModelWork::Fall => false,
            _ => return None,
        };
        Some(CarrierStep { follow, animal: self.kind == Kind::AirAnimal && work == ModelWork::Advance })
    }

    fn finish(self, step: super::step::UnitStep<'_>, noting: bool) -> StepResult {
        if !noting || step.key != self.key {
            return None;
        }
        step.note_physics(self.kind as u32, self.action).map(std::ops::ControlFlow::Break)
    }

    fn contacts(
        self,
        mut step: super::step::UnitStep<'_>,
        tick: EeUnitsPmTick,
        roll: bool,
        noting: bool,
    ) -> StepResult {
        let outcome = step.contacts(roll.then_some(tick.tick_seconds), noting);
        if outcome == AfterMotion::Done && !step.world.has_outputs() {
            return self.finish(step, noting);
        }
        Some(std::ops::ControlFlow::Continue((StepStart::Contacts(tick, outcome), self)))
    }
}

#[cfg(not(test))]
enum PhysicsStep {
    First(Kind),
    Class(Kind, StepInputs),
    Collapse { origin: StepOrigin, part: Option<super::pm_ground::FallenPart> },
    Flight { origin: StepOrigin, resume: super::pm_flight::FlightResume },
    After { origin: StepOrigin, tick: EeUnitsPmTick, roll: bool },
    Push { origin: StepOrigin, tick: EeUnitsPmTick, limit: PushLimit },
    Carrier { origin: StepOrigin, tick: EeUnitsPmTick, flight: AircraftStart },
    Finish { origin: StepOrigin, tick: EeUnitsPmTick, end: MovementEnd },
    Pushed(StepOrigin),
    Record(StepOrigin),
}

#[cfg(not(test))]
impl PhysicsStep {
    fn advance(
        self,
        world: &mut crate::World,
        unit: UnitRef,
        recording: &mut Option<std::sync::Arc<crate::app::capture::Recording>>,
    ) -> StepResult {
        use std::ops::ControlFlow;
        let mut step = super::step::UnitStep::for_tick(world, unit);
        let (kind, input) = match self {
            Self::First(kind) => (kind, None),
            Self::Class(kind, input) => (kind, Some(input)),
            Self::Collapse { origin, part } => {
                if let Some(next) = part?.commit(step.world) {
                    return Some(ControlFlow::Continue((StepStart::Collapse(next), origin)));
                }
                return origin.finish(step, recording.is_some());
            }
            Self::Flight { resume, origin } => {
                let start = StepStart::Flight(resume.finish(step));
                return Some(ControlFlow::Continue((start, origin)));
            }
            Self::After { origin, tick, roll } => {
                return origin.contacts(step, tick, roll, recording.is_some());
            }
            Self::Push { origin, tick, limit } => {
                let push = step.push_motion(limit, &tick);
                return Some(ControlFlow::Continue((StepStart::Push(tick, push), origin)));
            }
            Self::Carrier { origin, tick, mut flight } => {
                flight.pose = step.carrier_pose(origin.aircraft().expect("aircraft continuation").animal);
                return Some(ControlFlow::Continue((StepStart::Aircraft(tick, flight), origin)));
            }
            Self::Finish { origin, tick, end } => {
                let pose = end.advance(step.world, step.handle?);
                if pose.is_none()
                    && !step.world.has_outputs()
                    && origin.work.is_some_and(|work| work.checks_contacts(origin.kind))
                {
                    return origin.contacts(step, tick, true, recording.is_some());
                }
                return Some(ControlFlow::Continue((StepStart::Finish(tick, pose), origin)));
            }
            Self::Pushed(origin) => {
                if let Some(row) = step.key.and_then(|key| step.world.units_mut().get_mut(key)) {
                    clear_push(&mut row.complex);
                }
                if step.world.has_outputs() {
                    return Some(ControlFlow::Continue((StepStart::Pushed, origin)));
                }
                return origin.finish(step, recording.is_some());
            }
            Self::Record(origin) => return origin.finish(step, recording.is_some()),
        };
        *recording = step.capture.then(|| step.world.shared.recording.clone());
        let work = input.map(|i| i.work(kind));
        let action = input.map_or(0, |i| i.action);
        let origin = StepOrigin { key: step.key, kind, work, action };
        if work.is_some_and(|w| w.finish_in(&mut step)) {
            return origin.finish(step, recording.is_some());
        }
        // Stationary units can reach the collision pass directly.
        // Leave any pending effects free to change the contact list first.
        if work == Some(ModelWork::Contacts) && !step.world.has_outputs() {
            if !ModelWork::Contacts.checks_contacts(kind) {
                return origin.finish(step, recording.is_some());
            }
            let tick = EeUnitsPmTick::from_world(step.world);
            return origin.contacts(step, tick, true, recording.is_some());
        }
        // With no dock callbacks, scale and sample the aircraft in this edit.
        if let Some(air) = origin.aircraft().filter(|_| !step.world.has_outputs()) {
            let route = if air.follow {
                AirRoute::read(super::unit_queries::UnitQueries { unit: step.unit(), class: None }.resolve(step.world))
            } else {
                AirRoute::default()
            };
            if !route.may_dock() {
                let tick = EeUnitsPmTick::from_world(step.world);
                let mut flight = AircraftStart::from_route(&route);
                flight.pose = step.carrier_pose(air.animal);
                return Some(ControlFlow::Continue((StepStart::Aircraft(tick, flight), origin)));
            }
        }
        let start = StepStart::prepare(step, kind, action);
        Some(ControlFlow::Continue((start, origin)))
    }

    /// Share launch preparation with the missile sweep. Full steps record
    /// only the unit generation that began the operation. Quiet steps never
    /// leave the arena before sampling PMST, active steps return after callbacks.
    fn run(mut self, owner: &dyn crate::world::game_hooks::GameWorld, unit: UnitRef, sim_world: &mut crate::World) {
        use std::ops::ControlFlow;
        let mut recording = None;
        loop {
            let next = owner.update_in(sim_world, |world| self.advance(world, unit, &mut recording));
            match next {
                None => return,
                Some(ControlFlow::Break(note)) => {
                    super::pm_note::publish(note, recording.expect("captured step"));
                    return;
                }
                Some(ControlFlow::Continue((start, origin))) => {
                    if let Some(resume) = start.run(owner, unit, origin, recording.as_ref(), sim_world) {
                        self = resume;
                        continue;
                    }
                    if origin.work.is_none() || recording.is_none() {
                        return;
                    }
                    self = Self::Record(origin);
                }
            }
        }
    }
}

/// The kind's `Step0(unit)` alone (EE-SIM's missile sweep).
#[cfg(not(test))]
pub fn ee_units_pm_step0(
    owner: &dyn crate::world::game_hooks::GameWorld,
    kind: Kind,
    unit: crate::ids::UnitId,
    sim_world: &mut crate::World,
) {
    if let Some(unit) = sim_world.units().key_of(unit) {
        PhysicsStep::First(kind).run(owner, unit.into(), sim_world);
    }
}

/// The twelve physics models in the original's `gPhysicsModels[12]` order. A model is its kind: `EEPhysicsModel` had
/// no other member.
const MODELS: [Kind; 12] = [
    Kind::Land,
    Kind::Airplane,
    Kind::Helicopter,
    Kind::Hovercraft,
    Kind::Naval,
    Kind::SubmergedNaval,
    Kind::Projectile,
    Kind::Missile,
    Kind::Building,
    Kind::SeaAnimal,
    Kind::AirAnimal,
    Kind::Spaceship,
];

/// `class->mPhysicsModel->Step(unit)`: the step of the class's model (its kind, the singleton's member).
#[cfg(not(test))]
pub(crate) fn step_of_class_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: impl Into<UnitRef>,
    sim_world: &mut crate::World,
) {
    let unit = unit.into();
    // Most units stand still and touch nothing. They end here, before the full step sets itself up.
    let step = StepInputs::for_class(sim_world, class, unit)
        .filter(|(kind, input)| input.work(*kind) != ModelWork::Done || sim_world.shared.recording.active());
    match step {
        Some((kind, input)) => PhysicsStep::Class(kind, input).run(owner, unit, sim_world),
        None => owner.flush_outputs_in(sim_world),
    }
}
