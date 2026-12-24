//! The physics models in the air: `EEPMHelicopter`, `EEPMAirplane` and `EEPMAirAnimal` (the airplane's bodies with
//! its own `Step0`, speed mode and circling turn). pm.rs has the dispatch and the base model.

#![allow(
    clippy::neg_cmp_op_on_partial_ord,
    clippy::assign_op_pattern,
    clippy::manual_clamp,
    clippy::approx_constant,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::needless_late_init,
    clippy::unnecessary_cast
)]

use crate::unit_ids::EEUnitActionID;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation, GeVector};
use ee_base::math::um::{floor, um_arccos, um_arctan2, um_sin};

use crate::units::pm::*;
use crate::units::pm_ground::step1_target;

// ---- the displayed pitch and roll

/// `EEPMAirplane::ComputePitch` (`cap` 15 degrees; `EEPMSeaAnimal`'s the same with 25): a descending unit's dive
/// is shown nose up, capped.
pub(crate) fn displayed_dive(c: &mut Ctx, u: EeUnitsPmUnit, v: f32, cap: f32, sim_world: &crate::World) -> f32 {
    if !(v < 0.0) {
        return v;
    }
    let command = c.h.command_type(u.obj, sim_world);
    if command != EEUnitActionID::kActionDescend && command != EEUnitActionID::kActionContinueToDescend {
        return v;
    }
    if -v > cap {
        return cap;
    }
    -v
}

/// `EEPMAirplane::ComputeRoll` (`EEPMSeaAnimal`'s the same body): the bank for the turn rate up to the class's
/// maximum roll, none below 10% of the stats' top turn rate.
pub(crate) fn bank_for_turn(v: f32, angular_max: f32, max_roll: f32) -> f32 {
    let mut ratio = v / angular_max;
    if v < 0.0 {
        ratio = ratio + 0.100_000_024;
        if ratio > 0.0 {
            ratio = 0.0;
        }
    } else {
        ratio = ratio - 0.100_000_024;
        if ratio < 0.0 {
            ratio = 0.0;
        }
    }
    (ratio * 1.111_111_2) * max_roll
}

/// `EEPMHelicopter::ComputePitch`: the pitch scaled by the share of top speed (0 when the class does not pitch).
pub(crate) fn heli_compute_pitch(c: &mut Ctx, u: EeUnitsPmUnit, v: f32, sim_world: &crate::World) -> f32 {
    let sample = c.h.motion(u.obj, sim_world);
    let ratio = sample.speed / sample.linear.max;
    if sample.pitches {
        ratio * v
    } else {
        0.0
    }
}

/// `EEPMHelicopter::ComputeRoll`: as the airplane's over the unit's (its group's) top turn rate, 0 when the class
/// does not roll.
pub(crate) fn heli_compute_roll(sample: MotionSample, v: f32) -> f32 {
    if !sample.rolls {
        return 0.;
    }
    bank_for_turn(v, sample.angular.max, sample.max_roll)
}

/// `EEPMHelicopter::ClipStep`: a move onto a tile the unit cannot enter or an edge tile undone
/// (false), else clipped to the map's edges.
pub(crate) fn air_clip_step(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    mv: GeVector,
    io: &mut Ge3DPoint,
    sim_world: &crate::World,
) -> bool {
    let x = floor(io.x);
    let y = floor(io.y);
    if c.h.step_tile(u.obj, [x, y], sim_world) == StepTile::Blocked {
        io.x = io.x - mv.x;
        io.y = io.y - mv.y;
        return false;
    }
    clip_step_base(c, mv, io, sim_world)
}

/// `EEPMAirplane::ClipStep`: as the helicopter's, but a move off the map is undone here in x and y (the base undoes
/// it along the whole move). No step of the airplanes calls it; kept for the dispatch.
pub(crate) fn airplane_clip_step(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    mv: GeVector,
    io: &mut Ge3DPoint,
    sim_world: &crate::World,
) -> bool {
    let x = floor(io.x);
    let y = floor(io.y);
    if matches!(c.h.step_tile(u.obj, [x, y], sim_world), StepTile::Current | StepTile::Open(_)) {
        return clip_step_base(c, mv, io, sim_world);
    }
    io.x = io.x - mv.x;
    io.y = io.y - mv.y;
    false
}

// ---- EEPMHelicopter

/// `EEPMHelicopter::RemoveBob`: raised by its class's bob height times (sin(phase) + 1) / 2.
pub(crate) fn heli_remove_bob(c: &mut Ctx, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let mut p = position(&t);
    let bob = (um_sin(rd!(sim_world, c, u, f220)) + 1.0) * 0.5;
    p.z = c.h.class(u.obj, sim_world).bob_height * bob + p.z;
    set_position(&mut t, p);
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// `EEPMHelicopter::Step0`: toward the next waypoint at its height (hovering without one), climbing, turning and
/// accelerating, the hover bob taken out and put back.
pub(crate) fn heli_step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    remove_bob(c, k, u, sim_world);
    let mut t = c.h.location(u.obj, sim_world);
    let mut l = position(&t);
    let step = c.t.tick_seconds;
    let (height, o) = read_cx(c, u, |cx| (cx.height, cx.orientation), sim_world);
    ypr(&mut t, o.yaw, o.pitch, o.roll);
    let mut target;
    let distance;
    let climb;
    if let Some(next) = c.h.waypoint_leg(u.obj, sim_world).map(|leg| leg.target) {
        target = next;
        target.z = height;
        let d = l.distance_to(target);
        if d >= 0.05 {
            climb = um_arccos(-((target.z - l.z) / d)) - HALF_PI;
            distance = d;
        } else {
            distance = 0.0;
            l = target;
            climb = 0.0;
        }
    } else {
        distance = 0.0;
        target = l;
        climb = 0.0;
    }
    let (turn, yaw_rate, yaw) = turn_toward(c, k, u, l, target, false, sim_world);
    let current = rd!(sim_world, c, u, orientation).pitch;
    let (pitch_rate, pitch) = approach_pitch(c, k, u, current, climb, sim_world);
    c.set_heading(u, yaw_rate, pitch_rate, yaw, pitch, sim_world);
    ypr(&mut t, yaw, pitch, 0.0);
    let speed = accelerate(c, k, u, distance, turn, sim_world);
    set_velocity(c, u, speed, sim_world);
    let mv = t.apply_vector(fwd(speed * step));
    l = add(l, mv);
    clip_step(c, k, u, mv, &mut l, sim_world);
    set_position(&mut t, l);
    let bank = compute_pitch(c, k, u, pitch, sim_world);
    let roll = compute_roll(c, k, u, yaw_rate, sim_world);
    ypr(&mut t, yaw, bank, roll);
    c.set_has_arrived(u, distance, sim_world);
    c.h.set_transformation(u.obj, &t, sim_world);
    apply_bob(c, k, u, sim_world);
}

/// `EEPMHelicopter::Step1`: turned toward the unit it attacks or heals, its calamity's target or its goal location,
/// braking to a stop, the hover bob taken out and put back.
pub(crate) fn heli_step1(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    remove_bob(c, k, u, sim_world);
    let mut t = c.h.location(u.obj, sim_world);
    let mut l = position(&t);
    let sample = c.h.motion(u.obj, sim_world);
    let speed = sample.speed;
    let brake = sample.linear.accel;
    let step = c.t.tick_seconds;
    let (height, o) = read_cx(c, u, |cx| (cx.height, cx.orientation), sim_world);
    ypr(&mut t, o.yaw, o.pitch, o.roll);
    let (mut target, _) = step1_target(c, u, true, true, sim_world);
    target.z = height;
    let distance = l.distance_to(target);
    let (_, yaw_rate, yaw) = turn_toward(c, k, u, l, target, false, sim_world);
    let current = rd!(sim_world, c, u, orientation).pitch;
    let (pitch_rate, pitch) = approach_pitch(c, k, u, current, 0.0, sim_world);
    c.set_heading(u, yaw_rate, pitch_rate, yaw, pitch, sim_world);
    ypr(&mut t, yaw, pitch, 0.0);
    let mut new = speed - step * brake;
    if new < 0.0 {
        new = 0.0;
    }
    set_velocity(c, u, new, sim_world);
    let mv = t.apply_vector(fwd(new * step));
    l = add(l, mv);
    clip_step(c, k, u, mv, &mut l, sim_world);
    set_position(&mut t, l);
    let bank = compute_pitch(c, k, u, pitch, sim_world);
    let roll = compute_roll(c, k, u, yaw_rate, sim_world);
    ypr(&mut t, yaw, bank, roll);
    c.set_has_arrived(u, distance, sim_world);
    c.h.set_transformation(u.obj, &t, sim_world);
    apply_bob(c, k, u, sim_world);
}

/// `EEPMHelicopter::Move`: the push (capped at its speed) applied onto a tile it can stand on; the push cleared.
pub(crate) fn heli_move(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    p: crate::units::motion::EeUnitsPush,
    sim_world: &mut crate::World,
) {
    if p.moving != 0 {
        let ty = floor(p.y);
        let tx = floor(p.x);
        if c.h.can_stand_on(u.obj, tx, ty, sim_world) {
            c.h.push_to(
                u.obj,
                PushMove { xy: [p.x, p.y], elapsed: c.t.tick_time, kind: PushKind::Helicopter },
                sim_world,
            );
        }
    }
}

/// `EEPMHelicopter::Step2`: the shot-down helicopter spun and pitched down, a splash on reaching water, stopped
/// with its death effect on hitting the ground; a landed one sinks.
pub(crate) fn heli_step2(c: &mut Ctx, _k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let l = position(&t);
    let mut new = Ge3DPoint::default();
    let step = c.t.tick_seconds;
    let stats = c.h.stats(u.obj, sim_world);
    let mut max_rate = stats.max_angular_velocity;
    let accel = stats.angular_acceleration;
    let sample = c.h.motion(u.obj, sim_world);
    let brake = sample.linear.accel;
    let mut speed = sample.speed;
    let rate = sample.angular_velocity;
    let mut yaw_rate = rate.yaw;
    let mut pitch_rate = rate.pitch;
    let landed = l.z <= 0.0;
    let mut splash = false;
    let class = c.h.class(u.obj, sim_world);
    if landed {
        ypr(&mut t, 0.0, 0.0, 0.0);
        new.x = l.x;
        new.y = l.y;
        new.z = l.z - step * 0.5;
    } else {
        let turn = accel * 7.5;
        max_rate = max_rate * 7.5;
        pitch_rate = pitch_rate - turn * step;
        if pitch_rate < -HALF_PI {
            pitch_rate = -HALF_PI;
        }
        if class.rolls_with_terrain == 0 || class.pitches_with_terrain == 0 {
            yaw_rate = yaw_rate - turn * step;
            if yaw_rate < 0.0 {
                yaw_rate = 0.0;
            }
        } else if yaw_rate >= 0.0 {
            yaw_rate = turn * step + yaw_rate;
            if max_rate < yaw_rate {
                yaw_rate = max_rate;
            }
        } else {
            let left = yaw_rate - turn * step;
            yaw_rate = -max_rate;
            if yaw_rate <= left {
                yaw_rate = left;
            }
        }
        c.set_angular(u, yaw_rate, pitch_rate, 0.0, sim_world);
        t.revolve(yaw_rate * step, 0.0, 0.0);
        let r = forward(&t);
        let course = rotation(um_arctan2(-r.x, r.y), pitch_rate, 0.0);
        speed = brake * step + speed;
        let max = c.h.motion(u.obj, sim_world).linear.max;
        if max < speed {
            speed = max;
        }
        set_velocity(c, u, speed, sim_world);
        let r = course.apply_vector(fwd(speed * step));
        new = add(l, r);
    }
    let tile = c.h.fall_tile(AircraftFall { plane: None, from: l, moved: !landed }, &mut new, sim_world);
    set_position(&mut t, new);
    if !landed && new.z <= 0.0 {
        c.h.set_animation(u.obj, 5, -1, false, sim_world);
        splash = class.has_splash_effect != 0;
    }
    c.h.aircraft_contact(
        u.obj,
        AircraftContact { tile, at: new, plane: false, splash, death: class.has_death_effect != 0, decal: false },
        sim_world,
    );
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// `EEPMHelicopter::Collide`: the helicopter pushed off the living collidable flying units on the tiles it covers
/// (`Push`, which never ends the walk).
pub(crate) fn heli_collide(c: &mut Ctx, _k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let (min_x, max_x, min_y, max_y, _) = crate::units::pm_ground::sphere_tiles(c, u, sim_world);
    'tiles: for i in min_x..=max_x {
        for j in min_y..=max_y {
            for unit in c.h.occupants(i, j, sim_world) {
                if unit == u.obj {
                    continue;
                }
                let Some(other) = c.h.collision_candidate(unit, sim_world) else { continue };
                if other.flies {
                    let o = c.h.view(other.body);
                    if push(c, u, o, sim_world) {
                        break 'tiles;
                    }
                }
            }
        }
    }
}

/// `EEPMHelicopter::Step4`: speed, turn and pitch slowed to a hover (levelled once stopped), the bob taken out and
/// put back.
pub(crate) fn heli_step4(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    remove_bob(c, k, u, sim_world);
    let mut t = c.h.location(u.obj, sim_world);
    let (speed, yaw_rate) = read_cx(c, u, |cx| (cx.velocity, cx.angular_velocity.yaw), sim_world);
    if speed == 0.0 && yaw_rate == 0.0 {
        let yaw = heading(&t);
        ypr(&mut t, yaw, 0.0, 0.0);
    } else {
        let mut l = position(&t);
        let sample = c.h.motion(u.obj, sim_world);
        let brake = sample.linear.accel;
        let mut speed = sample.speed;
        let step = c.t.tick_seconds;
        let (yaw_rate, yaw) = spin_down(c, u, sim_world);
        let current = rd!(sim_world, c, u, orientation).pitch;
        let (pitch_rate, pitch) = approach_pitch(c, k, u, current, 0.0, sim_world);
        c.set_angular(u, yaw_rate, pitch_rate, 0.0, sim_world);
        ypr(&mut t, yaw, pitch, 0.0);
        speed = speed - step * brake;
        if speed < 0.0 {
            speed = 0.0;
        }
        let max = c.h.motion(u.obj, sim_world).linear.max;
        if max < speed {
            speed = max;
        }
        set_velocity(c, u, speed, sim_world);
        let mv = t.apply_vector(fwd(speed * step));
        l = add(l, mv);
        clip_step(c, k, u, mv, &mut l, sim_world);
        set_position(&mut t, l);
        let bank = compute_pitch(c, k, u, pitch, sim_world);
        let roll = compute_roll(c, k, u, yaw_rate, sim_world);
        ypr(&mut t, yaw, bank, roll);
    }
    c.h.set_transformation(u.obj, &t, sim_world);
    apply_bob(c, k, u, sim_world);
}

/// `EEPMHelicopter::Step5`: a stopped helicopter turned to its location goal's facing (a moving one slows first).
pub(crate) fn heli_step5(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let Some((goal_yaw, velocity)) = c.h.motion_goal(u.obj, sim_world).facing else { return };
    if velocity != 0.0 {
        step4(c, k, u, sim_world);
        return;
    }
    remove_bob(c, k, u, sim_world);
    let mut t = c.h.location(u.obj, sim_world);
    let o = rd!(sim_world, c, u, orientation);
    ypr(&mut t, o.yaw, o.pitch, o.roll);
    let (pitch_rate, pitch) = approach_pitch(c, k, u, o.pitch, 0.0, sim_world);
    let current = heading(&t);
    let (_, yaw_rate, yaw) = turn_toward_angle(c, u, current, goal_yaw, false, sim_world);
    c.set_heading(u, yaw_rate, pitch_rate, yaw, pitch, sim_world);
    let bank = compute_pitch(c, k, u, pitch, sim_world);
    let roll = compute_roll(c, k, u, yaw_rate, sim_world);
    ypr(&mut t, yaw, bank, roll);
    c.h.set_transformation(u.obj, &t, sim_world);
    apply_bob(c, k, u, sim_world);
}

// ---- EEPMAirplane, EEPMAirAnimal

/// The carrier aircraft's size by height (`air_traffic_type` 2 or 4; the air animal's 2 alone, with no floor at 0):
/// full at cruise altitude, shrinking to half below it.
impl crate::units::step::UnitStep<'_> {
    pub(super) fn carrier_pose(self, animal: bool) -> GeTransformation {
        let Some(id) = self.key else { return GeTransformation::default() };
        let Some(unit) = self.world.units().get(id) else { return GeTransformation::default() };
        let pose = unit.physical_model.location;
        let Some(class) = unit.unit.unit_class.and_then(|id| self.world.class(id)) else { return pose };
        let traffic = class.fields.air_traffic_type;
        if traffic != 2 && (animal || traffic != 4) {
            return pose;
        }
        let z = pose.z();
        let altitude = class.fields.cruise_altitude;
        let scale = crate::world::UnitView::from_world_handle(self.world, self.handle)
            .and_then(|u| u.stats())
            .map_or(0., |s| s.upgrade().fields.scale);
        let adjusted = if z >= altitude {
            scale
        } else if animal || z >= 0. {
            let mut s = z / altitude * 0.5;
            s += 0.5;
            s * scale
        } else {
            scale * 0.5
        };
        if let Some(u) = self.world.units_mut().get_mut(id) {
            u.physical_model.scale = adjusted;
        }
        pose
    }
}

// ---- the carrier planes' deck walk (EEPMAirplane's; the carrier model's tag points through the host)

impl AirRoute {
    pub(super) fn may_dock(&self) -> bool {
        matches!(self.traffic, 2 | 4)
            && self.carrier.is_some()
            && matches!(self.command, EEUnitActionID::kActionTaxi | EEUnitActionID::kActionBrake)
            && self.clearance
    }
}

pub(super) fn follow_route(c: &mut Ctx, u: EeUnitsPmUnit, sim_world: &mut crate::World) -> AircraftStart {
    let route = c.h.air_route(u.obj, sim_world);
    if let Some(tags) = docked(c, &route, sim_world) {
        follow_carrier(c, u, &route, tags, sim_world);
    }
    AircraftStart::from_route(&route)
}

/// `EEPMAirplane::IsDocked` (0x5581a0): a carrier plane (air traffic 2 or 4) with a carrier, taxiing or braking with
/// clearance, whose path does not start at the deck tag point (2) yet; without a tag list the deck point is the
/// carrier's position at height 1.
pub(crate) fn docked(c: &mut Ctx, route: &AirRoute, sim_world: &crate::World) -> Option<CarrierDeck> {
    if !route.may_dock() {
        return None;
    }
    let t = route.carrier_pose;
    let next = route.next;
    let tags = route
        .carrier
        .and_then(|carrier| c.h.carrier_deck(carrier, sim_world))
        .unwrap_or_else(|| CarrierDeck { deck: Ge3DPoint { x: t.x(), y: t.y(), z: 1.0 }, start: None });
    let deck = tags.deck;
    (next.x != deck.x || next.y != deck.y || next.z != deck.z).then_some(tags)
}

/// `EEPMAirplane::FollowCarrier` (0x557999): a docked plane kept on its carrier's deck between the tag points 0 and
/// 2, at its path's distance from the deck point.
pub(crate) fn follow_carrier(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    route: &AirRoute,
    tags: CarrierDeck,
    sim_world: &mut crate::World,
) {
    let CarrierDeck { deck, start: Some(start) } = tags else { return };
    let carrier_t = route.carrier_pose;
    let next = route.next;
    let here = position(&route.location);
    let walked = here.distance_to(next);
    let distance = start.distance_to(deck) - walked;
    orient_on_carrier(c, u, &carrier_t, start, distance, sim_world);
}

/// `EEPMAirplane::OrientOnCarrier` (0x5582d6): the plane at an offset along the carrier from a deck point (the
/// carrier's axes there), with its home base's orientation, onto its tile, facing so, routed on.
fn orient_on_carrier(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    carrier: &GeTransformation,
    p: Ge3DPoint,
    offset: f32,
    sim_world: &mut crate::World,
) {
    let mut t = *carrier;
    t.m[0][3] = p.x;
    t.m[1][3] = p.y;
    t.m[2][3] = p.z;
    let at = t.apply_point(Ge3DPoint { x: 0.0, y: offset, z: 0.0 });
    let mut t = *carrier;
    t.m[0][3] = at.x;
    t.m[1][3] = at.y;
    t.m[2][3] = at.z;
    c.h.update_tile(u.obj, &t, sim_world);
    c.h.route_dock_waypoint(u.obj, t.orientation(), sim_world);
}

/// `EEPMAirplane::Step0` (`EEPMAirAnimal::Step0` with `animal`: no descent floor, no roll kept): toward its next
/// waypoint at its height (straight on without one), following its carrier while docked; arrived when close.
fn fly_step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, animal: bool, sim_world: &mut crate::World) {
    let AircraftStart { command, pose: mut t, .. } = c.h.aircraft_start(u.obj, true, sim_world);
    let step = c.t.tick_seconds;
    let mut l = position(&t);
    let o = rd!(sim_world, c, u, orientation);
    ypr(&mut t, o.yaw, o.pitch, o.roll);
    c.h.set_location(u.obj, &t, sim_world);
    let mut target;
    let distance;
    if let Some(next) = c.h.waypoint_leg(u.obj, sim_world).map(|leg| leg.target) {
        target = next;
        target.z = rd!(sim_world, c, u, height);
        let d = l.distance_to(target);
        if d < 0.05 {
            distance = 0.0;
            l = target;
        } else {
            distance = d;
        }
    } else {
        let mv = t.apply_vector(fwd(1.0));
        target = add(l, mv);
        target.z = rd!(sim_world, c, u, height);
        distance = l.distance_to(target);
    }
    let (turn, yaw_rate, yaw) = turn_toward(c, k, u, l, target, false, sim_world);
    let (pitch_rate, pitch) = pitch_toward_slope(c, k, u, l, target, distance, sim_world);
    write_cx(
        c,
        u,
        |cx| {
            let roll = if animal { 0.0 } else { cx.roll };
            cx.angular_velocity = GeOrientation { yaw: yaw_rate, pitch: pitch_rate, roll: 0. };
            cx.orientation = GeOrientation { yaw, pitch, roll };
        },
        sim_world,
    );
    ypr(&mut t, yaw, pitch, 0.0);
    let speed = accelerate(c, k, u, distance, turn, sim_world);
    set_velocity(c, u, speed, sim_world);
    let mv = t.apply_vector(fwd(speed * step));
    l = add(l, mv);
    if !animal && (command == EEUnitActionID::kActionDescend || command == EEUnitActionID::kActionContinueToDescend) {
        let ground = c.h.ground_point(Ge3DPoint::new(l.x, l.y, 0.), GroundSurface::Mesh, sim_world).z;
        if l.z < ground {
            l.z = ground;
        }
    }
    set_position(&mut t, l);
    let bank = compute_pitch(c, k, u, pitch, sim_world);
    let roll_offset = compute_roll(c, k, u, yaw_rate, sim_world);
    let roll = if animal { roll_offset } else { rd!(sim_world, c, u, roll) + roll_offset };
    ypr(&mut t, yaw, bank, roll);
    c.h.update_tile(u.obj, &t, sim_world);
    c.set_has_arrived(u, distance, sim_world);
}

pub(crate) fn airplane_step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    fly_step0(c, k, u, false, sim_world);
}

pub(crate) fn air_animal_step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    fly_step0(c, k, u, true, sim_world);
}

/// `EEPMAirplane::Step1` (the air animal's too): toward the unit it attacks (or five tiles straight on without one),
/// turning with its facing offset.
pub(crate) fn airplane_step1(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.aircraft_start(u.obj, false, sim_world).pose;
    let mut l = position(&t);
    let step = c.t.tick_seconds;
    let attack = c.h.motion_goal(u.obj, sim_world).attack;
    let mut target = Ge3DPoint::default();
    if attack.unit.is_some() {
        target = attack.point;
        target.z = rd!(sim_world, c, u, height);
    } else {
        let mut mv = t.apply_vector(fwd(5.0));
        mv.z = 0.0;
        target.z = l.z;
        target.x = mv.x + l.x;
        target.y = mv.y + l.y;
    }
    let distance = l.distance_to(target);
    let (turn, yaw_rate, yaw) = turn_toward(c, k, u, l, target, true, sim_world);
    let (pitch_rate, pitch) = pitch_toward_slope(c, k, u, l, target, distance, sim_world);
    c.set_heading(u, yaw_rate, pitch_rate, yaw, pitch, sim_world);
    ypr(&mut t, yaw, pitch, 0.0);
    let speed = accelerate(c, k, u, distance, turn, sim_world);
    set_velocity(c, u, speed, sim_world);
    let mv = t.apply_vector(fwd(speed * step));
    l = add(l, mv);
    set_position(&mut t, l);
    let bank = compute_pitch(c, k, u, pitch, sim_world);
    let roll = rd!(sim_world, c, u, roll) + compute_roll(c, k, u, yaw_rate, sim_world);
    ypr(&mut t, yaw, bank, roll);
    c.h.update_tile(u.obj, &t, sim_world);
}

/// `EEPMAirplane::SpeedMode` (`EEPMAirAnimal`'s with `animal`: only traffic type 2 is carried, any path length):
/// slowing (4) above 3/4 of top speed plus the carrier's on a descent or brake (the base mode asked all the same),
/// the base mode when taxiing (not carried), else cruising (3).
pub(crate) fn airplane_speed_mode(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    distance: f32,
    turn: f32,
    sim_world: &crate::World,
) -> MotionMode {
    let animal = k == Kind::AirAnimal;
    let route = c.h.air_route(u.obj, sim_world);
    let limit = route.max_velocity * 0.75 + route.carrier_speed;
    let carried = route.traffic == 2 || (!animal && route.traffic == 4);
    let waypoints = route.waypoints;
    let command = route.command;
    let near_end = animal || (!carried && waypoints <= 6) || (carried && waypoints <= 3);
    if near_end
        && (command == EEUnitActionID::kActionDescend
            || command == EEUnitActionID::kActionContinueToDescend
            || command == EEUnitActionID::kActionBrake
            || command == EEUnitActionID::kActionContinueToBrake)
    {
        speed_mode_with(c, u, false, distance, turn, sim_world);
        return if rd!(sim_world, c, u, velocity) > limit { MotionMode::Brake } else { MotionMode::Accelerate };
    }
    if command == EEUnitActionID::kActionTaxi && !carried {
        return speed_mode_with(c, u, false, distance, turn, sim_world);
    }
    MotionMode::Accelerate
}

/// `EEPMAirplane::Step2` (the air animal's too): the shot-down plane pitched down and rolled, accelerating, a
/// splash on reaching water, stopped with its death effect and impact decal on hitting the ground.
pub(crate) fn airplane_step2(c: &mut Ctx, _k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut new = Ge3DPoint::default();
    let step = c.t.tick_seconds;
    let stats = c.h.stats(u.obj, sim_world);
    let mut max_rate = stats.max_angular_velocity;
    let mut accel = stats.angular_acceleration;
    let sample = c.h.motion(u.obj, sim_world);
    let brake = sample.linear.accel;
    let mut speed = sample.speed;
    let rate = sample.angular_velocity;
    let mut roll_rate = rate.roll;
    let mut pitch_rate = rate.pitch;
    let yaw_rate = rate.yaw;
    let landing = c.h.command_type(u.obj, sim_world) == EEUnitActionID::kActionFadingOutInSpace;
    let class = c.h.class(u.obj, sim_world);
    let mut t = c.h.aircraft_start(u.obj, false, sim_world).pose;
    let l = position(&t);
    let airborne = l.z > 0.0;
    let mut splash = false;
    let r = forward(&t);
    let heading = um_arctan2(-r.x, r.y);
    let pitch = um_arccos(-r.z) - HALF_PI;
    let mut roll = rd!(sim_world, c, u, f220);
    if airborne || landing {
        pitch_rate = pitch_rate - accel * step;
        if pitch_rate < -max_rate {
            pitch_rate = -max_rate;
        }
        let mut new_pitch = pitch_rate * step + pitch;
        if new_pitch < -1.256_637_1 {
            new_pitch = -1.256_637_1;
        }
        accel = accel * 4.0;
        max_rate = max_rate * 4.0;
        if yaw_rate < 0.0 {
            roll_rate = roll_rate - accel * step;
            accel = -max_rate;
            if roll_rate < accel {
                roll_rate = accel;
            }
        } else {
            roll_rate = accel * step + roll_rate;
            if roll_rate > max_rate {
                roll_rate = max_rate;
            }
        }
        roll = roll_rate * step + roll;
        c.set_angular(u, yaw_rate, pitch_rate, roll_rate, sim_world);
        ypr(&mut t, heading, new_pitch, roll);
        if rd!(sim_world, c, u, f220) != roll {
            wr!(sim_world, c, u, f220, roll);
        }
        speed = brake * step + speed;
        if stats.max_velocity < speed {
            speed = stats.max_velocity;
        }
        set_velocity(c, u, speed, sim_world);
        let r = t.apply_vector(fwd(speed * step));
        new = add(l, r);
    } else {
        ypr(&mut t, 0.0, -HALF_PI, 0.0);
        new.x = l.x;
        new.y = l.y;
        new.z = l.z - step * 0.5;
    }
    let tile =
        c.h.fall_tile(AircraftFall { plane: Some(u.obj), from: l, moved: airborne || landing }, &mut new, sim_world);
    set_position(&mut t, new);
    let above = new.z > 0.0;
    if airborne && !above && !landing {
        c.h.set_animation(u.obj, 5, -1, false, sim_world);
        splash = class.has_splash_effect != 0;
    }
    c.h.aircraft_contact(
        u.obj,
        AircraftContact {
            tile,
            at: new,
            plane: true,
            splash,
            death: class.has_death_effect != 0,
            decal: class.has_shell_hole_effect != 0,
        },
        sim_world,
    );
    c.h.update_tile(u.obj, &t, sim_world);
}

/// `EEPMAirplane::Step4` (the air animal's too): speed and turn slowed to a stop, moved and turned by what is left.
pub(crate) fn airplane_step4(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let AircraftStart { mut yaw_rate, pose: t, .. } = c.h.aircraft_start(u.obj, true, sim_world);
    let step = c.t.tick_seconds;
    let mut l = position(&t);
    let current = heading(&t);
    let angular = c.h.stats(u.obj, sim_world).angular_acceleration;
    if yaw_rate < 0.0 {
        yaw_rate = angular * step + yaw_rate;
        if yaw_rate > 0.0 {
            yaw_rate = 0.0;
        }
    } else if yaw_rate > 0.0 {
        yaw_rate = yaw_rate - angular * step;
        if yaw_rate < 0.0 {
            yaw_rate = 0.0;
        }
    } else {
        yaw_rate = 0.0;
    }
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    let new_heading = yaw_rate * step + current;
    let mut turn = rotation(new_heading, 0.0, rd!(sim_world, c, u, roll));
    let sample = c.h.motion(u.obj, sim_world);
    let speed = if sample.speed > 0.0 {
        let mut s = sample.speed - sample.linear.accel * step;
        if s < 0.0 {
            s = 0.0;
        }
        let max = sample.linear.max;
        if max < s {
            s = max;
        }
        s
    } else {
        0.0
    };
    set_velocity(c, u, speed, sim_world);
    if yaw_rate == 0.0 && speed == 0.0 {
        return;
    }
    let r = turn.apply_vector(fwd(speed * step));
    l = add(l, r);
    set_position(&mut turn, l);
    let bank = compute_pitch(c, k, u, 0.0, sim_world);
    let roll_offset = compute_roll(c, k, u, yaw_rate, sim_world);
    ypr(&mut turn, new_heading, bank, rd!(sim_world, c, u, roll) + roll_offset);
    c.h.update_tile(u.obj, &turn, sim_world);
}

impl crate::units::step::UnitStep<'_> {
    /// Tile updates may change the unit or its class. Reacquire the current
    /// unit, apply the deck orientation and copy the route receiver.
    pub(super) fn orient_on_deck(&mut self, orientation: GeOrientation) -> Option<crate::ids::UnitClassHandle> {
        self.world.unit_diagnostics.physics.deck_walk();
        let unit = self.key.and_then(|id| self.world.units_mut().get_mut(id))?;
        unit.complex.orientation = orientation;
        let class = unit.unit.unit_class;
        class.and_then(|id| self.world.class(id)).map(|c| c.as_handle())
    }
}
