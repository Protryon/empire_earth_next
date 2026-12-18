//! Time warp launch, departure, return and blinking. Resolve the model again
//! after each effect. Its setup can change the target's pose or animation.

use super::{
    calamity_class::ClassSnapshot,
    calamity_record::{EeCalamityLinks, OrderObservation},
};
use crate::{
    ids::UnitId,
    units::{
        cu_more::EffectHeight,
        rec::{self, UnitKey},
        step::{StepUnit, UnitStep},
        unit_geom,
    },
    world::{
        effects::{EffectPlace, EffectRequest},
        game_hooks::GameWorld,
        outputs::MediaRequest,
    },
};
use ee_base::math::types::{Ge3DPoint, GeColor};

/// Read geometry with the decision that needs it. The model lookup
/// runs only after leaving the world's borrow.
pub(super) struct Pose {
    id: UnitId,
    at: Ge3DPoint,
    height: EffectHeight,
    capture: bool,
}

impl Pose {
    pub(super) fn read(
        world: &crate::World,
        id: UnitId,
        unit: &crate::world::Unit,
        placement: Option<Ge3DPoint>,
    ) -> Self {
        let at = placement.unwrap_or_else(|| {
            let [x, y, z] = unit_geom::position_of_in(world, unit.as_handle());
            Ge3DPoint::new(x, y, z)
        });
        let height = EffectHeight::read(world, unit.as_handle(), Some(unit));
        Self { id, at, height, capture: world.shared.recording.active() }
    }

    fn resolve(self) -> Target {
        Target { id: self.id, at: self.at, height: self.height.resolve(true), capture: self.capture }
    }
}

struct Target {
    id: UnitId,
    at: Ge3DPoint,
    height: f32,
    capture: bool,
}

impl Target {
    fn above(&self) -> Ge3DPoint {
        Ge3DPoint { z: self.height + self.at.z + 0.2, ..self.at }
    }

    /// The intermediate flash retains no handle. A child spawned by effect
    /// setup must be allowed to reserve its handle before the parent.
    fn flash(&self, owner: &dyn GameWorld, graphic_effect: u64) {
        if graphic_effect != 0 {
            let at = Ge3DPoint { z: self.height * 0.5 + self.at.z, ..self.at };
            MediaRequest::effect(EffectRequest { graphic_effect, place: EffectPlace::Placed { at } }).submit(owner);
        }
    }

    /// An absent graphic preserves the previous handle. A rejected request
    /// replaces it with zero. Tinting still happens without a graphic.
    fn warp_effect(&self, owner: &dyn GameWorld, graphic_effect: u64, departing: bool) -> Option<u32> {
        UnitStep::with_world(owner, StepUnit::Retained(self.id), |step| {
            let key = step.key?;
            if departing {
                step.world.units_mut().get_mut(key)?.complex.mIsTinted = true;
            }
            if graphic_effect == 0 {
                return None;
            }
            let place = EffectPlace::Placed { at: self.above() };
            Some(step.world.create_effect(EffectRequest { graphic_effect, place }).handle.0)
        })
    }
}

/// A missing caster leaves the saved effect handle alone. A missing
/// target after the halt replaces it with the empty handle.
pub(super) fn launch(owner: &dyn GameWorld, links: &EeCalamityLinks, class: &ClassSnapshot) -> Option<u32> {
    let graphic_effect = class.effects[0];
    let unit = links.mCasterUnit as u64;
    if graphic_effect == 0 {
        return None;
    }
    let pose = rec::with_world_unit_in(owner, unit, |world, _, _| {
        let (id, target) = UnitKey::ComplexOf(links.mTargetUnit as u64).resolve(world)?;
        Some(Pose::read(world, id, target, None))
    })?;
    let Some(target) = pose.map(Pose::resolve) else { return Some(0) };
    let at = target.above();
    if target.capture {
        OrderObservation::StartPoint(at).emit(owner);
    }
    let place = EffectPlace::UnitToPoint { unit, at, goal_index: 0 };
    let handle = UnitStep::with_world(owner, unit, |step| {
        step.world.create_effect(EffectRequest { graphic_effect, place }).handle.0
    });
    Some(handle)
}

pub(super) enum Status {
    Dead,
    Alive,
    Tint(Pose),
}

pub(super) fn status(world: &crate::World, target: UnitKey, tint_due: bool) -> Status {
    let Some((id, unit)) = target.resolve(world) else { return Status::Dead };
    if unit.unit.mHitPoints <= 0 {
        Status::Dead
    } else if tint_due {
        Status::Tint(Pose::read(world, id, unit, None))
    } else {
        Status::Alive
    }
}

pub(super) fn tint(owner: &dyn GameWorld, pose: Pose, class: &ClassSnapshot) -> Option<u32> {
    let target = pose.resolve();
    if target.capture {
        OrderObservation::WarpTint.emit(owner);
    }
    target.warp_effect(owner, class.effects[1], true)
}

pub(super) fn departure_pose(world: &crate::World, target: UnitKey, class: &ClassSnapshot) -> Option<Pose> {
    if class.effects[3] == 0 {
        return None;
    }
    let (id, unit) = target.resolve(world)?;
    Some(Pose::read(world, id, unit, None))
}

pub(super) fn away(owner: &dyn GameWorld, pose: Pose, class: &ClassSnapshot) {
    pose.resolve().flash(owner, class.effects[3]);
}

pub(super) fn arrival(owner: &dyn GameWorld, pose: Pose, class: &ClassSnapshot) -> Option<u32> {
    let target = pose.resolve();
    if class.effects[3] == 0 {
        return target.warp_effect(owner, class.effects[2], false);
    }
    target.flash(owner, class.effects[3]);
    let current =
        rec::with_world_unit_in(owner, target.id, |world, id, unit| Pose::read(world, id, unit, Some(target.at)))?;
    current.resolve().warp_effect(owner, class.effects[2], false)
}

pub(super) fn blink(world: &mut crate::World, id: UnitId) {
    const WARP: GeColor = GeColor { red: 0.484375, green: 0., blue: 0.734375 };
    const BLACK: GeColor = GeColor { red: 0., green: 0., blue: 0. };
    if let Some(unit) = world.units_mut().get_mut(id) {
        let color = &mut unit.complex.mColor;
        *color = if *color == WARP { BLACK } else { WARP };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        effects::EffectHandle,
        game_hooks::{Access, OutputBatch, OutputSink, WorldStore},
        heads::CalamityHead,
        outputs::Output,
        Unit, UnitClassUpgrade,
    };
    use std::sync::Mutex;

    struct Scene {
        store: WorldStore,
        id: UnitId,
        outputs: Mutex<Vec<Output>>,
    }

    impl GameWorld for Scene {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected { store: &self.store, sink: self }
        }
    }

    impl OutputSink for Scene {
        fn deliver(&self, batch: OutputBatch<'_>) {
            for output in batch.into_records() {
                match &output {
                    Output::ObserveOrder(OrderObservation::WarpTint) => {
                        assert!(!self.store.inspect(|world| world.units().get(self.id).unwrap().complex.mIsTinted));
                    }
                    Output::Effect { reserved: None, .. } => {
                        // The return flash changes the model height before
                        // the next effect resolves the original unit again.
                        self.store.update(|world| {
                            world.units_mut().get_mut(self.id).unwrap().physical_model.location.m[2][3] += 2.;
                        });
                    }
                    _ => {}
                }
                self.outputs.lock().unwrap().push(output);
            }
        }
    }

    #[test]
    fn effects_use_the_complex_pose_and_recheck_height_after_the_flash() {
        let mut world = crate::World::new();
        let graphic = |kind| {
            world
                .shared
                .graphic_effects
                .fixture(ee_data::tables::EeDataGraphicEffectFields { mKind: kind, ..Default::default() }, 0)
                as u64
        };
        let class =
            ClassSnapshot { effects: [graphic(0x14), graphic(2), graphic(2), graphic(2)], ..Default::default() };
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.mScale = 2.;
        stats.fields.mMaxHitPoints = 100;
        let mut head = Box::new(Unit::new(true));
        head.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        head.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        head.unit.mHitPoints = 50;
        head.complex.mIsBuilt = false;
        head.complex.mIsTinted = false;
        head.physical_model.location.m[0][3] = 8.;
        head.physical_model.location.m[1][3] = 3.;
        head.physical_model.location.m[2][3] = 4.;
        let (id, complex) = world.units_mut().insert(head, false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(id);
        let (_, target) = world.units_mut().insert(part, false);
        let scene = Scene { id, store: WorldStore::new(world), outputs: Default::default() };
        let mut links = CalamityHead::empty().links;
        links.mTargetUnit = target as usize;
        links.mCasterUnit = complex as usize;
        let at = Ge3DPoint::new(8., 3., 8.2);
        let arrival_pose = |at| scene.store.inspect(|w| Pose::read(w, id, w.units().get(id).unwrap(), Some(at)));
        let color = || scene.store.inspect(|world| world.units().get(id).unwrap().complex.mColor);
        let status = |target, due| scene.store.inspect(|w| super::status(w, target, due));
        assert!(matches!(status(UnitKey::ComplexOf(target), false), Status::Alive));
        let mut missing = links;
        missing.mCasterUnit = 0;
        assert_eq!(launch(&scene, &missing, &class), None);
        missing.mCasterUnit = links.mCasterUnit;
        missing.mTargetUnit = 0;
        assert_eq!(launch(&scene, &missing, &class), Some(0));
        assert!(matches!(status(UnitKey::ComplexOf(0), true), Status::Dead));
        crate::app::capture::tests::recorded_on("warp", scene.store.shared().recording.clone(), |_| {
            let mut head = CalamityHead::empty();
            head.links = links;
            let mut step = super::super::calamity_record::UnitSpell::read(&scene, class, 1, &head, true);
            assert_eq!(launch(&scene, &links, &class), Some(1));
            let Status::Tint(pose) = status(UnitKey::ComplexOf(target), true) else { panic!("live tint target") };
            assert_eq!(tint(&scene, pose, &class), Some(2));
            assert!(scene.store.inspect(|world| world.units().get(id).unwrap().complex.mIsTinted));
            super::super::calamity_warp::observed_blink(&mut step);
            assert_eq!(color(), GeColor { red: 0.484375, green: 0., blue: 0.734375 });
            super::super::calamity_warp::observed_blink(&mut step);
            assert_eq!(color(), GeColor::default());
            let pose = scene.store.inspect(|w| departure_pose(w, UnitKey::ComplexOf(target), &class)).unwrap();
            away(&scene, pose, &class);
            assert_eq!(arrival(&scene, arrival_pose(Ge3DPoint::new(9., 1., 2.)), &class), Some(3));
        });
        let placed = |index: usize, at, reserved| Output::Effect {
            request: EffectRequest { graphic_effect: class.effects[index], place: EffectPlace::Placed { at } },
            reserved,
        };
        assert_eq!(
            *scene.outputs.lock().unwrap(),
            [
                Output::ObserveOrder(OrderObservation::StartPoint(at)),
                Output::Effect {
                    request: EffectRequest {
                        graphic_effect: class.effects[0],
                        place: EffectPlace::UnitToPoint { unit: complex, at, goal_index: 0 }
                    },
                    reserved: Some(EffectHandle(1)),
                },
                Output::ObserveOrder(OrderObservation::WarpTint),
                placed(1, at, Some(EffectHandle(2))),
                Output::ObserveOrder(OrderObservation::WarpBlink),
                Output::ObserveOrder(OrderObservation::WarpBlink),
                placed(3, Ge3DPoint::new(8., 3., 6.), None),
                placed(3, Ge3DPoint::new(9., 1., 5.), None),
                placed(2, Ge3DPoint::new(9., 1., 10.2), Some(EffectHandle(3))),
            ]
        );
        assert_eq!(arrival(&scene, arrival_pose(at), &ClassSnapshot::default()), None);
        let mut denied = ClassSnapshot::default();
        denied.effects[2] = class.effects[0];
        assert_eq!(arrival(&scene, arrival_pose(at), &denied), Some(0));
    }
}
