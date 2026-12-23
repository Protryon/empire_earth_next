//! Time warp launch, departure, return and blinking. Resolve the model again
//! after each effect. Its setup can change the target's pose or animation.

use super::{
    calamity_class::ClassSnapshot,
    calamity_record::{EeCalamityLinks, OrderObservation},
};
use crate::world::graphic_effects::GraphicEffectId;
use crate::{
    ids::{UnitHandle, UnitId},
    units::{
        cu_more::EffectHeight,
        rec::{self, UnitKey},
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
        let height = EffectHeight::read(world, unit.key(), Some(unit));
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
    fn flash(&self, owner: &dyn GameWorld, graphic_effect: Option<GraphicEffectId>, sim_world: &mut crate::World) {
        if graphic_effect.is_some() {
            let at = Ge3DPoint { z: self.height * 0.5 + self.at.z, ..self.at };
            MediaRequest::effect(EffectRequest { graphic_effect, place: EffectPlace::Placed { at } })
                .submit(owner, sim_world);
        }
    }
}

/// Launch samples the current target after the halt. The return flash may
/// change its height, but keeps the original position and generation.
enum Visual {
    Launch { caster: Option<UnitHandle>, target: Option<UnitHandle> },
    Refresh(Target),
    Reserve { caster: Option<UnitHandle>, target: Target, tint: bool },
}

enum Effect {
    Resolve(Option<UnitHandle>, Pose),
    Complete(u32),
}

impl Visual {
    fn advance(self, world: &mut crate::World, graphic_effect: Option<GraphicEffectId>) -> Option<Effect> {
        match self {
            Self::Launch { caster, target } => {
                rec::unit_in(world, caster)?;
                let Some((id, unit)) = UnitKey::ComplexOf(target).resolve(world) else {
                    return Some(Effect::Complete(0));
                };
                Some(Effect::Resolve(caster, Pose::read(world, id, unit, None)))
            }
            Self::Refresh(target) => {
                let unit = world.units().get(target.id)?;
                Some(Effect::Resolve(None, Pose::read(world, target.id, unit, Some(target.at))))
            }
            Self::Reserve { caster, target, tint } => {
                let at = target.above();
                let place = if let Some(unit) = caster {
                    EffectPlace::UnitToPoint { unit: Some(unit), at, goal_index: 0 }
                } else {
                    let unit = world.units_mut().get_mut(target.id)?;
                    if tint {
                        unit.complex.mIsTinted = true;
                    }
                    EffectPlace::Placed { at }
                };
                // An absent graphic preserves the previous handle. A rejected
                // request replaces it with zero. Tint still applies either way.
                if graphic_effect.is_none() {
                    return None;
                }
                Some(Effect::Complete(world.create_effect(EffectRequest { graphic_effect, place }).handle.0))
            }
        }
    }

    fn run(
        mut self,
        owner: &dyn GameWorld,
        graphic_effect: Option<GraphicEffectId>,
        sim_world: &mut crate::World,
    ) -> Option<u32> {
        loop {
            match owner.update_in(sim_world, |world| self.advance(world, graphic_effect))? {
                Effect::Resolve(caster, pose) => {
                    let target = pose.resolve();
                    if caster.is_some() && target.capture {
                        OrderObservation::StartPoint(target.above()).emit(owner, sim_world);
                    }
                    self = Self::Reserve { caster, target, tint: false };
                }
                Effect::Complete(handle) => return Some(handle),
            }
        }
    }
}

/// A missing caster leaves the saved effect handle alone. A missing
/// target after the halt replaces it with the empty handle.
pub(super) fn launch(
    owner: &dyn GameWorld,
    links: &EeCalamityLinks,
    class: &ClassSnapshot,
    sim_world: &mut crate::World,
) -> Option<u32> {
    let graphic_effect = class.effects[0];
    if graphic_effect.is_none() {
        return None;
    }
    Visual::Launch { caster: links.mCasterUnit, target: links.mTargetUnit }.run(owner, graphic_effect, sim_world)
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

pub(super) fn tint(
    owner: &dyn GameWorld,
    pose: Pose,
    class: &ClassSnapshot,
    sim_world: &mut crate::World,
) -> Option<u32> {
    let target = pose.resolve();
    if target.capture {
        OrderObservation::WarpTint.emit(owner, sim_world);
    }
    Visual::Reserve { caster: None, target, tint: true }.run(owner, class.effects[1], sim_world)
}

pub(super) fn departure_pose(world: &crate::World, target: UnitKey, class: &ClassSnapshot) -> Option<Pose> {
    if class.effects[3].is_none() {
        return None;
    }
    let (id, unit) = target.resolve(world)?;
    Some(Pose::read(world, id, unit, None))
}

pub(super) fn away(owner: &dyn GameWorld, pose: Pose, class: &ClassSnapshot, sim_world: &mut crate::World) {
    pose.resolve().flash(owner, class.effects[3], sim_world);
}

pub(super) fn arrival(
    owner: &dyn GameWorld,
    pose: Pose,
    class: &ClassSnapshot,
    sim_world: &mut crate::World,
) -> Option<u32> {
    let target = pose.resolve();
    let visual = if class.effects[3].is_none() {
        Visual::Reserve { caster: None, target, tint: false }
    } else {
        target.flash(owner, class.effects[3], sim_world);
        owner.flush_outputs_in(sim_world);
        Visual::Refresh(target)
    };
    visual.run(owner, class.effects[2], sim_world)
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
    use crate::ids::CastHandle;
    use crate::world::{
        effects::EffectHandle,
        game_hooks::{Access, LocalHost, WorldStore},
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
            Access::Connected(self)
        }
    }

    impl LocalHost for Scene {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for output in batch {
                match &output {
                    Output::ObserveOrder(OrderObservation::WarpTint) => {
                        assert!(!sim_world.units().get(self.id).unwrap().complex.mIsTinted);
                    }
                    Output::Effect { reserved: None, .. } => {
                        // The return flash changes the model height before
                        // the next effect resolves the original unit again.
                        {
                            let world = &mut *sim_world;
                            {
                                world.units_mut().get_mut(self.id).unwrap().physical_model.location.m[2][3] += 2.;
                            }
                        };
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
            Some(
                world
                    .shared
                    .graphic_effects
                    .fixture(ee_data::tables::EeDataGraphicEffectFields { mKind: kind, ..Default::default() }, 0),
            )
        };
        let class =
            ClassSnapshot { effects: [graphic(0x14), graphic(2), graphic(2), graphic(2)], ..Default::default() };
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.mScale = 2.;
        stats.fields.mMaxHitPoints = 100;
        let mut head = Box::new(Unit::new(true));
        head.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        head.unit.mStats = Some(world.register_upgrade(stats));
        head.unit.mHitPoints = 50;
        head.complex.mIsBuilt = false;
        head.complex.mIsTinted = false;
        head.physical_model.location.m[0][3] = 8.;
        head.physical_model.location.m[1][3] = 3.;
        head.physical_model.location.m[2][3] = 4.;
        let (id, complex) = world.units_mut().insert_unit(head, false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(id);
        let (_, target) = world.units_mut().insert_unit(part, false);
        let scene = Scene { id, store: WorldStore::new(world), outputs: Default::default() };
        let mut links = CalamityHead::empty().links;
        links.mTargetUnit = Some(target);
        links.mCasterUnit = Some(complex);
        let at = Ge3DPoint::new(8., 3., 8.2);
        let arrival_pose = |at| scene.store.inspect(|w| Pose::read(w, id, w.units().get(id).unwrap(), Some(at)));
        let color = || scene.store.inspect(|world| world.units().get(id).unwrap().complex.mColor);
        let status = |target, due| scene.store.inspect(|w| super::status(w, target, due));
        assert!(matches!(status(UnitKey::ComplexOf(Some(target)), false), Status::Alive));
        let mut missing = links;
        missing.mCasterUnit = None;
        assert_eq!(scene.store.update(|sim_world| launch(&scene, &missing, &class, sim_world)), None);
        missing.mCasterUnit = links.mCasterUnit;
        missing.mTargetUnit = None;
        assert_eq!(scene.store.update(|sim_world| launch(&scene, &missing, &class, sim_world)), Some(0));
        assert!(matches!(status(UnitKey::ComplexOf(None), true), Status::Dead));
        crate::app::capture::tests::recorded_on("warp", scene.store.shared().recording.clone(), |_| {
            let mut head = CalamityHead::empty();
            head.links = links;
            let mut step =
                super::super::calamity_record::UnitSpell::read(&scene, class, CastHandle::fixture(1), &head, true);
            assert_eq!(scene.store.update(|sim_world| launch(&scene, &links, &class, sim_world)), Some(1));
            let Status::Tint(pose) = status(UnitKey::ComplexOf(Some(target)), true) else { panic!("live tint target") };
            assert_eq!(scene.store.update(|sim_world| tint(&scene, pose, &class, sim_world)), Some(2));
            assert!(scene.store.inspect(|world| world.units().get(id).unwrap().complex.mIsTinted));
            scene.store.update(|sim_world| super::super::calamity_warp::observed_blink(&mut step, sim_world));
            assert_eq!(color(), GeColor { red: 0.484375, green: 0., blue: 0.734375 });
            scene.store.update(|sim_world| super::super::calamity_warp::observed_blink(&mut step, sim_world));
            assert_eq!(color(), GeColor::default());
            let pose = scene.store.inspect(|w| departure_pose(w, UnitKey::ComplexOf(Some(target)), &class)).unwrap();
            (&scene as &dyn GameWorld).update(|sim_world| away(&scene, pose, &class, sim_world));
            assert_eq!(
                {
                    let pose = arrival_pose(Ge3DPoint::new(9., 1., 2.));
                    (&scene as &dyn GameWorld).update(|sim_world| arrival(&scene, pose, &class, sim_world))
                },
                Some(3)
            );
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
                        place: EffectPlace::UnitToPoint { unit: Some(complex), at, goal_index: 0 }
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
        assert_eq!(
            {
                let pose = arrival_pose(at);
                (&scene as &dyn GameWorld)
                    .update(|sim_world| arrival(&scene, pose, &ClassSnapshot::default(), sim_world))
            },
            None
        );
        let mut denied = ClassSnapshot::default();
        denied.effects[2] = class.effects[0];
        assert_eq!(
            {
                let pose = arrival_pose(at);
                (&scene as &dyn GameWorld).update(|sim_world| arrival(&scene, pose, &denied, sim_world))
            },
            Some(0)
        );
    }
}
