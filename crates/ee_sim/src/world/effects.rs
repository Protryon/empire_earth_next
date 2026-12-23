//! Simulation effect requests. Unit and graphic handles belong to the issuing
//! session and are only valid during immediate output delivery. Presentation
//! can reenter after the arena borrow ends. A standalone owner may drop these
//! events and never needs to install a renderer.

#[cfg(test)]
use super::game_hooks::GameWorld;
use super::graphic_effects::{GraphicEffectId, GraphicKind};
#[cfg(test)]
use super::outputs::MediaRequest;
use super::outputs::Output;
use crate::ids::UnitHandle;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_base::random::URandom;
use std::sync::atomic::{AtomicU32, Ordering};

/// The effect and volcano sequences start independently at one and span
/// match resets in this session. Neither draws from the physics generator.
/// Only the main effect sequence contributes to EFST capture. The effect
/// managers draw from it, one after the other in the order of their steps.
/// The state is one seed per sequence and nothing spans two draws.
#[derive(Debug)]
pub struct EffectRandom {
    stream: AtomicU32,
    jitter: AtomicU32,
}

impl Default for EffectRandom {
    fn default() -> Self {
        Self { stream: AtomicU32::new(1), jitter: AtomicU32::new(1) }
    }
}

impl EffectRandom {
    pub fn random(&self) -> f32 {
        let mut draw = 0.0;
        self.stream.update(Ordering::AcqRel, Ordering::Acquire, |seed| {
            let mut series = URandom { seed };
            draw = series.generate();
            series.seed
        });
        draw
    }

    pub fn random_float(&self, min: f32, max: f32) -> f32 {
        self.random() * (max - min) + min
    }

    /// Effects round to the nearest integer, unlike the gameplay integer generator.
    pub fn random_long(&self, min: i32, max: i32) -> i32 {
        ee_base::math::um::lrintf(self.random() * max.wrapping_sub(min) as f32 + min as f32).min(max)
    }

    pub fn random_seed(&self) -> u32 {
        self.stream.load(Ordering::Acquire)
    }

    pub fn set_random_seed(&self, seed: u32) {
        self.stream.store(seed, Ordering::Release);
    }

    /// The volcano's sequence, which moves the points of its mesh.
    pub fn jitter_seed(&self) -> u32 {
        self.jitter.load(Ordering::Acquire)
    }

    pub fn set_jitter_seed(&self, seed: u32) {
        self.jitter.store(seed, Ordering::Release);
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
/// A unit that is `None` or gone makes no effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectPlace<'a> {
    /// `CreateUnitEffect`: on a unit (the light glow keeps its unit; the particle emitter's tag point; the command
    /// confirmation's goal queue)
    Unit { unit: Option<UnitHandle>, keeps_unit: bool, tag_point: i32, goal_index: u32 },
    /// `CreateEffectBetweenUnits`: from a unit to a unit
    BetweenUnits { from: Option<UnitHandle>, to: Option<UnitHandle> },
    /// `CreateEffect`: from a unit to a point
    UnitToPoint { unit: Option<UnitHandle>, at: Ge3DPoint, goal_index: u32 },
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

/// One entry point's call: the graphic effect (its handle) and where it goes.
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

/// An icon was admitted by the issuing session. The visual adapter may
/// discard a stale generation, but never re-evaluates its gameplay policy.
/// Unreserved effects keep their original allocation point after setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaIcon {
    pub source: crate::ids::UnitId,
    pub unit: UnitHandle,
    pub kind: GraphicKind,
    pub graphic_effect: GraphicEffectId,
    pub reserved: Option<EffectHandle>,
}

impl EffectRequest<'_> {
    /// Resolve the request's optional legacy handle at the simulation boundary.
    pub fn graphic_id(&self) -> Option<GraphicEffectId> {
        GraphicEffectId::from_handle(self.graphic_effect as usize)
    }

    pub fn admission(&self, world: &crate::World) -> Option<super::effect_store::EffectPlan> {
        self.prepare(world, false).map(|(plan, _)| plan)
    }

    // Only the unit icons require authoritative admission for unreserved
    // requests. Keep the legacy registration point for visual effects.
    fn prepare(
        &self,
        world: &crate::World,
        one_shot: bool,
    ) -> Option<(super::effect_store::EffectPlan, Option<AreaIcon>)> {
        use super::effect_store::{unit_plan, EffectEntry};
        let (entry, from, to) = match self.place {
            EffectPlace::Unit { unit, .. } => (EffectEntry::Unit, unit, None),
            EffectPlace::BetweenUnits { from, to } => (EffectEntry::BetweenUnits, from, to),
            EffectPlace::UnitToPoint { unit, .. } => (EffectEntry::UnitToPoint, unit, None),
            EffectPlace::Placed { .. } => (EffectEntry::Placed, None, None),
            EffectPlace::Transformation(_) => (EffectEntry::Transformation, None, None),
            EffectPlace::Line(_) => (EffectEntry::Line, None, None),
            EffectPlace::Between { .. } => (EffectEntry::Between, None, None),
            EffectPlace::Weather { .. } => (EffectEntry::Weather, None, None),
            EffectPlace::ImpactDecal { .. } | EffectPlace::TrackDecal { .. } => return None,
        };
        if one_shot && entry != EffectEntry::Unit {
            return None;
        }
        let table = &world.shared.graphic_effects;
        let (kind, level) = table
            .read(self.graphic_effect as usize, |row| (row.fields.mKind, row.fields.mDetailLevel as u32))
            .unwrap_or_default();
        let kind = GraphicKind(kind);
        let icon = entry == EffectEntry::Unit && kind.is_area_icon();
        if one_shot && !icon {
            return None;
        }
        let source = super::UnitView::from_world_handle(world, from);
        let plan = unit_plan(
            entry,
            kind,
            icon || level <= table.detail(),
            source.as_ref(),
            super::UnitView::from_world_handle(world, to).as_ref(),
        );
        let icon = (icon && plan.create).then(|| AreaIcon {
            source: source.and_then(|view| view.unit_id()).expect("admitted icon source"),
            unit: from.expect("admitted icon source"),
            kind,
            graphic_effect: self.graphic_id().expect("an admitted icon has a graphic effect"),
            reserved: None,
        });
        Some((plan, icon))
    }
}

impl crate::World {
    /// Reserve the logical handle under the same borrow as the gameplay
    /// change that requested it. Presentation receives it after commit.
    pub fn create_effect(&mut self, request: EffectRequest<'static>) -> EffectCreated {
        self.request_effect(request, true)
    }

    fn request_effect(&mut self, request: EffectRequest<'static>, retained: bool) -> EffectCreated {
        let mut reserved = None;
        if let Some((plan, icon)) = request.prepare(self, !retained) {
            if !plan.create {
                return EffectCreated { result: plan.result, handle: EffectHandle::NONE };
            }
            if retained {
                reserved = Some(EffectHandle(self.shared.effect_handles.reserve()));
            }
            if let Some(mut icon) = icon {
                icon.reserved = reserved;
                #[cfg(not(test))]
                self.attach_offline_icon(icon);
                self.outputs.push(Output::AreaIcon(icon));
                return EffectCreated { result: 0, handle: reserved.unwrap_or_default() };
            }
        }
        #[cfg(not(test))]
        self.launch_offline(request, reserved);
        self.outputs.push(Output::Effect { request, reserved });
        EffectCreated { result: 0, handle: reserved.unwrap_or_default() }
    }

    pub fn destroy_effect(&mut self, handle: EffectHandle) {
        #[cfg(not(test))]
        self.cancel_offline(handle);
        self.outputs.push(Output::DestroyEffect(handle));
    }

    /// Queue a presentation event while resolving the effect in this world.
    /// Delivery waits until the current arena borrow ends.
    pub(crate) fn emit_effect(&mut self, request: EffectRequest<'static>) {
        self.request_effect(request, false);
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
        first.update(|sim_world| MediaRequest::effect(request(1)).submit(first, sim_world));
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
            place: EffectPlace::Unit { unit: UnitHandle::from_u64(42), keeps_unit: false, tag_point: 0, goal_index: 0 },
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
    fn area_icon_admission_freezes_the_generation_before_delivery_and_reserves_only_retained_handles() {
        let mut world = crate::World::new();
        let mut source = Box::new(crate::world::Unit::new(true));
        source.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (id, unit) = world.units_mut().insert_unit(source, false);
        let table = world.shared.graphic_effects.clone();
        table.set_detail(0);
        let fields = ee_data::tables::EeDataGraphicEffectFields { mKind: 0xf, mDetailLevel: 2, ..Default::default() };
        let graphic_effect = table.fixture(fields, 0);
        let request = EffectRequest {
            graphic_effect: graphic_effect as u64,
            place: EffectPlace::Unit { unit: Some(unit), keeps_unit: false, tag_point: 0, goal_index: 0 },
        };
        assert_eq!(world.create_effect(request).result, EFFECT_NOT_MADE);
        world.emit_effect(request);
        assert_eq!(world.take_outputs(), None);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        MediaRequest::effect(request).queue(&mut world);
        let retained = world.create_effect(request).handle;
        assert_eq!(retained, EffectHandle(1));
        let source = world.units_mut().remove(id).unwrap().unit;
        let (replacement, reused) = world.units_mut().insert_unit(source, false);
        assert_eq!(unit, reused);
        assert_ne!(id, replacement);
        let icon = AreaIcon {
            unit,
            source: id,
            kind: GraphicKind(0xf),
            graphic_effect: GraphicEffectId::from_handle(graphic_effect).unwrap(),
            reserved: None,
        };
        assert_eq!(
            world.take_outputs().unwrap(),
            [Output::AreaIcon(icon), Output::AreaIcon(AreaIcon { reserved: Some(retained), ..icon })]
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
