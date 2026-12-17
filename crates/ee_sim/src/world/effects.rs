//! Simulation effect requests. Unit and graphic handles belong to the issuing
//! session and are only valid during immediate output delivery. Presentation
//! can reenter after the arena borrow ends. A standalone owner may drop these
//! events and never needs to install a renderer.

#[cfg(test)]
use super::game_hooks::GameWorld;
use super::outputs::{MediaRequest, Output};
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_base::random::URandom;
use std::sync::{Mutex, MutexGuard};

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
/// needs, else the admission result) and the new effect's handle ([`EffectHandle::NONE`] when it made none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectCreated {
    pub result: i32,
    pub handle: EffectHandle,
}

/// The manager's result when the requested effect was not made.
pub const EFFECT_NOT_MADE: i32 = 10;

impl EffectRequest<'_> {
    pub fn admission(&self, world: &crate::World) -> Option<super::effect_store::EffectPlan> {
        use super::effect_store::{unit_plan, EffectEntry};
        use super::graphic_effects::GraphicKind;
        let (entry, from, to) = match self.place {
            EffectPlace::Unit { unit, .. } => (EffectEntry::Unit, unit, 0),
            EffectPlace::BetweenUnits { from, to } => (EffectEntry::BetweenUnits, from, to),
            EffectPlace::UnitToPoint { unit, .. } => (EffectEntry::UnitToPoint, unit, 0),
            EffectPlace::Placed { .. } => (EffectEntry::Placed, 0, 0),
            EffectPlace::Transformation(_) => (EffectEntry::Transformation, 0, 0),
            EffectPlace::Line(_) => (EffectEntry::Line, 0, 0),
            EffectPlace::Between { .. } => (EffectEntry::Between, 0, 0),
            EffectPlace::Weather { .. } => (EffectEntry::Weather, 0, 0),
            EffectPlace::ImpactDecal { .. } | EffectPlace::TrackDecal { .. } => return None,
        };
        let table = &world.shared.graphic_effects;
        let fields = table.read(self.graphic_effect as usize, |row| row.fields).unwrap_or_default();
        Some(unit_plan(
            entry,
            GraphicKind(fields.mKind),
            fields.mDetailLevel as u32 <= table.detail(),
            super::UnitView::from_world_handle(world, from).as_ref(),
            super::UnitView::from_world_handle(world, to).as_ref(),
        ))
    }
}

impl crate::World {
    /// Reserve the logical handle under the same borrow as the gameplay
    /// change that requested it. Presentation receives it after commit.
    pub fn create_effect(&mut self, request: EffectRequest<'static>) -> EffectCreated {
        let Some(plan) = request.admission(self) else {
            self.emit_effect(request);
            return EffectCreated::default();
        };
        if !plan.create {
            return EffectCreated { result: plan.result, handle: EffectHandle::NONE };
        }
        let handle = EffectHandle(self.shared.effect_handles.reserve());
        #[cfg(not(test))]
        self.launch_offline(request, Some(handle));
        self.outputs.push(Output::Effect { request, reserved: Some(handle) });
        EffectCreated { result: plan.result, handle }
    }

    pub fn destroy_effect(&mut self, handle: EffectHandle) {
        #[cfg(not(test))]
        self.cancel_offline(handle);
        self.outputs.push(Output::DestroyEffect(handle));
    }

    /// Queue a presentation event while resolving the effect in this world.
    /// Delivery waits until the current arena borrow ends.
    pub(crate) fn emit_effect(&mut self, request: EffectRequest<'static>) {
        MediaRequest::effect(request).queue(self);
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
        MediaRequest::effect(request(1)).submit(first);
        first.update(|w| w.destroy_effect(EffectHandle(9)));
        assert_eq!(other.update(crate::World::take_outputs), None);
        assert_eq!(
            first.update(crate::World::take_outputs).unwrap(),
            [Output::Effect { request: request(1), reserved: None }, Output::DestroyEffect(EffectHandle(9))]
        );
    }

    fn placed(owner: &dyn GameWorld, detail: i32) -> EffectRequest<'static> {
        let table = owner.inspect(|world| world.shared.graphic_effects.clone());
        let fields =
            ee_data::tables::EeDataGraphicEffectFields { mKind: 2, mDetailLevel: detail, ..Default::default() };
        request(table.fixture(fields, 0) as u64)
    }

    #[test]
    fn admission_rejects_unknown_and_filtered_effects_without_spending_handles() {
        let owner: &dyn GameWorld = &TestOwner(Mutex::new(crate::World::new()));
        let missing = EffectCreated { result: EFFECT_NOT_MADE, handle: EffectHandle::NONE };
        assert_eq!(owner.update(|w| w.create_effect(request(7))), missing);
        let table = owner.inspect(|world| world.shared.graphic_effects.clone());
        let fields = ee_data::tables::EeDataGraphicEffectFields { mKind: 9, ..Default::default() };
        let attachment = EffectRequest {
            graphic_effect: table.fixture(fields, 0) as u64,
            place: EffectPlace::Unit { unit: 42, keeps_unit: false, tag_point: 0, goal_index: 0 },
        };
        assert_eq!(owner.update(|w| w.create_effect(attachment)), missing);
        let placed_request = placed(owner, 1);
        assert_eq!(owner.update(|w| w.create_effect(placed_request)), EffectCreated::default());
        assert_eq!(owner.update(crate::World::take_outputs), None);
        let request = placed(owner, 0);
        let id = owner.update(|w| w.create_effect(request)).handle;
        assert_eq!(id, EffectHandle(1));
        owner.update(|w| w.destroy_effect(id));
        assert_eq!(
            owner.update(crate::World::take_outputs).unwrap(),
            [Output::Effect { request, reserved: Some(id) }, Output::DestroyEffect(id)]
        );
    }

    #[test]
    fn one_shots_and_releases_keep_order_without_spending_handles() {
        let owner: &dyn GameWorld = &TestOwner(Mutex::new(crate::World::new()));
        let graphic = placed(owner, 0);
        let events = owner.update(|world| {
            let first = world.create_effect(graphic);
            world.emit_effect(graphic);
            world.destroy_effect(first.handle);
            let second = world.create_effect(graphic);
            assert_eq!((first.handle, second.handle), (EffectHandle(1), EffectHandle(2)));
            world.take_outputs().unwrap()
        });
        assert_eq!(
            events,
            [
                Output::Effect { request: graphic, reserved: Some(EffectHandle(1)) },
                Output::Effect { request: graphic, reserved: None },
                Output::DestroyEffect(EffectHandle(1)),
                Output::Effect { request: graphic, reserved: Some(EffectHandle(2)) },
            ]
        );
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
                if let Output::Effect { request, reserved: Some(EffectHandle(1)) } = event {
                    assert_eq!(owner.update(|w| w.create_effect(request)).handle, EffectHandle(2));
                }
            }
        }
    }

    #[test]
    fn reentrant_requests_reserve_distinct_handles() {
        let owner: &dyn GameWorld = &Immediate(TestOwner(Mutex::new(crate::World::new())));
        let placed_request = placed(owner, 0);
        assert_eq!(
            owner.update(|w| w.create_effect(placed_request)),
            EffectCreated { result: 0, handle: EffectHandle(1) }
        );
    }
}
