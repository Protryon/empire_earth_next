//! The projectile's and the missile's steps and the unit's group-aware rates (the world lane, round 2; were
//! Physics Thread/EEPhysicsModel.cpp's `PMProjectileStep0`, `PMProjectileStep2`, `PMMissileAccelerate`,
//! `PMMissileHome`, `PMMissileStep0` and `EEComplexUnit::GetMaxAngularVelocity` .. `GetInverseAngularAcceleration`).
//!
//! The steps gather inputs from the borrowed unit, resume via [`FlightHost`] after capture or target callbacks, run
//! ee_combat's arithmetic (combat::arc, flight.rs) and write the combat lane's capture records (CBPA, CBPJ, CBPS,
//! CBMA, CBMH: the input's and the output's bytes, `EECombatCapture`) at the C++'s points, before the tile update.

// the C++'s negated tests (NaN goes their way)
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::combat::flight::{
    missile_accelerate, missile_home, projectile_launch, projectile_step, EeCombatFlightIn, EeCombatFlightOut,
};
use crate::combat::{arc, EeCombatArcIn, EeCombatArcOut};
use crate::ids::UnitHandle;
use crate::units::ag_fields::EeUnitsActiveGroupFields;
use crate::units::pm::Rates;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;

/// The capture tags (`EE_COMBAT_TAG`: the four characters, little-endian).
const TAG_ARC: u32 = u32::from_le_bytes(*b"CBPA");
const TAG_LAUNCH: u32 = u32::from_le_bytes(*b"CBPJ");
const TAG_PROJECTILE_STEP: u32 = u32::from_le_bytes(*b"CBPS");
const TAG_ACCELERATE: u32 = u32::from_le_bytes(*b"CBMA");
const TAG_HOME: u32 = u32::from_le_bytes(*b"CBMH");

/// The unit's reads and writes the steps make (the game's: pm_host.rs).
pub trait FlightHost {
    /// `EECombatFindDropLocation(unit, NULL, target)`'s target
    fn drop_target(&mut self, obj: UnitHandle, sim_world: &mut crate::World) -> [f32; 3];
    /// `EEUpdateUnitTile(&matrix, unit, &x, &y)`
    fn update_tile(&mut self, obj: UnitHandle, m: &[f32; 16], sim_world: &mut crate::World);
    /// `EECombatCapture(tag, in, out)`: a record of the two byte ranges while the capture runs
    fn capture(&mut self, tag: u32, input: &[u8], output: &[u8]);
}

fn capture<
    H: FlightHost + ?Sized,
    I: crate::combat::captured::CaptureBytes,
    O: crate::combat::captured::CaptureBytes,
>(
    h: &mut H,
    tag: u32,
    input: &I,
    output: &O,
) {
    h.capture(tag, &crate::combat::captured::bytes_of(input), &crate::combat::captured::bytes_of(output));
}

fn position(m: &[f32; 16]) -> [f32; 3] {
    [m[3], m[7], m[11]]
}

/// Meteor speed replaces the launch speeds. For other classes the launcher's
/// speed takes precedence, except at or below the threshold (and for NaN).
pub(super) fn launch_speeds(input: &mut EeCombatArcIn, mut speed: impl FnMut(bool) -> f32) {
    if input.meteor == 0 {
        input.launcher_speed = speed(true);
        if !(input.launcher_speed > 0.001f32) {
            input.own_speed = speed(false);
        }
    }
}

/// Only target lookup and an active CBPA writer can change the inputs
/// between storing the initial contact and computing the launch pose.
pub(super) enum FlightQuery {
    Arc(EeCombatArcIn),
    Drop,
}

pub(super) enum FlightResume {
    Launch(EeCombatArcOut),
    Home([f32; 3]),
}

impl FlightQuery {
    pub(super) fn resolve(
        self,
        h: &mut impl FlightHost,
        obj: UnitHandle,
        sim_world: &mut crate::World,
    ) -> FlightResume {
        match self {
            Self::Arc(input) => {
                let out = arc(&input);
                capture(h, TAG_ARC, &input, &out);
                FlightResume::Launch(out)
            }
            Self::Drop => FlightResume::Home(h.drop_target(obj, sim_world)),
        }
    }
}

impl FlightResume {
    pub(super) fn finish(self, step: super::step::UnitStep<'_>) -> FlightRecord {
        match self {
            Self::Launch(arc) => {
                let (start, yaw) = step
                    .key
                    .and_then(|id| step.world.units().get(id))
                    .map(|u| {
                        let p = u.complex.mProjectileStart;
                        ([p.x, p.y, p.z], u.complex.mOrientation.yaw)
                    })
                    .unwrap_or_default();
                FlightRecord::launch(arc, start, yaw)
            }
            Self::Home(target) => FlightRecord::missile(step, Some(target)),
        }
    }
}

/// Velocity has been committed. Emit the matching input and result before
/// calling the tile update, which may reenter simulation.
pub(super) struct FlightRecord {
    tag: u32,
    input: EeCombatFlightIn,
    output: EeCombatFlightOut,
}

impl FlightRecord {
    fn launch(arc: EeCombatArcOut, start: [f32; 3], yaw: f32) -> Self {
        let input = EeCombatFlightIn {
            start,
            yaw,
            move_y: arc.move_y,
            move_z: arc.move_z,
            pitch: arc.pitch,
            ..Default::default()
        };
        Self { tag: TAG_LAUNCH, output: projectile_launch(&input), input }
    }

    pub(super) fn missile(step: super::step::UnitStep<'_>, target: Option<[f32; 3]>) -> Self {
        let seconds = super::pm::EeUnitsPmTick::from_world(step.world).tick_seconds;
        let (input, output) = step.move_missile(seconds, target);
        Self { tag: if target.is_some() { TAG_HOME } else { TAG_ACCELERATE }, input, output }
    }

    pub(super) fn publish(self, h: &mut impl FlightHost, obj: UnitHandle, sim_world: &mut crate::World) {
        capture(h, self.tag, &self.input, &self.output);
        h.update_tile(obj, &self.output.matrix, sim_world);
    }
}

/// The original negated comparison samples the ground for NaN, too.
fn with_ground(mut input: EeCombatFlightIn, ground: impl FnOnce([f32; 3]) -> f32) -> EeCombatFlightIn {
    if !(input.location[11] > 0.0f32) {
        input.ground_read = 1;
        input.ground_z = ground(position(&input.location));
    }
    input
}

/// Publish CBPS before the tile callback, even when the projectile did not move.
pub(super) fn projectile_step2<H: FlightHost + ?Sized>(
    h: &mut H,
    obj: UnitHandle,
    input: EeCombatFlightIn,
    sim_world: &mut crate::World,
) {
    let out: EeCombatFlightOut = projectile_step(&input);
    capture(h, TAG_PROJECTILE_STEP, &input, &out);
    if out.moved == 0 {
        return;
    }
    h.update_tile(obj, &out.matrix, sim_world);
}

fn advance(mut input: EeCombatFlightIn, target: Option<[f32; 3]>) -> (EeCombatFlightIn, EeCombatFlightOut) {
    let out = if let Some(target) = target {
        input.target = target;
        missile_home(&input)
    } else {
        // Boost captures have a zero turn rate.
        input.max_angular = 0.;
        missile_accelerate(&input)
    };
    (input, out)
}

impl crate::units::step::UnitStep<'_> {
    /// Resolve position, acceleration and the conditional terrain sample in
    /// the same world as the physics action. This step leaves contact alone.
    pub(super) fn projectile_motion(self) -> EeCombatFlightIn {
        let world = &*self.world;
        let mut input = EeCombatFlightIn {
            step: crate::units::pm::EeUnitsPmTick::from_world(world).tick_seconds,
            ..Default::default()
        };
        if let Some(u) = self.key.and_then(|id| world.units().get(id)) {
            input.location = std::array::from_fn(|i| u.physical_model.location.m[i / 4][i % 4]);
            input.speed = u.complex.mVelocity;
            input.gravity = u.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0., |c| c.fields.mAcceleration);
        }
        with_ground(input, |[x, y, z]| {
            let map = crate::units::rec::MapSource::Order.select(world).expect("terrain map");
            crate::terrain::ground::ground_point(&map.terrain, &ee_base::math::types::Ge3DPoint::new(x, y, z)).z
        })
    }

    pub(super) fn begin_flight(&mut self) -> i32 {
        let Some(u) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else { return 0 };
        let m = &u.physical_model.location.m;
        u.complex.mInitialContactLocation = ee_base::math::types::Ge3DPoint::new(m[0][3], m[1][3], m[2][3]);
        u.complex.mFlightTime
    }

    pub(super) fn launch_arc(&mut self) -> EeCombatArcIn {
        const UNIT_TYPE_METEOR: u32 = ee_data::known::unit::METEOR as u32;
        let time = self.begin_flight();
        let world = &*self.world;
        let Some(u) = self.key.and_then(|id| world.units().get(id)) else { return EeCombatArcIn::default() };
        let class = u.unit.mUnitClass.and_then(|class| world.class(class));
        let meteor = class.is_some_and(|c| c.fields.mUnitType == UNIT_TYPE_METEOR);
        let mut input = EeCombatArcIn {
            flight_time_ms: time,
            gravity: class.map_or(0., |c| c.fields.mAcceleration),
            pitch: u.complex.mOrientation.pitch,
            meteor: meteor.into(),
            ..Default::default()
        };
        if meteor {
            input.max_velocity = rates_in(world, u).linear.max;
        }
        let launch_speed = |launcher: bool| {
            let cid = if launcher { u.complex.mLauncherClass } else { u.unit.mUnitClass }?;
            let ty = world.class(cid)?.fields.mUnitType as usize;
            let owner = world.player(u.rts.mPlayer?)?;
            let upgrade = *owner.objects.upgrades.get(ty)?;
            Some(world.upgrade(upgrade)?.fields.mLaunchSpeed)
        };
        launch_speeds(&mut input, |launcher| launch_speed(launcher).unwrap_or(0.));
        input
    }
    /// Target lookup can reenter simulation. Only read the motion and commit
    /// its resulting velocity here, once the target has been resolved.
    pub(super) fn move_missile(self, seconds: f32, target: Option<[f32; 3]>) -> (EeCombatFlightIn, EeCombatFlightOut) {
        let mut input = EeCombatFlightIn { step: seconds, ..Default::default() };
        let Some(key) = self.key else { return advance(input, target) };
        let unit = self.world.units().get(key).expect("resolved missile");
        input.location = std::array::from_fn(|i| unit.physical_model.location.m[i / 4][i % 4]);
        input.speed = unit.complex.mVelocity;
        let bc = if let Some(stats) = unit.unit.mStats.and_then(|s| self.world.upgrade(s.raw_u64())) {
            input.max_speed = stats.fields.mMaxVelocity;
            input.accel = stats.fields.mAcceleration;
            input.max_angular = stats.fields.mMaxAngularVelocity;
            stats.fields.mBC
        } else {
            0.
        };
        let (input, out) = advance(input, target);
        let unit = self.world.units_mut().get_mut(key).expect("resolved missile");
        crate::units::cu_inline::set_velocity(&mut unit.complex, bc, out.speed);
        (input, out)
    }
}

/// Trample distance squared comes from row 79. Before the table loads the model uses 0.5.
pub(super) fn trample_min(world: &crate::World) -> f32 {
    world
        .data
        .world_entry(ee_data::world_constants::EEWorldConstant::kWorldTrampleMinDistanceSquared as u32)
        .map_or(0.5, |entry| entry.mFloatValue)
}

/// Use one source for both axes, preserving the precomputed inverses.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct MotionRates {
    pub linear: Rates,
    pub angular: Rates,
}

impl MotionRates {
    fn from_stats(group: Option<&EeUnitsActiveGroupFields>, stats: &EeUnitsUnitClassUpgradeFields) -> Self {
        if let Some(g) = group.filter(|g| g.mMovesTogether) {
            Self {
                linear: Rates { max: g.mSpeed, accel: g.mAcceleration, inverse_accel: g.mInverseAcceleration },
                angular: Rates {
                    max: g.mTurnSpeed,
                    accel: g.mTurnAcceleration,
                    inverse_accel: g.mInverseTurnAcceleration,
                },
            }
        } else {
            Self {
                linear: Rates {
                    max: stats.mMaxVelocity,
                    accel: stats.mAcceleration,
                    inverse_accel: stats.mInverseAcceleration,
                },
                angular: Rates {
                    max: stats.mMaxAngularVelocity,
                    accel: stats.mAngularAcceleration,
                    inverse_accel: stats.mInverseAngularAcceleration,
                },
            }
        }
    }
}

/// Group membership can change between decisions. Resolve it once per decision.
pub(crate) fn rates_in(w: &crate::World, u: &crate::world::Unit) -> MotionRates {
    let Some(stats) = u.unit.mStats.and_then(|id| w.upgrade(id.raw_u64())) else { return MotionRates::default() };
    let group = u.complex.mActiveGroup.and_then(|id| w.groups().get(id)).map(|g| &g.fields);
    MotionRates::from_stats(group, &stats.fields)
}

pub(super) fn turn_input_in(
    w: &crate::World,
    u: &crate::world::Unit,
    cls: Option<&crate::world::UnitClass>,
    facing: bool,
) -> crate::units::physics::EeUnitsTurnIn {
    let Rates { accel, max, inverse_accel } = rates_in(w, u).angular;
    let class = cls.filter(|_| facing);
    crate::units::physics::EeUnitsTurnIn {
        accel,
        max,
        inverse_accel,
        rate: u.complex.mAngularVelocity.yaw,
        use_facing: u8::from(facing),
        broadside: u8::from(class.is_some_and(|c| c.fields.mFiresBroadside)),
        facing_offset: class.map_or(0., |c| c.fields.mFacingOffset),
        ..Default::default()
    }
}

pub(super) fn speed_input_in(
    w: &crate::World,
    u: &crate::world::Unit,
    cls: Option<&crate::world::UnitClass>,
    helicopter: bool,
) -> crate::units::physics::EeUnitsSpeedIn {
    let Rates { max: max_speed, accel, inverse_accel } = rates_in(w, u).linear;
    let path = u.waypoints.as_deref();
    let waypoints = path.map_or(0, |p| p.len() as i32);
    let path_length = path.filter(|_| waypoints >= 2).and_then(|p| p.path_start()).map_or(0., |(_, len)| len);
    crate::units::physics::EeUnitsSpeedIn {
        speed: u.complex.mVelocity,
        max_speed,
        accel,
        inverse_accel,
        yaw_rate: u.complex.mAngularVelocity.yaw,
        slope_penalty: cls.filter(|_| !helicopter).map_or(0., |c| c.fields.mSlopeSpeedPenalty),
        waypoints,
        path_length,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit whose reads are fields and whose calls are logged.
    #[derive(Default)]
    struct Unit {
        location: [f32; 16],
        contact: Option<[f32; 3]>,
        flight_time: i32,
        gravity: f32,
        orientation: [f32; 3],
        meteor: bool,
        max_velocity: f32,
        launcher: f32,
        own: f32,
        start: [f32; 3],
        tick: f32,
        ground: f32,
        velocity: f32,
        target: [f32; 3],
        log: Vec<String>,
        captures: Vec<(u32, usize, usize)>,
        tile: Option<[f32; 16]>,
    }

    impl Unit {
        fn begin_flight(&mut self, _: UnitHandle) -> i32 {
            self.contact = Some(position(&self.location));
            self.flight_time
        }
        fn launch_arc(&mut self, obj: UnitHandle) -> EeCombatArcIn {
            let time = self.begin_flight(obj);
            let mut input = EeCombatArcIn {
                flight_time_ms: time,
                gravity: self.gravity,
                pitch: self.orientation[1],
                meteor: self.meteor.into(),
                ..Default::default()
            };
            if self.meteor {
                self.log.push("max_velocity".into());
                input.max_velocity = self.max_velocity;
            }
            launch_speeds(&mut input, |launcher| {
                self.log.push(format!("launch {launcher}"));
                if launcher {
                    self.launcher
                } else {
                    self.own
                }
            });
            input
        }
        fn projectile_motion(&mut self, _: UnitHandle) -> EeCombatFlightIn {
            EeCombatFlightIn {
                location: self.location,
                gravity: self.gravity,
                step: self.tick,
                speed: self.velocity,
                ..Default::default()
            }
        }
    }

    impl FlightHost for Unit {
        fn drop_target(&mut self, _: UnitHandle, _sim_world: &mut crate::World) -> [f32; 3] {
            self.log.push("drop".into());
            self.target
        }
        fn update_tile(&mut self, _: UnitHandle, m: &[f32; 16], _sim_world: &mut crate::World) {
            self.log.push("tile".into());
            self.tile = Some(*m);
        }
        fn capture(&mut self, tag: u32, input: &[u8], output: &[u8]) {
            self.log.push(String::from_utf8_lossy(&tag.to_le_bytes()).into_owned());
            self.captures.push((tag, input.len(), output.len()));
        }
    }

    fn identity_at(x: f32, y: f32, z: f32) -> [f32; 16] {
        [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, y, 0.0, 0.0, 1.0, z, 0.0, 0.0, 0.0, 1.0]
    }

    #[test]
    fn projectile_step0_launches_on_the_arc_of_the_launcher_speed() {
        let sim_world = &mut crate::World::new();
        let mut u = Unit {
            location: identity_at(1.0, 2.0, 3.0),
            flight_time: 500,
            gravity: 9.8,
            orientation: [0.25, 0.5, 0.0],
            launcher: 0.0005,
            own: 20.0,
            start: [10.0, 20.0, 5.0],
            ..Default::default()
        };
        let input = u.launch_arc(UnitHandle::fixture(1));
        let FlightResume::Launch(arc_result) =
            FlightQuery::Arc(input).resolve(&mut u, UnitHandle::fixture(1), sim_world)
        else {
            unreachable!()
        };
        FlightRecord::launch(arc_result, u.start, u.orientation[0]).publish(&mut u, UnitHandle::fixture(1), sim_world);
        assert_eq!(u.contact, Some([1.0, 2.0, 3.0]));
        // the launcher's speed is too small: the projectile's own is read
        assert_eq!(u.log, ["launch true", "launch false", "CBPA", "CBPJ", "tile"]);
        let arc_in = EeCombatArcIn {
            flight_time_ms: 500,
            gravity: 9.8,
            pitch: 0.5,
            own_speed: 20.0,
            launcher_speed: 0.0005,
            ..Default::default()
        };
        let a = arc(&arc_in);
        let expect = projectile_launch(&EeCombatFlightIn {
            start: [10.0, 20.0, 5.0],
            yaw: 0.25,
            move_y: a.move_y,
            move_z: a.move_z,
            pitch: a.pitch,
            ..Default::default()
        });
        assert_eq!(u.tile, Some(expect.matrix));
        assert_eq!(u.captures[0], (TAG_ARC, 28, 12));
        assert_eq!(
            u.captures[1],
            (
                TAG_LAUNCH,
                <EeCombatFlightIn as crate::combat::capture::Plain>::WIRE_SIZE,
                <EeCombatFlightOut as crate::combat::capture::Plain>::WIRE_SIZE
            )
        );
    }

    #[test]
    fn speed_fallback_keeps_the_launcher_bits_and_queries_own_speed_only_when_needed() {
        for speed in [0.001f32, f32::from_bits(0x7fc01234), 0.002] {
            let mut input = EeCombatArcIn::default();
            let mut reads = Vec::new();
            launch_speeds(&mut input, |launcher| {
                reads.push(launcher);
                if launcher {
                    speed
                } else {
                    20.
                }
            });
            assert_eq!(input.launcher_speed.to_bits(), speed.to_bits());
            if speed > 0.001 {
                assert_eq!(reads, [true]);
                assert_eq!(input.own_speed, 0.);
            } else {
                assert_eq!(reads, [true, false]);
                assert_eq!(input.own_speed, 20.);
            }
        }
    }

    #[test]
    fn a_meteor_reads_its_top_speed_and_no_launch_speed() {
        let sim_world = &mut crate::World::new();
        let mut u = Unit { meteor: true, max_velocity: 30.0, ..Default::default() };
        let input = u.launch_arc(UnitHandle::fixture(1));
        let FlightResume::Launch(arc_result) =
            FlightQuery::Arc(input).resolve(&mut u, UnitHandle::fixture(1), sim_world)
        else {
            unreachable!()
        };
        FlightRecord::launch(arc_result, u.start, u.orientation[0]).publish(&mut u, UnitHandle::fixture(1), sim_world);
        assert_eq!(u.log, ["max_velocity", "CBPA", "CBPJ", "tile"]);
    }

    #[test]
    fn projectile_step2_reads_the_ground_only_at_or_below_height_0() {
        let sim_world = &mut crate::World::new();
        let mut u = Unit { location: identity_at(5.0, 5.0, 2.0), ..Default::default() };
        let input = with_ground(u.projectile_motion(UnitHandle::fixture(1)), |_| {
            u.log.push("ground".into());
            u.ground
        });
        projectile_step2(&mut u, UnitHandle::fixture(1), input, sim_world);
        // above height 0: no ground read, no move
        assert_eq!(u.log, ["CBPS"]);
        let mut u = Unit {
            location: identity_at(5.0, 5.0, -1.0),
            ground: -5.0,
            velocity: 10.0,
            tick: 0.1,
            ..Default::default()
        };
        let input = with_ground(u.projectile_motion(UnitHandle::fixture(1)), |_| {
            u.log.push("ground".into());
            u.ground
        });
        projectile_step2(&mut u, UnitHandle::fixture(1), input, sim_world);
        assert_eq!(u.log, ["ground", "CBPS", "tile"]);
    }

    #[test]
    fn the_missile_boosts_then_homes() {
        let sim_world = &mut crate::World::new();
        use crate::units::{
            pm::{Kind, StepStart},
            step::UnitStep,
        };
        let mut world = crate::World::new();
        world.set_standalone_rate(10, 1.);
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mAcceleration = 20.;
        stats.fields.mMaxVelocity = 50.;
        stats.fields.mMaxAngularVelocity = 1.;
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        unit.complex.mFlightTime = 3;
        unit.complex.mVelocity = 1.;
        let matrix = identity_at(0., 0., 10.);
        unit.physical_model.location.m = std::array::from_fn(|r| std::array::from_fn(|c| matrix[4 * r + c]));
        let (key, handle) = world.units_mut().insert_unit(unit, true);
        let mut host = Unit { target: [5., 5., 0.], ..Default::default() };
        let boost = StepStart::prepare(UnitStep::new(&mut world, handle, true), Kind::Missile, 0);
        let StepStart::Flight(record) = boost else { panic!("boost queried a target") };
        let unit = world.units().get(key).unwrap();
        assert_eq!(unit.complex.mInitialContactLocation.z, 10.);
        assert_eq!(unit.complex.mVelocity, record.output.speed);
        assert_eq!(record.input.max_angular, 0.);
        assert_eq!(record.output.speed, 3.);
        record.publish(&mut host, handle, sim_world);
        assert_eq!(host.log, ["CBMA", "tile"]);

        world.units_mut().get_mut(key).unwrap().complex.mFlightTime = 0;
        let home = StepStart::prepare(UnitStep::new(&mut world, handle, true), Kind::Missile, 0);
        let StepStart::Query(query) = home else { panic!("missing target query") };
        let resume = query.resolve(&mut host, handle, sim_world);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.physical_model.location.m[2][3] = 9.;
        unit.complex.mVelocity = 4.;
        let record = resume.finish(UnitStep::new(&mut world, handle, true));
        assert_eq!((record.input.target, record.input.speed, record.input.location[11]), (host.target, 4., 9.));
        let unit = world.units().get(key).unwrap();
        assert_eq!(unit.complex.mInitialContactLocation.z, 10.);
        assert_eq!(unit.complex.mVelocity, record.output.speed);
        record.publish(&mut host, handle, sim_world);
        assert_eq!(host.log, ["CBMA", "tile", "drop", "CBMH", "tile"]);
    }

    #[test]
    fn projectile_reads_the_post_capture_origin_without_replacing_contact() {
        let sim_world = &mut crate::World::new();
        use crate::units::{
            pm::{Kind, StepStart},
            step::UnitStep,
        };
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.physical_model.location.m[0][3] = 5.;
        unit.complex.mFlightTime = 350;
        let (key, handle) = world.units_mut().insert_unit(unit, true);
        let start = StepStart::prepare(UnitStep::new(&mut world, handle, true), Kind::Projectile, 0);
        let StepStart::Query(query) = start else { panic!("arc capture skipped") };
        let mut host = Unit::default();
        let resume = query.resolve(&mut host, handle, sim_world);
        assert_eq!(host.log, ["CBPA"]);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.complex.mProjectileStart = ee_base::math::types::Ge3DPoint::new(1., 4., 2.);
        unit.complex.mOrientation.yaw = 0.25;
        unit.physical_model.location.m[0][3] = 8.;
        let shot = resume.finish(UnitStep::new(&mut world, handle, true));
        assert_eq!(world.units().get(key).unwrap().complex.mInitialContactLocation.x, 5.);
        assert_eq!((shot.input.start, shot.input.yaw), ([1., 4., 2.], 0.25));
        let expected = shot.output.matrix;
        shot.publish(&mut host, handle, sim_world);
        assert_eq!(host.log, ["CBPA", "CBPJ", "tile"]);
        let quiet = StepStart::prepare(UnitStep::new(&mut world, handle, false), Kind::Projectile, 0);
        let StepStart::Flight(record) = quiet else { panic!("unexpected callback") };
        assert_eq!(record.output.matrix, expected);
    }

    #[test]
    fn launch_arc_snapshots_contact_and_launch_data_before_capture() {
        use crate::units::step::UnitStep;
        let mut world = crate::World::new();
        let mut u = Box::new(crate::world::Unit::new(true));
        let class = crate::ids::ClassId::new(3);
        let mut record = crate::world::UnitClass::new();
        record.fields.mAcceleration = 2.5;
        record.fields.mUnitType = 0x325;
        world.unit_classes_mut().insert(class, record);
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mMaxVelocity = 12.;
        u.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        u.unit.mUnitClass = Some(class);
        u.complex.mFlightTime = -7;
        u.complex.mOrientation.pitch = -0.75;
        u.physical_model.location.m[2][3] = 4.;
        let (id, handle) = world.units_mut().insert_unit(u, true);
        let arc = UnitStep::new(&mut world, handle, false).launch_arc();
        assert_eq!(
            (arc.meteor, arc.max_velocity, arc.gravity, arc.pitch, arc.flight_time_ms),
            (1, 12., 2.5, -0.75, -7)
        );
        assert_eq!(world.units().get(id).unwrap().complex.mInitialContactLocation.z, 4.);
    }

    #[test]
    fn boost_commits_the_velocity_and_upgrade_floor_together() {
        use crate::units::step::UnitStep;
        let mut world = crate::World::new();
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mAcceleration = 8.;
        stats.fields.mMaxVelocity = 7.;
        stats.fields.mMaxAngularVelocity = 3.;
        stats.fields.mBC = 5.;
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        unit.complex.mVelocity = 1.;
        unit.physical_model.location.m[0][3] = 12.;
        let (id, handle) = world.units_mut().insert_unit(unit, true);
        let (input, out) = UnitStep::new(&mut world, handle, false).move_missile(0.25, None);
        assert_eq!([input.speed, input.location[3], input.max_angular, out.speed], [1., 12., 0., 3.]);
        let u = world.units().get(id).unwrap();
        assert_eq!([u.complex.mVelocity, u.complex.mF21C], [3., 5.]);
        world.units_mut().remove(id);
        let (input, _) = UnitStep::new(&mut world, handle, false).move_missile(0.25, None);
        assert_eq!([input.step, input.speed], [0.25, 0.]);
    }

    #[test]
    fn the_trample_minimum_starts_at_a_half() {
        assert_eq!(trample_min(&crate::World::new()), 0.5);
    }

    #[test]
    fn rate_snapshot_follows_group_membership_and_missing_stats() {
        let mut world = crate::World::new();
        let mut unit = crate::world::Unit::new(true);
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mMaxVelocity = 7.;
        stats.fields.mAcceleration = 8.;
        stats.fields.mInverseAcceleration = 9.;
        stats.fields.mAngularAcceleration = 1.;
        stats.fields.mMaxAngularVelocity = 2.;
        stats.fields.mInverseAngularAcceleration = 3.;
        let h = world.register_upgrade(stats);
        unit.unit.mStats = crate::ids::StatsHandle::from_u64(h);
        let mut group = crate::world::Group::default();
        group.fields.mMovesTogether = true;
        group.fields.mSpeed = 10.;
        group.fields.mAcceleration = 11.;
        group.fields.mInverseAcceleration = 12.;
        group.fields.mTurnAcceleration = 4.;
        group.fields.mTurnSpeed = 5.;
        group.fields.mInverseTurnAcceleration = 6.;
        let gid = world.groups_mut().alloc(group);
        unit.complex.mActiveGroup = Some(gid);
        let turn = turn_input_in(&world, &unit, None, false);
        assert_eq!([turn.accel, turn.max, turn.inverse_accel], [4., 5., 6.]);
        let speed = speed_input_in(&world, &unit, None, false);
        assert_eq!([speed.max_speed, speed.accel, speed.inverse_accel], [10., 11., 12.]);
        world.groups_mut().remove(gid).unwrap();
        let turn = turn_input_in(&world, &unit, None, false);
        assert_eq!([turn.accel, turn.max, turn.inverse_accel], [1., 2., 3.]);
        let speed = speed_input_in(&world, &unit, None, false);
        assert_eq!([speed.max_speed, speed.accel, speed.inverse_accel], [7., 8., 9.]);
        world.remove_upgrade(h).unwrap();
        assert_eq!(rates_in(&world, &unit), MotionRates::default());
    }

    #[test]
    fn the_rates_are_the_groups_only_when_it_moves_together() {
        let stats = EeUnitsUnitClassUpgradeFields {
            mMaxVelocity: 1.0,
            mAcceleration: 2.0,
            mInverseAcceleration: 3.0,
            mAngularAcceleration: 4.0,
            mMaxAngularVelocity: 5.0,
            mInverseAngularAcceleration: 6.0,
            ..Default::default()
        };
        let mut group = EeUnitsActiveGroupFields {
            mSpeed: 11.0,
            mAcceleration: 12.0,
            mInverseAcceleration: 13.0,
            mTurnAcceleration: 14.0,
            mTurnSpeed: 15.0,
            mInverseTurnAcceleration: 16.0,
            ..Default::default()
        };
        let solo = MotionRates {
            linear: Rates { max: 1., accel: 2., inverse_accel: 3. },
            angular: Rates { accel: 4., max: 5., inverse_accel: 6. },
        };
        assert_eq!(MotionRates::from_stats(None, &stats), solo);
        assert_eq!(MotionRates::from_stats(Some(&group), &stats), solo);
        group.mMovesTogether = true;
        assert_eq!(
            MotionRates::from_stats(Some(&group), &stats),
            MotionRates {
                linear: Rates { max: 11., accel: 12., inverse_accel: 13. },
                angular: Rates { accel: 14., max: 15., inverse_accel: 16. },
            }
        );
    }
}
