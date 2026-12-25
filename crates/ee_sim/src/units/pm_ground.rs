//! The physics models on the ground and in the water: `EEPMLand` (and `EEPMHovercraft`, the same bodies), `EEPMNaval`,
//! `EEPMSubmergedNaval`, `EEPMSeaAnimal`, `EEPMSpaceship` (its bodies are the ship's with the roll kept and the
//! height of its class) and `EEPMBuilding`'s collapse (pm.rs has the dispatch and the base model).

#![allow(
    clippy::neg_cmp_op_on_partial_ord,
    clippy::assign_op_pattern,
    clippy::manual_clamp,
    clippy::approx_constant,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::needless_late_init,
    // the C++'s range tests as written; `c_long` is `i32` on Windows and `i64` on Linux
    clippy::manual_range_contains,
    clippy::unnecessary_cast
)]

use crate::unit_ids::EEUnitCategory;
use crate::world::unit_fields::TurnOrder;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um::{floor, um_arccos, um_arctan2};
use ee_data::known;

use crate::ids::{ClassId, UnitHandle};
use crate::units::pm::*;

/// The unit or point a step turns to (`Step1`): the attacked unit (its location, or its tile's centre when it is no
/// complex unit: `with_tile`), the calamity's location (`calamity`: the helicopter's), the healed unit, else the
/// goal's location; z 0. The second value: the attacked unit is a planet spaceship (the spaceship's test).
pub(crate) fn step1_target(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    with_tile: bool,
    calamity: bool,
    sim_world: &mut crate::World,
) -> (Ge3DPoint, bool) {
    let goal = c.h.sample_goal(u.obj, MotionAim::Turn { with_tile, calamity }, sim_world);
    let attack = goal.attack;
    if attack.unit.is_some() && (attack.complex || with_tile) {
        return (attack.point, attack.planet);
    }
    let target = goal.heal.unwrap_or(goal.location);
    (target, false)
}

/// The ground under the land unit's new point (its class's cruise altitude when it swims), the heading's
/// orientation kept or tilted with the terrain, the step's tail of every land step.
#[allow(clippy::too_many_arguments)]
fn land_place(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    mut t: ee_base::math::types::GeTransformation,
    mut new: ee_base::math::types::GeTransformation,
    l: Ge3DPoint,
    yaw: f32,
    moved: bool,
    sim_world: &crate::World,
) -> ee_base::math::types::GeTransformation {
    let class = c.h.class(u.obj, sim_world);
    let ground =
        c.h.ground_point(l, GroundSurface::Land { unit: u.obj, cruise_altitude: class.cruise_altitude }, sim_world);
    if class.pitches_with_terrain == 0 && class.rolls_with_terrain == 0 {
        if moved {
            t = new;
        } else {
            ypr(&mut t, yaw, 0.0, 0.0);
        }
    } else {
        set_position(&mut new, ground);
        let (pitch, roll) =
            c.h.terrain_slopes(&new, class.pitches_with_terrain != 0, class.rolls_with_terrain != 0, sim_world);
        ypr(&mut t, yaw, pitch, roll);
    }
    set_position(&mut t, ground);
    t
}

/// `EEPMLand::Step0`: toward the next waypoint: turned, accelerated, the step clipped against blocked tiles and set
/// on the ground (tilted with the terrain when the class does); arrived when close.
pub(crate) fn land_step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let Some(RouteLeg { location: t, mut target, .. }) = c.h.waypoint_leg(u.obj, sim_world) else { return };
    let mut l = Ge3DPoint { x: t.x(), y: t.y(), z: 0.0 };
    let step = c.t.tick_seconds;
    target.z = 0.0;
    let distance = flat_distance(target, l);
    let (turn, yaw_rate, yaw) = turn_toward(c, k, u, l, target, false, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    let new = rotation(yaw, 0.0, 0.0);
    let speed = accelerate(c, k, u, distance, turn, sim_world);
    set_velocity(c, u, speed, sim_world);
    let mv = new.apply_vector(fwd(speed * step));
    l = add(l, mv);
    let moved = clip_step(c, k, u, mv, &mut l, sim_world);
    let t = land_place(c, u, t, new, l, yaw, moved, sim_world);
    c.set_has_arrived(u, distance, sim_world);
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// `EEPMLand::Step1`: turned toward the unit it attacks or heals (or its goal location) while braking, on the
/// ground; a unit with model parts only spins its turn down.
pub(crate) fn land_step1(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let t = c.h.location(u.obj, sim_world);
    let mut l = Ge3DPoint { x: t.x(), y: t.y(), z: 0.0 };
    let sample = c.h.motion(u.obj, sim_world);
    let brake = sample.linear.accel;
    let speed = sample.speed;
    let step = c.t.tick_seconds;
    let (mut target, _) = step1_target(c, u, true, false, sim_world);
    target.z = 0.0;
    let (yaw_rate, yaw) = braking_turn(c, k, u, l, target, false, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    let new = rotation(yaw, 0.0, 0.0);
    // `kPMLandBrakeFactor * theStep`: 1.0f times the step is the step
    let mut new_speed = speed - step * brake;
    if new_speed < 0.0 {
        new_speed = 0.0;
    }
    set_velocity(c, u, new_speed, sim_world);
    let mv = new.apply_vector(fwd(new_speed * step));
    l = add(l, mv);
    let moved = clip_step(c, k, u, mv, &mut l, sim_world);
    let t = land_place(c, u, t, new, l, yaw, moved, sim_world);
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// `EEPMLand::Step4`: speed and turn braked toward a stop, still moved by what is left, on the ground; nothing more
/// once both are zero.
pub(crate) fn land_step4(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let t = c.h.location(u.obj, sim_world);
    let mut l = Ge3DPoint { x: t.x(), y: t.y(), z: 0.0 };
    let step = c.t.tick_seconds;
    let (yaw_rate, yaw) = spin_down_at(c, u, &t, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    let new = rotation(yaw, 0.0, 0.0);
    let speed = brake_speed(c, u, step, sim_world);
    set_velocity(c, u, speed, sim_world);
    if yaw_rate == 0.0 && speed == 0.0 {
        return;
    }
    let mv = new.apply_vector(fwd(speed * step));
    l = add(l, mv);
    let moved = clip_step(c, k, u, mv, &mut l, sim_world);
    let t = land_place(c, u, t, new, l, yaw, moved, sim_world);
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// `Step4`'s braked speed (`GetAcceleration() * kPMLandBrakeFactor * theStep`: the factor 1 changes no bit), capped
/// at the top speed; 0 when not moving forward.
fn brake_speed(c: &mut Ctx, u: EeUnitsPmUnit, step: f32, sim_world: &crate::World) -> f32 {
    let sample = c.h.motion(u.obj, sim_world);
    let mut speed = sample.speed;
    if speed > 0. {
        speed = speed - sample.linear.accel * step;
        if speed < 0.0 {
            speed = 0.0;
        }
        let max = sample.linear.max;
        if max < speed {
            speed = max;
        }
        speed
    } else {
        0.0
    }
}

/// `EEPMLand::Step5`: a stopped land unit turned in place to its location goal's facing (tilted with the terrain);
/// a moving one brakes first; nothing without a location goal.
pub(crate) fn land_step5(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let Some((goal_yaw, velocity)) = c.h.motion_goal(u.obj, sim_world).facing else { return };
    if velocity != 0.0 {
        step4(c, k, u, sim_world);
        return;
    }
    let current = heading(&t);
    let (_, yaw_rate, yaw) = turn_toward_angle(c, u, current, goal_yaw, false, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    ypr(&mut t, yaw, 0.0, 0.0);
    let class = c.h.class(u.obj, sim_world);
    if class.pitches_with_terrain != 0 || class.rolls_with_terrain != 0 {
        let (pitch, roll) =
            c.h.terrain_slopes(&t, class.pitches_with_terrain != 0, class.rolls_with_terrain != 0, sim_world);
        ypr(&mut t, yaw, pitch, roll);
    }
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// The ship models' tile test (`EEPMNaval`, `EEPMSubmergedNaval`): the shallows' AI value against the unit's water
/// state, then the tile's units.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shore {
    /// `EEPMLand`: no water test; an unbuilt land building does not block
    Land,
    /// the ships: the AI value's water test
    Water,
}

/// The land and ships' `ClipStep`: the step onto a new tile checked (terrain, edge, the shallows, blocking units,
/// diagonal corners); blocked, retried without the x, then without the y part, else undone; a blocker on the
/// waypoint's own tile becomes the blocking unit (collision state 2) and the step is undone. Whether the step
/// stands; `slowed_time` is what a retried step adds to the collision time (the land's tick, the ships' 0.33 of it).
fn tile_clip_step(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    mv: GeVector,
    io: &mut Ge3DPoint,
    shore: Shore,
    sim_world: &mut crate::World,
) -> (bool, bool) {
    let mut x = floor(io.x);
    let mut y = floor(io.y);
    let mut tried_x = false;
    let mut tried_y = false;
    let mut tile = c.h.step_tile(u.obj, [x, y], sim_world);
    let mut result = tile != StepTile::Missing;
    if tile != StepTile::Missing {
        loop {
            if !result {
                break;
            }
            if tile == StepTile::Current {
                break;
            }
            // A slide probes a different tile. Only its first impassable
            // occupant can block the waypoint, never a previous probe.
            let mut blocker = None;
            result = false;
            if let StepTile::Open(ai_value) = tile {
                result = true;
                if shore == Shore::Water && ai_value != 0 {
                    let water = rd!(sim_world, c, u, water_state);
                    result = if ai_value < 0 { water == 0 } else { water != 3 };
                }
                if result {
                    for unit in c.h.occupants(x, y, sim_world) {
                        result = c.h.passable_by(unit, u.obj, sim_world)
                            || (shore == Shore::Land && c.h.unbuilt_land_building(unit, sim_world));
                        if !result {
                            blocker = Some(unit);
                            break;
                        }
                    }
                    if result {
                        let (_, ux, uy) = c.h.rts_summary(u.obj, sim_world);
                        if ux != x
                            && uy != y
                            && !c.h.can_stand_on(u.obj, x, uy, sim_world)
                            && !c.h.can_stand_on(u.obj, ux, y, sim_world)
                        {
                            result = false;
                        }
                        if result {
                            break;
                        }
                    }
                }
            }
            if let Some(blocker) = blocker {
                if c.h
                    .waypoint_leg(u.obj, sim_world)
                    .map(|leg| leg.target)
                    .is_some_and(|target| floor(target.x) == x && floor(target.y) == y)
                {
                    c.h.blocked(u.obj, Blocked::Waypoint(blocker), sim_world);
                    io.x = io.x - mv.x;
                    io.y = io.y - mv.y;
                    io.z = io.z - mv.z;
                    // A fully blocked step needs the same retry accounting as a slide.
                    return (false, true);
                }
            }
            if !tried_x {
                io.x = io.x - mv.x;
                x = floor(io.x);
                tile = c.h.step_tile(u.obj, [x, y], sim_world);
                result = tile != StepTile::Missing;
                tried_x = true;
            } else if !tried_y {
                io.x = io.x + mv.x;
                io.y = io.y - mv.y;
                x = floor(io.x);
                y = floor(io.y);
                tile = c.h.step_tile(u.obj, [x, y], sim_world);
                result = tile != StepTile::Missing;
                tried_y = true;
            } else {
                io.x = io.x - mv.x;
                tile = StepTile::Missing;
            }
            if tile == StepTile::Missing {
                break;
            }
        }
    } else {
        io.x = io.x - mv.x;
        io.y = io.y - mv.y;
        result = false;
    }
    (result, tried_x || tried_y)
}

/// Return whether the step stands and whether it charged a retry. The
/// submarine adjusts dive depth before the shared collision timer update.
pub(super) fn terrain_clip(
    c: &mut Ctx,
    kind: Kind,
    u: EeUnitsPmUnit,
    mv: GeVector,
    io: &mut Ge3DPoint,
    sim_world: &mut crate::World,
) -> (bool, bool) {
    let shore = if matches!(kind, Kind::Land | Kind::Hovercraft) { Shore::Land } else { Shore::Water };
    let (mut result, retried) = tile_clip_step(c, u, mv, io, shore, sim_world);
    if result {
        result = clip_step_base(c, mv, io, sim_world);
    }
    if kind.is_submerged() {
        io.z = c.h.location(u.obj, sim_world).z();
        if rd!(sim_world, c, u, current_physics_action) == 0 {
            c.h.adjust_dive_depth(u.obj, io, sim_world);
        }
    }
    (result, retried)
}

/// `EEPMSpaceship::ClipStep`: terrain, edge and diagonal corners (units never block), retried without x, then y,
/// else undone; a retried step counts 0.33 tick.
pub(super) fn spaceship_clip_step(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    mv: GeVector,
    io: &mut Ge3DPoint,
    sim_world: &crate::World,
) -> (bool, bool) {
    let mut x = floor(io.x);
    let mut y = floor(io.y);
    let mut tried_x = false;
    let mut tried_y = false;
    let mut tile = c.h.step_tile(u.obj, [x, y], sim_world);
    let mut result = tile != StepTile::Missing;
    if tile != StepTile::Missing {
        loop {
            if !result {
                break;
            }
            if tile == StepTile::Current {
                break;
            }
            if matches!(tile, StepTile::Open(_)) {
                let (_, ux, uy) = c.h.rts_summary(u.obj, sim_world);
                if ux == x || uy == y {
                    break;
                }
                if c.h.can_stand_on(u.obj, x, uy, sim_world) || c.h.can_stand_on(u.obj, ux, y, sim_world) {
                    break;
                }
            }
            result = false;
            if !tried_x {
                io.x = io.x - mv.x;
                x = floor(io.x);
                tile = c.h.step_tile(u.obj, [x, y], sim_world);
                result = tile != StepTile::Missing;
                tried_x = true;
            } else if !tried_y {
                io.x = io.x + mv.x;
                io.y = io.y - mv.y;
                x = floor(io.x);
                y = floor(io.y);
                tile = c.h.step_tile(u.obj, [x, y], sim_world);
                result = tile != StepTile::Missing;
                tried_y = true;
            } else {
                io.x = io.x - mv.x;
                tile = StepTile::Missing;
            }
            if tile == StepTile::Missing {
                break;
            }
        }
    } else {
        io.x = io.x - mv.x;
        io.y = io.y - mv.y;
        result = false;
    }
    if result {
        result = clip_step_base(c, mv, io, sim_world);
    }
    (result, tried_x || tried_y)
}

// ---- EEPMNaval

/// `EEPMNaval::Step0`: toward the next waypoint: turned, accelerated, clipped, arrived when close, bobbed.
pub(crate) fn naval_step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let Some(RouteLeg { location: mut t, mut target, .. }) = c.h.waypoint_leg(u.obj, sim_world) else { return };
    let mut l = Ge3DPoint { x: t.x(), y: t.y(), z: 0.0 };
    let step = c.t.tick_seconds;
    target.z = 0.0;
    let distance = flat_distance(target, l);
    let (turn, yaw_rate, yaw) = turn_toward(c, k, u, l, target, false, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    ypr(&mut t, yaw, 0.0, 0.0);
    let speed = accelerate(c, k, u, distance, turn, sim_world);
    set_velocity(c, u, speed, sim_world);
    let mv = t.apply_vector(fwd(speed * step));
    l = add(l, mv);
    let moved = clip_step(c, k, u, mv, &mut l, sim_world);
    set_position(&mut t, l);
    if !moved {
        ypr(&mut t, yaw, 0.0, 0.0);
    }
    c.set_has_arrived(u, distance, sim_world);
    c.h.set_transformation(u.obj, &t, sim_world);
    apply_bob(c, k, u, sim_world);
}

/// The braking ship turns toward its target unless its model has parts, in which case it only spins down.
pub(crate) fn naval_step1(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let mut l = Ge3DPoint { x: t.x(), y: t.y(), z: 0.0 };
    let sample = c.h.motion(u.obj, sim_world);
    let brake = sample.linear.accel;
    let speed = sample.speed;
    let step = c.t.tick_seconds;
    let (mut target, _) = step1_target(c, u, false, false, sim_world);
    target.z = 0.0;
    let (yaw_rate, yaw) = braking_turn(c, k, u, l, target, false, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    ypr(&mut t, yaw, 0.0, 0.0);
    let mut new = speed - step * brake;
    if new < 0.0 {
        new = 0.0;
    }
    set_velocity(c, u, new, sim_world);
    let mv = t.apply_vector(fwd(new * step));
    l = add(l, mv);
    let moved = clip_step(c, k, u, mv, &mut l, sim_world);
    set_position(&mut t, l);
    if !moved {
        ypr(&mut t, yaw, 0.0, 0.0);
    }
    c.h.set_transformation(u.obj, &t, sim_world);
    apply_bob(c, k, u, sim_world);
}

/// The ships' sinking (`EEPMNaval::Step2`, `EEPMSubmergedNaval::Step2`): the bow tipped toward `tip` up or down,
/// rolled (`roll_scale` times the pitch; the ship's only at a class scale up to 3), lowered faster the steeper.
fn sink(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, submarine: bool, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let l = position(&t);
    let mut rate = rd!(sim_world, c, u, angular_velocity);
    let class = c.h.class(u.obj, sim_world);
    let step = c.t.tick_seconds;
    let r = forward(&t);
    let yaw = um_arctan2(-r.x, r.y);
    let mut pitch = um_arccos(-r.z) - HALF_PI;
    let mut roll = 0.0f32;
    if submarine {
        if yaw >= -0.785_398_2 && yaw <= 2.356_194_5 && pitch < 0.314_159_27 {
            let (pr, p) = approach_pitch(c, k, u, pitch, 0.314_159_27, sim_world);
            rate.pitch = pr;
            pitch = p;
        } else if pitch > -0.314_159_27 {
            let (pr, p) = approach_pitch(c, k, u, pitch, -0.314_159_27, sim_world);
            rate.pitch = pr;
            pitch = p;
        }
        roll = if yaw >= -2.356_194_5 && yaw <= 0.785_398_2 { um_abs(pitch) * -5.0 } else { um_abs(pitch) * 5.0 };
    } else {
        if yaw < -0.785_398_2 || yaw > 2.356_194_5 || rate.pitch < 0.0 {
            if pitch > -1.256_637_1 {
                let (pr, p) = approach_pitch(c, k, u, pitch, -1.256_637_1, sim_world);
                rate.pitch = pr;
                pitch = p;
            }
        } else if pitch < 1.256_637_1 {
            let (pr, p) = approach_pitch(c, k, u, pitch, 1.256_637_1, sim_world);
            rate.pitch = pr;
            pitch = p;
        }
        if class.scale <= 3.0 {
            roll = if yaw >= -2.356_194_5 && yaw <= 0.785_398_2 { um_abs(pitch) * -0.5 } else { um_abs(pitch) * 0.5 };
        }
    }
    ypr(&mut t, yaw, pitch, roll);
    write_cx(c, u, |cx| cx.angular_velocity = rate, sim_world);
    let sink = um_abs(pitch);
    let p = Ge3DPoint { x: l.x, y: l.y, z: l.z - (sink * 0.318_309_87) * class.max_velocity * step };
    set_position(&mut t, p);
    c.h.set_transformation(u.obj, &t, sim_world);
}

pub(crate) fn naval_step2(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    sink(c, k, u, false, sim_world);
}

pub(crate) fn sub_step2(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    sink(c, k, u, true, sim_world);
}

/// `EEPMNaval::RemoveBob`: back at water level with no pitch or roll.
pub(crate) fn naval_remove_bob(c: &mut Ctx, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    t.m[2][3] = 0.0;
    let yaw = heading(&t);
    ypr(&mut t, yaw, 0.0, 0.0);
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// The ships' `Step4` (`EEPMNaval`, `EEPMSubmergedNaval`, `EEPMSpaceship`): speed and turn braked toward a stop,
/// moved by what is left; at a stop the ship is levelled (`RemoveBob`) or the submarine left as it is. The ship and
/// the spaceship are bobbed after (`ApplyBob`), the spaceship keeps its roll.
fn ship_step4(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let t = c.h.location(u.obj, sim_world);
    let mut l = Ge3DPoint { x: t.x(), y: t.y(), z: if k == Kind::Spaceship { t.z() } else { 0.0 } };
    let step = c.t.tick_seconds;
    let (yaw_rate, yaw) = spin_down_at(c, u, &t, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    let spaceship = k == Kind::Spaceship;
    let mut new = rotation(yaw, 0.0, if spaceship { rd!(sim_world, c, u, roll) } else { 0.0 });
    let sample = c.h.motion(u.obj, sim_world);
    let mut speed = sample.speed - sample.linear.accel * step;
    if speed < 0.0 {
        speed = 0.0;
    }
    let max = sample.linear.max;
    if max < speed {
        speed = max;
    }
    set_velocity(c, u, speed, sim_world);
    if yaw_rate == 0.0 && speed == 0.0 {
        if k.is_submerged() {
            return;
        }
        remove_bob(c, k, u, sim_world);
    } else {
        let mv = new.apply_vector(fwd(speed * step));
        l = add(l, mv);
        let moved = clip_step(c, k, u, mv, &mut l, sim_world);
        set_position(&mut new, l);
        if !moved {
            ypr(&mut new, yaw, 0.0, if spaceship { rd!(sim_world, c, u, roll) } else { 0.0 });
        }
        c.h.set_transformation(u.obj, &new, sim_world);
    }
    apply_bob(c, k, u, sim_world);
}

pub(crate) fn naval_step4(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    ship_step4(c, k, u, sim_world);
}

pub(crate) fn sub_step4(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    ship_step4(c, k, u, sim_world);
}

pub(crate) fn spaceship_step4(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    ship_step4(c, k, u, sim_world);
}

/// The ships' `Step5`: a stopped ship turned in place to its location goal's facing (the ship at water level, the
/// spaceship with its roll; both bobbed); a moving one brakes first; nothing without a location goal.
fn ship_step5(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let Some((goal_yaw, velocity)) = c.h.motion_goal(u.obj, sim_world).facing else { return };
    if velocity != 0.0 {
        step4(c, k, u, sim_world);
        return;
    }
    let current = heading(&t);
    let (_, yaw_rate, yaw) = turn_toward_angle(c, u, current, goal_yaw, false, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    let roll = if k == Kind::Spaceship { rd!(sim_world, c, u, roll) } else { 0.0 };
    ypr(&mut t, yaw, 0.0, roll);
    if k == Kind::Naval {
        t.m[2][3] = 0.0;
    }
    c.h.set_transformation(u.obj, &t, sim_world);
    apply_bob(c, k, u, sim_world);
}

pub(crate) fn naval_step5(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    ship_step5(c, k, u, sim_world);
}

pub(crate) fn sub_step5(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    ship_step5(c, k, u, sim_world);
}

pub(crate) fn spaceship_step5(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    ship_step5(c, k, u, sim_world);
}

// ---- EEPMSubmergedNaval, EEPMSeaAnimal

/// `EEPMSubmergedNaval::Step0`: as the ship's without the bob.
pub(crate) fn sub_step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let Some(RouteLeg { location: mut t, mut target, .. }) = c.h.waypoint_leg(u.obj, sim_world) else { return };
    let mut l = Ge3DPoint { x: t.x(), y: t.y(), z: 0.0 };
    let step = c.t.tick_seconds;
    target.z = 0.0;
    let distance = flat_distance(target, l);
    let (turn, yaw_rate, yaw) = turn_toward(c, k, u, l, target, false, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    ypr(&mut t, yaw, 0.0, 0.0);
    let speed = accelerate(c, k, u, distance, turn, sim_world);
    set_velocity(c, u, speed, sim_world);
    let mv = t.apply_vector(fwd(speed * step));
    l = add(l, mv);
    let moved = clip_step(c, k, u, mv, &mut l, sim_world);
    set_position(&mut t, l);
    if !moved {
        ypr(&mut t, yaw, 0.0, 0.0);
    }
    c.set_has_arrived(u, distance, sim_world);
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// `EEPMSubmergedNaval::Step1` (the sea animal's too): as the ship's without the bob.
pub(crate) fn sub_step1(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let mut l = Ge3DPoint { x: t.x(), y: t.y(), z: 0.0 };
    let sample = c.h.motion(u.obj, sim_world);
    let brake = sample.linear.accel;
    let speed = sample.speed;
    let step = c.t.tick_seconds;
    let (mut target, _) = step1_target(c, u, false, false, sim_world);
    target.z = 0.0;
    let (yaw_rate, yaw) = braking_turn(c, k, u, l, target, false, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    ypr(&mut t, yaw, 0.0, 0.0);
    let mut new = speed - step * brake;
    if new < 0.0 {
        new = 0.0;
    }
    set_velocity(c, u, new, sim_world);
    let mv = t.apply_vector(fwd(new * step));
    l = add(l, mv);
    let moved = clip_step(c, k, u, mv, &mut l, sim_world);
    set_position(&mut t, l);
    if !moved {
        ypr(&mut t, yaw, 0.0, 0.0);
    }
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// `EEPMSubmergedNaval::Move`: the push applied (capped at the top speed) onto a tile it can stand on, at its dive
/// depth there; the push cleared.
pub(crate) fn sub_move(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    p: crate::units::motion::EeUnitsPush,
    sim_world: &mut crate::World,
) {
    if p.moving != 0 {
        let ty = floor(p.y);
        let tx = floor(p.x);
        let mut ok = c.h.can_stand_on(u.obj, tx, ty, sim_world);
        let (_, ux, uy) = c.h.rts_summary(u.obj, sim_world);
        if ok
            && (ux as i64 - tx as i64).abs() == 1
            && (uy as i64 - ty as i64).abs() == 1
            && !c.h.can_stand_on(u.obj, tx, uy, sim_world)
            && !c.h.can_stand_on(u.obj, ux, ty, sim_world)
        {
            ok = false;
        }
        if ok {
            let result = c.h.push_to(
                u.obj,
                PushMove { xy: [p.x, p.y], elapsed: c.t.tick_time, kind: PushKind::Submerged },
                sim_world,
            );
            let mut l = result.point.unwrap_or_default();
            c.h.adjust_dive_depth(u.obj, &mut l, sim_world);
            c.h.set_location_point(u.obj, l, sim_world);
        }
    }
}

/// The tiles a unit's inner collision sphere covers (`Collide` of the submarine and the helicopter): the min and
/// max tiles in x and y, and the radius.
pub(crate) fn sphere_tiles(c: &mut Ctx, u: EeUnitsPmUnit, sim_world: &crate::World) -> (i32, i32, i32, i32, f32) {
    let radius = c.h.class(u.obj, sim_world).inner_collision_sphere;
    let l = c.h.location(u.obj, sim_world);
    let center = Ge2DPoint { x: l.x(), y: l.y() };
    let mut size = radius;
    if radius >= MINIMUM_SPEED {
        size = radius + radius;
    }
    // `theSize * 0.5` and `< 0.5` in double: halving is exact, the same in f32
    let mut reach = size * 0.5;
    if reach < 0.5 {
        reach = 0.5;
    }
    (floor(center.x - reach), floor(center.x + reach), floor(center.y - reach), floor(center.y + reach), radius)
}

/// `EEPMSubmergedNaval::Collide`: against the living collidable submarines and sea animals on the covered tiles,
/// until a contact is handled.
pub(crate) fn sub_collide(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let (min_x, max_x, min_y, max_y, radius) = sphere_tiles(c, u, sim_world);
    'tiles: for i in min_x..=max_x {
        for j in min_y..=max_y {
            for unit in c.h.occupants(i, j, sim_world) {
                if unit == u.obj {
                    continue;
                }
                let Some(other) = c.h.collision_candidate(unit, sim_world) else { continue };
                if matches!(
                    other.category,
                    EEUnitCategory::kUnitCategorySubmergedNaval | EEUnitCategory::kUnitCategorySeaAnimal
                ) {
                    let o = c.h.view(other.body);
                    let hit = if other.radius >= MINIMUM_SPEED && radius >= MINIMUM_SPEED {
                        push_moving(c, k, u, o, sim_world)
                    } else {
                        push(c, u, o, sim_world)
                    };
                    if hit {
                        break 'tiles;
                    }
                }
            }
        }
    }
}

/// `EEPMSeaAnimal::Step0` (and the air animal's circling: `circling_turn`): toward the next waypoint in 3D (straight
/// on at its height without one), turning, pitching and banking; arrived when close; a ripple where it dives.
pub(crate) fn sea_animal_step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let step = c.t.tick_seconds;
    let mut l = position(&t);
    let old_z = l.z;
    let o = rd!(sim_world, c, u, orientation);
    ypr(&mut t, o.yaw, o.pitch, o.roll);
    c.h.set_location(u.obj, &t, sim_world);
    let mut target;
    let distance;
    if let Some(next) = c.h.waypoint_leg(u.obj, sim_world).map(|leg| leg.target) {
        target = next;
        let mut d = l.distance_to(target);
        if d < 0.05 {
            l = target;
            d = 0.0;
        }
        distance = d;
    } else {
        let mv = t.apply_vector(fwd(1.0));
        target = add(l, mv);
        target.z = rd!(sim_world, c, u, height);
        distance = l.distance_to(target);
    }
    let (turn, yaw_rate, yaw) = turn_toward(c, k, u, l, target, false, sim_world);
    let (pitch_rate, pitch) = pitch_toward_slope(c, k, u, l, target, distance, sim_world);
    c.set_heading(u, yaw_rate, pitch_rate, yaw, pitch, sim_world);
    ypr(&mut t, yaw, pitch, 0.0);
    let speed = accelerate(c, k, u, distance, turn, sim_world);
    set_velocity(c, u, speed, sim_world);
    let mv = t.apply_vector(fwd(speed * step));
    l = add(l, mv);
    set_position(&mut t, l);
    let bank = compute_pitch(c, k, u, pitch, sim_world);
    let roll = compute_roll(c, k, u, yaw_rate, sim_world);
    ypr(&mut t, yaw, bank, roll);
    c.h.update_tile(u.obj, &t, sim_world);
    let ripple = (old_z > 0.0 && l.z <= 0.0).then_some(Ge3DPoint { x: l.x, y: l.y, z: 0.0 });
    c.finish_motion(u, distance, ripple, sim_world);
}

/// `EEPMSeaAnimal::TurnToward` (the air animal's is the same body): toward the point in physics order 5; else
/// circling, the turn rate sped up one way in order 0, the other way else.
pub(crate) fn circling_turn(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    from: Ge3DPoint,
    to: Ge3DPoint,
    facing: bool,
    sim_world: &crate::World,
) -> (f32, f32, f32) {
    let step = c.t.tick_seconds;
    let stats = c.h.stats(u.obj, sim_world);
    let (accel, max) = (stats.angular_acceleration, stats.max_angular_velocity);
    let (state, rate) = read_cx(c, u, |cx| (cx.current_physics_order, cx.angular_velocity.yaw), sim_world);
    if state == TurnOrder::Ahead {
        return turn_toward_base(c, u, from, to, facing, sim_world);
    }
    let current = heading(&c.h.location(u.obj, sim_world));
    let new = if state == TurnOrder::Left {
        let mut new = rate - accel * step;
        if new < -max {
            new = -max;
        }
        new
    } else {
        let mut new = accel * step + rate;
        if new > max {
            new = max;
        }
        new
    };
    (0.0, new, new * step + current)
}

/// The leap's boost (`EEPMSeaAnimal::Accelerate` and `SpeedMode`): toward a raised first waypoint, the height to
/// climb times 1.15, at least 1, doubled.
fn leap_factor(height: f32) -> f32 {
    let mut factor = height * 1.15;
    if factor <= 1.0 {
        factor = 1.0;
    }
    factor + factor
}

/// `EEPMSeaAnimal::Accelerate`: the base's arithmetic over the top speed and acceleration a leap toward a raised
/// waypoint from near the surface boosts.
pub(crate) fn sea_animal_accelerate(
    c: &mut Ctx,
    k: Kind,
    u: EeUnitsPmUnit,
    distance: f32,
    turn: f32,
    sim_world: &crate::World,
) -> f32 {
    let sample = c.h.motion(u.obj, sim_world);
    let speed = sample.speed;
    let mut max_speed = sample.linear.max;
    let mut accel = sample.linear.accel;
    if let Some(leg) =
        c.h.waypoint_leg(u.obj, sim_world).filter(|l| l.count > 1 && l.target.z > 0.0 && l.location.z() < 0.3)
    {
        let factor = leap_factor(leg.target.z - leg.location.z());
        max_speed *= factor;
        accel *= factor;
    }
    let mode = speed_mode(c, k, u, distance, turn, sim_world);
    accelerate_with(c, u, speed, max_speed, accel, distance, mode, sim_world)
}

/// `EEPMSeaAnimal::SpeedMode`: brakes for sharp turns, near the path's end and on steep terrain; heights above or
/// below the surface scale its top speed and braking.
pub(crate) fn sea_animal_speed_mode(
    c: &mut Ctx,
    u: EeUnitsPmUnit,
    distance: f32,
    turn: f32,
    sim_world: &crate::World,
) -> MotionMode {
    let step = c.t.tick_seconds;
    let sample = c.h.motion(u.obj, sim_world);
    let mut brake = sample.linear.accel;
    let mut max_speed = sample.linear.max;
    let speed = sample.speed;
    let mut limit = distance;
    let penalty = sample.slope_penalty;
    let route = c.h.waypoint_leg(u.obj, sim_world).filter(|l| l.count > 1);
    if let Some(leg) = route {
        let first = leg.target.z;
        let z = leg.location.z();
        if first > 0.0 {
            let factor = leap_factor(first - z);
            max_speed *= factor;
            brake *= factor;
        } else if z > 0.015 {
            let mut factor = (z - 1.15) * 1.05;
            if factor <= 1.0 {
                factor = 1.0;
            }
            factor = factor + factor;
            max_speed *= factor;
            brake *= factor;
        }
    }
    let time = c.t.ticks_per_second;
    let ticks = sample.linear.inverse_accel * time * speed;
    let mut stop = (ticks + 1.0) * ticks * 0.5;
    stop = stop * (step * step) * brake;
    if stop < 0.0001 {
        stop = 0.0;
    }
    if distance > 0.5 {
        limit = 0.5;
    }
    let mut slide = sample.angular_velocity.yaw * (limit * 0.5) * step;
    if slide < 0.0 {
        slide = -slide;
    }
    let mut result = if turn < -0.785_398_2 || turn > 0.785_398_2 {
        if speed * step < slide {
            if (brake * step + speed) * step < slide {
                MotionMode::Accelerate
            } else {
                MotionMode::Hold
            }
        } else {
            MotionMode::Brake
        }
    } else {
        MotionMode::Accelerate
    };
    let remaining = route.map_or(distance, |leg| leg.remaining);
    if remaining <= stop {
        result = MotionMode::Brake;
    }
    if !(penalty < 1.0) {
        return result;
    }
    let location = c.h.location(u.obj, sim_world);
    let mut slope = c.h.terrain_slopes(&location, true, false, sim_world).0 * 1.909_859_3;
    if slope < 0.0 {
        slope = 0.0;
    } else if slope > 1.0 {
        slope = 1.0;
    }
    if rd!(sim_world, c, u, velocity) > (1.0 - slope * penalty) * max_speed {
        result = MotionMode::Brake;
    }
    result
}

// ---- EEPMSpaceship

/// `EEPMSpaceship::Step0`: toward its next waypoint at its height (a planet spaceship without one flies straight on
/// and pitches with the slope); arrived when close; its next height set.
pub(crate) fn spaceship_step0(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let mut l = position(&t);
    let step = c.t.tick_seconds;
    let mut pitch_rate = 0.0f32;
    let mut pitch = 0.0f32;
    let planet = c.h.class(u.obj, sim_world).category == EEUnitCategory::kUnitCategoryPlanetSpaceship;
    let mut target;
    let distance;
    if let Some(next) = c.h.waypoint_leg(u.obj, sim_world).map(|leg| leg.target) {
        target = next;
        target.z = rd!(sim_world, c, u, height);
        distance = flat_distance(target, l);
    } else {
        if !planet {
            return;
        }
        let mv = t.apply_vector(fwd(1.0));
        target = add(l, mv);
        target.z = rd!(sim_world, c, u, height);
        distance = l.distance_to(target);
    }
    let (turn, yaw_rate, yaw) = turn_toward(c, k, u, l, target, false, sim_world);
    if planet {
        // `EEPhysicsModel::PitchTowardSlope`: the base's, over this model's ApproachPitch and PitchMode
        let (r, p) = pitch_toward_slope(c, k, u, l, target, distance, sim_world);
        pitch_rate = r;
        pitch = p;
    }
    c.set_angular(u, yaw_rate, pitch_rate, 0.0, sim_world);
    ypr(&mut t, yaw, pitch, rd!(sim_world, c, u, roll));
    let speed = accelerate(c, k, u, distance, turn, sim_world);
    set_velocity(c, u, speed, sim_world);
    let mv = t.apply_vector(fwd(speed * step));
    l = add(l, mv);
    let moved = clip_step(c, k, u, mv, &mut l, sim_world);
    set_position(&mut t, l);
    if !moved {
        ypr(&mut t, yaw, pitch, rd!(sim_world, c, u, roll));
    }
    c.set_has_arrived(u, distance, sim_world);
    c.h.set_transformation(u.obj, &t, sim_world);
    c.h.movement_end(u.obj, MovementEnd::WaypointHeight, sim_world);
}

/// `EEPMSpaceship::Step1`: turned toward the unit it attacks or heals (or its goal location) while braking; against
/// a planet spaceship (except a capital ship's special attack) or with model parts it only spins down.
pub(crate) fn spaceship_step1(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let mut l = position(&t);
    let sample = c.h.motion(u.obj, sim_world);
    let brake = sample.linear.accel;
    let speed = sample.speed;
    let step = c.t.tick_seconds;
    let (mut target, mut air) = step1_target(c, u, false, false, sim_world);
    target.z = t.z();
    let class = c.h.class(u.obj, sim_world);
    if (class.unit_type == known::unit::SP15_CAPITAL_SHIP || class.unit_type == known::unit::X_CAPITAL_SHIP_YAMATO)
        && rb!(sim_world, c, u, is_special_attack)
    {
        air = false;
    }
    let (yaw_rate, yaw) = braking_turn(c, k, u, l, target, air, sim_world);
    c.set_angular(u, yaw_rate, 0.0, 0.0, sim_world);
    ypr(&mut t, yaw, 0.0, rd!(sim_world, c, u, roll));
    let mut new = speed - step * brake;
    if new < 0.0 {
        new = 0.0;
    }
    set_velocity(c, u, new, sim_world);
    let mv = t.apply_vector(fwd(new * step));
    l = add(l, mv);
    let moved = clip_step(c, k, u, mv, &mut l, sim_world);
    set_position(&mut t, l);
    if !moved {
        ypr(&mut t, yaw, 0.0, rd!(sim_world, c, u, roll));
    }
    c.h.set_transformation(u.obj, &t, sim_world);
}

/// `EEPMSpaceship::RemoveBob`: the pitch levelled, the heading, height and roll kept.
pub(crate) fn spaceship_remove_bob(c: &mut Ctx, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let mut t = c.h.location(u.obj, sim_world);
    let yaw = heading(&t);
    ypr(&mut t, yaw, 0.0, rd!(sim_world, c, u, roll));
    c.h.set_transformation(u.obj, &t, sim_world);
}

// ---- EEPMBuilding

fn collapse_pose(
    original: GeTransformation,
    unit_type: ClassId,
    step: f32,
    epsilon: f32,
    [dx, dy]: [f32; 2],
) -> GeTransformation {
    let mut t = original;
    let mut l = position(&t);
    if unit_type != known::unit::B_AIRPORT {
        let r = forward(&t);
        let yaw = um_arctan2(-r.x, r.y);
        let pitch = um_arccos(-r.z) - HALF_PI - step * 0.03;
        ypr(&mut t, yaw, pitch, 0.0);
    }
    l.x += (0.5 - dx) * epsilon;
    l.y = (0.5 - dy) * epsilon + l.y;
    l.z = l.z - step * 0.13;
    if floor(l.x) == floor(original.x()) && floor(l.y) == floor(original.y()) {
        set_position(&mut t, l);
    }
    t
}

/// Freeze the tick and current part before the two jitter draws. Draw
/// observers may reenter movement, so no unit or class borrow escapes.
pub(super) struct Collapse {
    unit: UnitHandle,
    original: GeTransformation,
    unit_type: ClassId,
    gate: bool,
    jitter: crate::world::game_hooks::GameplayPair,
    tick: EeUnitsPmTick,
    pending: Vec<UnitHandle>,
}

pub(super) struct FallenPart {
    unit: UnitHandle,
    transform: GeTransformation,
    gate: bool,
    tick: EeUnitsPmTick,
    pending: Vec<UnitHandle>,
}

impl Collapse {
    pub(super) fn begin(step: crate::units::step::UnitStep<'_>) -> Self {
        let tick = EeUnitsPmTick::from_world(step.world);
        Self::read(step.world, step.handle.expect("a collapsing unit"), tick, Vec::new())
    }

    fn read(world: &mut crate::World, unit: UnitHandle, tick: EeUnitsPmTick, pending: Vec<UnitHandle>) -> Self {
        let row = world.units().get_by_handle(unit);
        let class = row.and_then(|u| world.class(u.unit.unit_class?));
        Self {
            unit,
            original: row.map(|u| u.physical_model.location).unwrap_or_default(),
            unit_type: class.map(|c| c.fields.unit_type).unwrap_or_default(),
            gate: class.is_some_and(|c| c.fields.category == EEUnitCategory::kUnitCategoryGate),
            jitter: crate::world::game_hooks::GameplayPair::begin(world),
            tick,
            pending,
        }
    }

    pub(super) fn draw(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<FallenPart> {
        let transform = collapse_pose(
            self.original,
            self.unit_type,
            self.tick.tick_seconds,
            self.tick.height_epsilon,
            self.jitter.finish(owner, sim_world)?,
        );
        Some(FallenPart { unit: self.unit, transform, gate: self.gate, tick: self.tick, pending: self.pending })
    }
}

impl FallenPart {
    pub(super) fn commit(mut self, world: &mut crate::World) -> Option<Collapse> {
        let step = crate::units::step::UnitStep::for_tick(world, self.unit);
        if let Some(parts) = step.collapse(&self.transform, self.gate) {
            // The carrier falls first. Capture the last part's pose only
            // after the carrier and any of its descendants have finished.
            self.pending.extend(parts.into_iter().rev().flatten());
        }
        let next = self.pending.pop()?;
        Some(Collapse::read(world, next, self.tick, self.pending))
    }
}

impl crate::units::step::UnitStep<'_> {
    /// Publish the new transform (including the unit store mirror) before
    /// selecting a gate's remaining parts. Step them outside the borrow.
    pub(super) fn collapse(self, transform: &GeTransformation, gate: bool) -> Option<[Option<UnitHandle>; 2]> {
        crate::units::uc_body::UnitEdit::Transform(transform.m).apply_in(self.world, self.handle)?;
        if !gate {
            return None;
        }
        let units = self.world.units();
        let u = units.get(self.key?)?;
        let live = |id: Option<crate::ids::UnitId>| id.and_then(|id| units.key_of(id));
        if live(u.complex.previous_part).is_some() || live(u.complex.next_part).is_none() {
            return None;
        }
        let last = crate::units::uu_cases::linked_tail_in(self.world, u);
        Some([live(last.complex.previous_part), last.key()])
    }
}
