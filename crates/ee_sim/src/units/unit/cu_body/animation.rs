//! The animation that goes with an action.

use super::*;

/// A class action can start the animation while its actor is still borrowed.
/// Keep only the goal handle and look up its target after the model and audio callbacks.
#[derive(Clone, Copy)]
pub(in crate::units) enum ActionAnimation {
    Heal,
    Dying,
}

#[derive(Clone, Copy)]
pub(in crate::units) enum AfterAnimation {
    Heal(GoalId),
    Dying,
}

impl ActionAnimation {
    pub(in crate::units) fn begin(self, step: &mut super::super::step::UnitStep<'_>) -> Option<AfterAnimation> {
        match self {
            Self::Heal => step.begin_heal().map(AfterAnimation::Heal),
            Self::Dying => {
                super::super::uc_body::UnitEdit::PhysicsAction(2).apply_in(step.world, step.handle);
                let wall = super::super::rec::unit_and_class_in(step.world, step.handle)
                    .and_then(|(_, class)| class)
                    .is_some_and(|class| class.fields.is_wall);
                if wall {
                    step.finish_dying();
                    None
                } else {
                    Some(AfterAnimation::Dying)
                }
            }
        }
    }

    #[cfg(not(test))]
    pub(in crate::units) fn play(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        let part = match self {
            Self::Heal => 3,
            Self::Dying => 4,
        };
        AnimationChange { part, requested: -1, paused: false }.switch(
            &mut game::Game::for_owner(owner),
            unit,
            Some(self),
            sim_world,
        );
    }
}

impl super::super::step::UnitStep<'_> {
    fn finish_dying(&mut self) {
        super::super::uc_body::UnitEdit::DisableCommands.apply_in(self.world, self.handle);
        self.drop_path();
    }
}

impl AfterAnimation {
    pub(super) fn finish(self, mut step: super::super::step::UnitStep<'_>) {
        match self {
            Self::Heal(goal) => step.install_heal_effect(goal),
            Self::Dying => step.finish_dying(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct AnimationChange {
    pub(super) part: i64,
    pub(super) requested: i64,
    pub(super) paused: bool,
}

impl AnimationChange {
    pub(super) fn next_frame(self, frame: i64, fields: Option<&ee_data::tables::EeDataGraphicObjectFields>) -> i32 {
        let last = fields.map_or(0, |g| i64::from(g.last_frames[self.part as usize] as i32));
        if frame == last {
            fields.map_or(0, |g| g.start_frames[self.part as usize] as i32)
        } else {
            frame.wrapping_add(1) as i32
        }
    }

    /// Release the old collision model outside the world. Both the foundation
    /// shortcut and the installed-model path publish the next frame before
    /// stopping the old voice. Its release can change the frame again.
    #[cfg(not(test))]
    fn switch(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        action: Option<ActionAnimation>,
        sim_world: &mut crate::World,
    ) {
        let Self { part, requested, paused } = self;
        use super::super::{cu_small::ModelChange, host_fwd::ModelSource, step::UnitStep};
        use std::ops::ControlFlow;
        enum Phase {
            Begin,
            Install(AnimationModel, i64, (crate::ids::UnitId, super::super::cu_small::ModelPlacement)),
            Finish(AfterAnimation),
        }
        let advance = |world: &mut crate::World, phase, after: &mut Option<AfterAnimation>| {
            let mut step = UnitStep::for_tick(world, unit);
            let (model, frame) = match phase {
                Phase::Finish(done) => {
                    done.finish(step);
                    return None;
                }
                Phase::Install(model, frame, (id, placement)) => {
                    ModelChange::Animation { frame: frame as u32, paused }.install(&mut step, id, placement);
                    (model, frame)
                }
                Phase::Begin => {
                    if let Some(action) = action {
                        *after = Some(action.begin(&mut step)?);
                    }
                    let model = AnimationModel::read(step.world, unit);
                    let frame = if requested == -1 {
                        model.fields().map_or(0, |g| i64::from(g.start_frames[part as usize] as i32))
                    } else {
                        requested
                    };
                    if !step.switch_part(part, paused)? {
                        if let Some(target) = ModelSource::Part(model.handle, part as usize).resolve(step.world, unit) {
                            return Some(ControlFlow::Continue((model, frame, target)));
                        }
                    }
                    (model, frame)
                }
            };
            let next = self.next_frame(frame, model.fields().as_ref());
            let has_sound = step.advance_animation(next);
            if has_sound {
                step.stop_sound(true);
            }
            Some(ControlFlow::Break((model, has_sound)))
        };
        let mut phase = Phase::Begin;
        let mut after = None;
        loop {
            let change = h.world_owner().update_in(sim_world, |world| advance(world, phase, &mut after));
            phase = match change {
                None => return,
                Some(ControlFlow::Continue((model, frame, target))) => Phase::Install(model, frame, target.replace()),
                Some(ControlFlow::Break((model, has_sound))) => {
                    animation_sound(h, unit, part, paused, model, has_sound, sim_world);
                    let Some(done) = after else { return };
                    Phase::Finish(done)
                }
            };
        }
    }
}

/// `SetAnimation(part, frame, paused)`: the animation and frame switched (not twice the same death or idle), the
/// sound stopped, the new frame's sound played.
pub fn set_animation<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    part: i64,
    frame: i64,
    paused: bool,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    let (model, has_sound) = {
        let model = h.model(unit, sim_world);
        let frame = if frame == -1 { i64::from(h.model_start_frame(&model, part, sim_world)) } else { frame };
        let animation = h.read_record(unit, Query::Animation, sim_world);
        if matches!(part, 2 | 0xd) && part == animation {
            return;
        }
        h.write_record(unit, Change::Field(Field::Animation(part as u32)), sim_world);
        let foundation = h.read_record(unit, Query::Foundation, sim_world) != 0;
        if foundation {
            h.write_record(unit, Change::Field(Field::ClearAnimationTime), sim_world);
            h.write_record(unit, Change::Field(Field::PauseAnimation(paused)), sim_world);
        } else {
            h.set_part_model(unit, (model.handle, part), frame as u32, paused, sim_world);
        }
        let next = if frame == i64::from(h.model_last_frame(&model, part, sim_world)) {
            i64::from(h.model_start_frame(&model, part, sim_world))
        } else {
            frame.wrapping_add(1)
        };
        h.edit_unit(unit, crate::units::uc_body::UnitEdit::NextFrame(next as i32), sim_world);
        (model, h.read_record(unit, Query::HasSound, sim_world) != 0)
    };
    #[cfg(test)]
    animation_sound(h, unit, part, paused, model, has_sound, sim_world);
    #[cfg(not(test))]
    AnimationChange { part, requested: frame, paused }.switch(h, unit, None, sim_world);
}

fn animation_sound(
    h: &mut (impl CuHost + ?Sized),
    unit: Option<UnitHandle>,
    part: i64,
    paused: bool,
    model: AnimationModel,
    has_sound: bool,
    sim_world: &mut crate::World,
) {
    if has_sound {
        #[cfg(test)]
        h.stop_sound(unit, true, sim_world);
        h.release_sound(unit, sim_world);
    }
    if paused {
        return;
    }
    let current = h.model_frame(unit, sim_world);
    let sound = if current == h.model_sound1_frame(&model, part, sim_world) {
        h.model_sound1(&model, part, sim_world)
    } else if current == h.model_sound2_frame(&model, part, sim_world) {
        h.model_sound2(&model, part, sim_world)
    } else {
        return;
    };
    let Some(sound) = sound else { return };
    #[cfg(not(test))]
    super::super::audio::VoiceChange::Frame(sound).apply(h.world_owner(), unit, sim_world);
    #[cfg(test)]
    {
        let mut f = [0.0; 4];
        h.sound_parameters(unit, sound, &mut f, sim_world);
        h.play_frame_sound(unit, sound, &mut f, sim_world);
    }
    #[cfg(test)]
    if h.read_record(unit, Query::HasSound, sim_world) != 0 {
        h.dereference_sound(unit, sim_world);
    }
}
