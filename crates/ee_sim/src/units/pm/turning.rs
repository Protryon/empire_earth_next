//! Turns, pitch and speed.

use super::*;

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
            super::super::pm_ground::terrain_clip(c, k, u, mv, io, sim_world)
        }
        Kind::Spaceship => super::super::pm_ground::spaceship_clip_step(c, u, mv, io, sim_world),
        Kind::Helicopter => return super::super::pm_air::air_clip_step(c, u, mv, io, sim_world),
        Kind::Airplane | Kind::AirAnimal => return super::super::pm_air::airplane_clip_step(c, u, mv, io, sim_world),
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
            if rd!(sim_world, c, u, current_physics_order) == TurnOrder::Ahead {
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
    let t = physics::steady_turn(rate, current, step, accel, max, order, command);
    if c.h.noting() {
        let words = [
            bits(step),
            bits(accel),
            bits(max),
            bits(rate),
            bits(current),
            order.raw(),
            command as u32,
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
pub(in crate::units) fn braking_turn(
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
