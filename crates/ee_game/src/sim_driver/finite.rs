//! TEST ONLY: the "sim state is always finite" check (docs/MODERNIZATION_PLAN.md G3; EE-SIM --assert-finite, on by
//! itself in a debug build). x86 makes its default NaN with the sign bit set, ARM without; the out-of-synch checksum
//! sums float bit patterns and the sim orders floats by `total_cmp`, so one NaN (or infinity) in the state is a
//! desync between platforms. After every physics tick (the physics' after-tick hook, the world held) this scans the
//! float state of the units and the players and names the first value that is not finite. Reads only.
//!
//! Scanned so far: the physics clock; each player's saved and other float members; each unit's hit points (an
//! integer, skipped) and, for a complex unit, every `f32` of its record (`EeUnitsComplexUnitFields`: the plain
//! members, the points, orientations and colour), its location, velocity and path waypoints.

use super::dump::{hexf, placed_units};
use crate::gamecpp as gc;
use ee_base::math::types::{Ge3DPoint, GeOrientation};
use ee_sim::ids::UnitHandle;

/// The first non-finite value: "what=value".
struct Scan(Option<String>);

impl Scan {
    fn f(&mut self, what: impl FnOnce() -> String, v: f32) {
        self.d(what, f64::from(v));
    }
    fn d(&mut self, what: impl FnOnce() -> String, v: f64) {
        if self.0.is_none() && !v.is_finite() {
            self.0 = Some(format!("{}={}", what(), hexf(v)));
        }
    }
    fn point(&mut self, what: &str, p: Ge3DPoint) {
        for (axis, v) in [("x", p.x), ("y", p.y), ("z", p.z)] {
            self.f(|| format!("{what}.{axis}"), v);
        }
    }
    fn orientation(&mut self, what: &str, o: GeOrientation) {
        for (axis, v) in [("yaw", o.yaw), ("pitch", o.pitch), ("roll", o.roll)] {
            self.f(|| format!("{what}.{axis}"), v);
        }
    }
}

/// The first float of the sim state that is not finite, named ("unit 123 height=nan"), or None.
pub fn first_non_finite(sim_world: &ee_sim::World) -> Option<String> {
    let status = gc::records::PhysicsStatus::of(sim_world);
    if !status.game_clock.is_finite() {
        return Some(format!("physics mGameClock={}", hexf(f64::from(status.game_clock))));
    }
    let mut s = Scan(None);
    let players = gc::map::num_players(sim_world) as usize;
    for i in 0..players {
        let Some(p) = gc::records::player_in(sim_world, i) else { continue };
        let (high_ground, heal, conversion, tribute) = gc::records::with_player(
            p,
            |p| (p.saved.high_ground_bonus, p.saved.heal_timer, p.fields.conversion_factor, p.fields.tribute_fee),
            sim_world,
        );
        s.f(|| format!("player {i} mHighGroundBonus"), high_ground);
        s.f(|| format!("player {i} mHealTimer"), heal);
        s.f(|| format!("player {i} mConversionFactor"), conversion);
        s.f(|| format!("player {i} mTributeFee"), tribute);
    }
    for u in placed_units(sim_world) {
        unit(&mut s, u, sim_world);
        if s.0.is_some() {
            break;
        }
    }
    s.0
}

fn unit(s: &mut Scan, u: UnitHandle, sim_world: &ee_sim::World) {
    let c = gc::complex_cast(u, sim_world);
    let Some(x) = crate::gamecpp::records::complex_unit(c, sim_world) else { return };
    let id = gc::unit_id(u, sim_world) as u32;
    let (r, location) =
        gc::records::with_unit(x, |unit| (unit.complex.clone(), unit.physical_model.location.m), sim_world);
    let named = |field: &str| format!("unit {id} {field}");
    for (field, v) in [
        ("mHeight", r.height),
        ("mInitialContactHeading", r.initial_contact_heading),
        ("mOpacity", r.opacity),
        ("mF21C", r.f21c),
        ("mF220", r.f220),
        ("mLaunchYaw", r.launch_yaw),
        ("mOpenFraction", r.open_fraction),
        ("mHealSearchTimer", r.heal_search_timer),
        ("mPushVelocityX", r.push_velocity_x),
        ("mPushVelocityY", r.push_velocity_y),
        ("mVelocity", r.velocity),
        ("mAnimationFraction", r.animation_fraction),
        ("mGrowth", r.growth),
        ("mCollisionRadius", r.collision_radius),
        ("mCollisionResolutionCount", r.collision_resolution_count),
        ("mF24C", r.f24c),
        ("mSight", r.sight),
        ("mRoll", r.roll),
        ("mU0DC.x", r.u0dc.x),
        ("mU0DC.y", r.u0dc.y),
        ("mColor.red", r.color.red),
        ("mColor.green", r.color.green),
        ("mColor.blue", r.color.blue),
    ] {
        s.f(|| named(field), v);
    }
    s.point(&named("mProjectileStart"), r.projectile_start);
    s.point(&named("mInitialContactLocation"), r.initial_contact_location);
    s.point(&named("mLastMapPosition"), r.last_map_position);
    s.orientation(&named("mAngularVelocity"), r.angular_velocity);
    s.orientation(&named("mOrientation"), r.orientation);
    for (axis, row) in ["x", "y", "z"].into_iter().zip(location) {
        s.f(|| named(&format!("location.{axis}")), row[3]);
    }
    s.f(|| named("velocity"), r.velocity);
    let waypoints = gc::records::with_unit(x, |unit| unit.waypoints.as_deref().cloned(), sim_world).unwrap_or_default();
    for (w, at) in (0..waypoints.len()).filter_map(|i| Some((i, waypoints.get(i)?))) {
        let [x, y, z] = at.location;
        for (part, v) in [("x", x), ("y", y), ("z", z), ("distance", at.distance), ("start", at.start_distance)] {
            s.f(|| named(&format!("waypoint {w}.{part}")), v);
        }
    }
}

#[test]
fn finite_scan_checks_the_supplied_world_clock_even_without_a_worker() {
    use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
    let mut world = ee_sim::World::new();
    world.install_legacy_physics(EeUnitsPhysicsSaved { game_clock: f32::INFINITY, ..Default::default() });
    assert_eq!(first_non_finite(&world).as_deref(), Some("physics mGameClock=inf"));
}
