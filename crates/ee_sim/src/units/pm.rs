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
//! The unit's plain members are its records (`EeUnitsRtsUnitFields`, `EeUnitsUnitFields`, `EeUnitsComplexUnitFields`):
//! read and written in place through [`EeUnitsPmUnit`]'s pointers, one field at a time, never as a reference held
//! across a host call. Everything else (the location's transformation, the angular velocity and orientation, the path,
//! the goals, the map, the tiles' units, the effects, the class's virtuals) is a [`PmHost`] call, made where the C++
//! made it. The transformation arithmetic is ee_ge's (the C++'s `Apply`, `SetOrientationYPR`, `Revolve`, the `UM*`
//! tables forward there).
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

mod contacts;
mod pushing;
mod records;
mod steps;
mod turning;

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::{ClassId, TileHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use crate::world::unit_fields::TurnOrder;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPlane, Ge3DPoint, GeOrientation, GeTransformation, GeVector};
use ee_base::math::um::{floor, um_arccos, um_arctan2};
use std::ops::ControlFlow::{Break, Continue};

pub(crate) use crate::units::physics::MotionMode;
use crate::units::physics::{self, EeUnitsPitchIn, EeUnitsSpeedIn, EeUnitsTurnIn};
use crate::units::rec::UnitRef;
use crate::units::unit_fields::EeUnitsComplexUnitFields;

#[cfg(test)]
pub(super) use contacts::CollisionUnits;
pub(crate) use contacts::{collide_base, push};
pub use contacts::{AfterMotion, Blocked, Contact, ContactList, ContactResult, ContactStage, Overlap, YieldMotion};
pub(super) use contacts::{BlockerCall, BlockerChange, BlockerPhase, CollisionResume, ContactUnits};
pub(super) use pushing::PushMotion;
#[cfg(test)]
pub(super) use pushing::{finish_push, PushAnimation};
use pushing::{move_by_push, push_step};
pub use pushing::{PushKind, PushLimit, PushMove, PushResult};
pub(super) use records::SurfaceHit;
pub use records::{
    AirRoute, AircraftContact, AircraftFall, AircraftStart, AttackTarget, CarrierDeck, CollisionCandidate,
    CollisionMotion, EeUnitsPmClass, EeUnitsPmStats, EeUnitsPmTick, EeUnitsPmTile, EeUnitsPmUnit, GroundSurface, Kind,
    MotionAim, MotionGoal, MotionSample, PushInputs, PushSource, Rates, RouteLeg, SteadyTurnInputs, StepInputs,
    StepTile, TurnSample, TurnSource,
};
#[cfg(not(test))]
pub use steps::missile_step0;
#[cfg(not(test))]
pub(crate) use steps::step_of_class_in;
#[cfg(test)]
pub(super) use steps::StepStart;
use steps::MODELS;
pub(super) use turning::braking_turn;
pub use turning::compute_roll;
pub(crate) use turning::{
    accelerate, accelerate_with, approach_pitch, clip_step, compute_pitch, pitch_toward_slope, speed_mode,
    speed_mode_with, spin_down, spin_down_at, turn_toward, turn_toward_angle, turn_toward_base,
};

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
        let mut order = TurnOrder::Left;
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
    fn command_type(&mut self, obj: UnitHandle, sim_world: &crate::World) -> EEUnitActionID;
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
        if self.command_type(obj, sim_world) == EEUnitActionID::kActionIdle {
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
