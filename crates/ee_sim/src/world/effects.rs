//! Simulation effect requests. Unit and graphic handles belong to the issuing
//! session and are only valid during immediate output delivery. Presentation
//! can reenter after the arena borrow ends. A standalone owner may drop these
//! events and never needs to install a renderer.

use super::game_hooks::GameWorld;
use super::outputs::Output;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_base::random::URandom;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// The effect and volcano sequences start independently at one and span
/// match resets in this session. Neither draws from the physics generator.
/// Only the main effect sequence contributes to EFST capture.
#[derive(Debug)]
pub struct EffectRandom {
    stream: Mutex<URandom>,
    jitter: Mutex<URandom>,
}

impl Default for EffectRandom {
    fn default() -> Self {
        Self { stream: Mutex::new(URandom::new(1)), jitter: Mutex::new(URandom::new(1)) }
    }
}

impl EffectRandom {
    fn stream(&self) -> MutexGuard<'_, URandom> {
        self.stream.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn random(&self) -> f32 {
        self.stream().generate()
    }

    pub fn random_float(&self, min: f32, max: f32) -> f32 {
        self.stream().generate_range(min, max)
    }

    /// Effects round to the nearest integer, unlike the gameplay integer generator.
    pub fn random_long(&self, min: i32, max: i32) -> i32 {
        ee_base::math::um::lrintf(self.random() * max.wrapping_sub(min) as f32 + min as f32).min(max)
    }

    pub fn random_seed(&self) -> u32 {
        self.stream().seed
    }

    pub fn set_random_seed(&self, seed: u32) {
        self.stream().seed = seed;
    }

    /// A volcano updates a whole mesh from one uninterrupted sequence.
    pub fn jitter(&self) -> MutexGuard<'_, URandom> {
        self.jitter.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// An effect's handle (`EEEffectHandle`: the effect record's u32; 0 is none, `kNoEffectHandle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectHandle(pub u32);

impl EffectHandle {
    /// `kNoEffectHandle`
    pub const NONE: EffectHandle = EffectHandle(0);

    pub fn is_none(self) -> bool {
        self.0 == 0
    }
}

/// Where an entry point puts the effect: one variant per `EEEffectManager::Create*` method, with its arguments.
/// Units are their addresses (`EEUnit*`), as the C++ passes them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectPlace<'a> {
    /// `CreateUnitEffect`: on a unit (the light glow keeps its unit; the particle emitter's tag point; the command
    /// confirmation's goal queue)
    Unit { unit: u64, keeps_unit: bool, tag_point: i32, goal_index: u32 },
    /// `CreateEffectBetweenUnits`: from a unit to a unit
    BetweenUnits { from: u64, to: u64 },
    /// `CreateEffect`: from a unit to a point
    UnitToPoint { unit: u64, at: Ge3DPoint, goal_index: u32 },
    /// `CreatePlacedEffect`: at a point
    Placed { at: Ge3DPoint },
    /// Scatter impact variants or renew a nearby shell hole immediately.
    ImpactDecal { at: Ge3DPoint },
    /// Place a blood stain, offset by the animal's heading for horses and giraffes.
    TrackDecal { at: Ge3DPoint, unit_type: u32, heading: [f32; 2] },
    /// `CreateTransformationEffect`: at a transformation
    Transformation(GeTransformation),
    /// `CreateLineEffect`: along a line
    Line(Ge3DLine),
    /// `CreateEffectBetween`: between two points
    Between { from: Ge3DPoint, to: Ge3DPoint },
    /// `CreateWeatherEffect`: over tiles (x, y)
    Weather { tiles: &'a [[i32; 2]] },
}

/// One entry point's call: the graphic effect (`EEGraphicEffect*`, its address) and where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectRequest<'a> {
    pub graphic_effect: u64,
    pub place: EffectPlace<'a>,
}

/// What a `Create*` method answers: its result (10 for a kind it does not make or one without the living units it
/// needs, else the set-up's) and the new effect's handle ([`EffectHandle::NONE`] when it made none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectCreated {
    pub result: i32,
    pub handle: EffectHandle,
}

/// The manager's result when the requested effect was not made.
pub const EFFECT_NOT_MADE: i32 = 10;

impl dyn GameWorld + '_ {
    /// Most requests need no answer. Keep these free of per-request reply allocations.
    pub fn emit_effect(&self, request: EffectRequest<'static>) {
        self.update(|world| world.outputs.push(Output::Effect { request, reply: None }));
    }

    /// Some unit records retain a presentation handle for later cancellation.
    /// Only an answer delivered before this write returns can affect the record.
    /// Do not wait for a renderer, including on a headless owner.
    pub fn create_effect(&self, request: EffectRequest<'static>) -> EffectCreated {
        let reply = Arc::new(OnceLock::new());
        self.update(|world| world.outputs.push(Output::Effect { request, reply: Some(reply.clone()) }));
        reply.get().copied().unwrap_or(EffectCreated { result: EFFECT_NOT_MADE, handle: EffectHandle::NONE })
    }

    pub fn destroy_effect(&self, handle: EffectHandle) {
        self.update(|world| world.outputs.push(Output::DestroyEffect(handle)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::game_hooks::TestOwner;
    use std::panic::Location;
    use std::sync::Mutex;

    fn request(id: u64) -> EffectRequest<'static> {
        EffectRequest { graphic_effect: id, place: EffectPlace::Placed { at: Ge3DPoint::default() } }
    }

    #[test]
    fn standalone_requests_are_ordered_and_session_local() {
        let first: &dyn GameWorld = &TestOwner(Mutex::new(crate::World::new()));
        let other: &dyn GameWorld = &TestOwner(Mutex::new(crate::World::new()));
        first.emit_effect(request(1));
        first.destroy_effect(EffectHandle(9));
        assert_eq!(other.update(crate::World::take_outputs), None);
        assert_eq!(
            first.update(crate::World::take_outputs).unwrap(),
            [Output::Effect { request: request(1), reply: None }, Output::DestroyEffect(EffectHandle(9))]
        );
    }

    #[test]
    fn unanswered_requests_never_wait_or_reuse_a_late_reply() {
        let owner: &dyn GameWorld = &TestOwner(Mutex::new(crate::World::new()));
        let missing = EffectCreated { result: EFFECT_NOT_MADE, handle: EffectHandle::NONE };
        assert_eq!(owner.create_effect(request(7)), missing);
        let events = owner.update(crate::World::take_outputs).unwrap();
        let Output::Effect { reply: Some(reply), .. } = &events[0] else { panic!() };
        reply.set(EffectCreated { result: 0, handle: EffectHandle(7) }).unwrap();
        assert_eq!(owner.create_effect(request(7)), missing);
    }

    struct Immediate(TestOwner);
    impl GameWorld for Immediate {
        fn read(&self, at: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            self.0.read(at, f);
        }
        fn write(&self, at: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            let mut events = None;
            self.0.write(at, &mut |w| {
                f(w);
                events = w.take_outputs();
            });
            let owner: &dyn GameWorld = self;
            for event in events.unwrap_or_default() {
                if let Output::Effect { request: event_request, reply: Some(reply) } = event {
                    if event_request.graphic_effect == 1 {
                        assert_eq!(owner.create_effect(request(2)).handle, EffectHandle(2));
                    }
                    reply
                        .set(EffectCreated { result: 0, handle: EffectHandle(event_request.graphic_effect as u32) })
                        .unwrap();
                }
            }
        }
    }

    #[test]
    fn reentrant_requests_do_not_overwrite_the_parent_answer() {
        let owner: &dyn GameWorld = &Immediate(TestOwner(Mutex::new(crate::World::new())));
        assert_eq!(owner.create_effect(request(1)), EffectCreated { result: 0, handle: EffectHandle(1) });
    }
}
