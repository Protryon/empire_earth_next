//! A unit pushed aside by another.

use super::*;

/// A helicopter caps a push by current speed, other models use group-adjusted top speed.
#[derive(Clone, Copy)]
pub enum PushLimit {
    Current,
    Maximum,
}

pub(in crate::units) type PushMotion = (crate::units::motion::EeUnitsPushIn, crate::units::motion::EeUnitsPush);

impl crate::units::step::UnitStep<'_> {
    pub(in crate::units) fn push_motion(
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

    pub(in crate::units) fn level_roll(&mut self, before: f32, elapsed: f32) -> f32 {
        let roll = crate::units::motion::roll_decay(before, elapsed);
        if let Some(u) = self.key.and_then(|k| self.world.units_mut().get_mut(k)) {
            u.complex.roll = roll;
            return roll;
        }
        0.
    }
}

/// `EEPMPush`: the collision push's arithmetic (motion.rs) with its USST note.
pub(super) fn push_step(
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
pub(in crate::units) enum PushAnimation {
    StartShuffle,
    Stopped,
    Continue,
}

impl PushMove {
    pub(in crate::units) fn apply(
        self,
        cx: &mut EeUnitsComplexUnitFields,
        idle: bool,
        inner_sphere: f32,
    ) -> PushAnimation {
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

pub(in crate::units) fn finish_push(cx: &mut EeUnitsComplexUnitFields, frame: Option<u32>, elapsed: f32) {
    if let Some(time) = frame {
        cx.is_animation_paused = false;
        cx.animation_time = time;
    }
    cx.collision_resolution_count = elapsed + cx.collision_resolution_count;
}

impl super::super::step::UnitStep<'_> {
    /// Return None only when an animation change is needed. After that
    /// callback, resume from the new model without resetting the timer.
    #[cfg(not(test))]
    pub(in crate::units) fn apply_push(&mut self, push: PushMove, shuffled: bool) -> Option<PushResult> {
        let mut stopped = false;
        if !shuffled {
            if let Some((row, class)) = super::super::rec::unit_and_class_in(self.world, self.handle) {
                let action = row.complex.current_physics_action;
                let idle = matches!(push.kind, PushKind::Base { past_move: true, .. })
                    && !matches!(action, 0 | 5)
                    && crate::world::UnitView::from_world_handle(self.world, self.handle)
                        .is_some_and(|v| v.command_type() == EEUnitActionID::kActionIdle);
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
                .filter(|_| !super::super::pm_host::is_swimming_in(self.world, self.unit())),
            PushKind::Submerged => {
                self.key.and_then(|id| self.world.units().get(id)).map(|row| position(&row.physical_model.location))
            }
            PushKind::Helicopter => None,
        };
        if let (PushKind::Base { .. }, Some(at)) = (push.kind, point) {
            if !self.world.has_outputs() {
                super::super::cu_more::place_on_ground(self.world, self.handle, [at.x, at.y, at.z]);
                return Some(PushResult { point: None, stopped });
            }
        }
        Some(PushResult { point, stopped })
    }

    pub(in crate::units) fn finish_push(
        &mut self,
        started_shuffle: bool,
        elapsed: f32,
        on_ground: bool,
    ) -> Option<Ge3DPoint> {
        let Some(key) = self.key else { return on_ground.then(|| position(&GeTransformation::default())) };
        let frame = started_shuffle.then(|| {
            let model = super::super::cu_body::AnimationModel::read(self.world, self.handle);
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
pub(super) fn move_by_push(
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
