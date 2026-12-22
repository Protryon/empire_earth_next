//! Meteor Storm launches a nature-owned projectile at a ground target.
#[cfg(not(test))]
use super::{calamity_class::ClassSnapshot, calamity_record::EeCalamityLinks};
use crate::units::{cu_inline, pm, pm_flight, step::UnitStep};
use ee_base::{
    math::{
        types::{Ge3DPoint, GeOrientation, GeTransformation, GeVector},
        um::{um_arctan2, um_cos},
    },
    random::RandomStream,
};

/// The original launch pitch is exactly minus 707 milliradians.
const PITCH: f32 = -707. / 1000.;

fn trajectory(at: Ge3DPoint, radius: f32, random: &RandomStream) -> (Ge3DPoint, Ge3DPoint) {
    let dx = (0.5 - random.generate()) * radius;
    let dy = (0.5 - random.generate()) * radius;
    // The seven-tile offset is added before the jitter on the launch tile.
    let start = Ge3DPoint::new(at.x + dx, dy + (at.y + 7.), at.z + 7.);
    let goal = Ge3DPoint::new(start.x, at.y + dy, at.z);
    (start, goal)
}

/// Refresh the speed and its animation floor on both sides of movement.
/// The location callback can change the active group and the model pose.
pub(super) fn set_speed(step: UnitStep<'_>, scale: f32) -> Option<&mut crate::world::Unit> {
    let key = step.key?;
    let unit = step.world.units().get(key)?;
    let max = pm_flight::rates_in(step.world, unit).linear.max;
    let floor = unit.unit.mStats.and_then(|id| step.world.upgrade(id.raw_u64())).map_or(0., |s| s.fields.mBC);
    let unit = step.world.units_mut().get_mut(key)?;
    cu_inline::set_velocity(&mut unit.complex, floor, scale * max);
    Some(unit)
}

pub(super) fn orient(step: UnitStep<'_>, height: f32) -> Option<GeTransformation> {
    let unit = set_speed(step, um_cos(PITCH))?;
    let mut pose = unit.physical_model.location;
    let direction = pose.apply_vector(GeVector::new(0., 1., 0.));
    let yaw = um_arctan2(-direction.x, direction.y);
    unit.complex.mHeight = height;
    unit.complex.mFlightTime = 0;
    unit.complex.mOrientation = GeOrientation { yaw, pitch: PITCH, roll: 0. };
    unit.complex.mProjectileStart = pm::position(&pose);
    pm::ypr(&mut pose, yaw, PITCH, 0.);
    Some(pose)
}

#[cfg(not(test))]
pub(super) fn launch(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: &ClassSnapshot,
    links: &EeCalamityLinks,
    random: &RandomStream,
    sim_world: &mut crate::World,
) {
    // Both draws precede class lookup, creation and all effect callbacks.
    let (start, goal) = trajectory(links.mTargetLocation, class.radius, random);
    #[cfg(not(test))]
    spawn(owner, class.unit_class, links.mCasterUnit as u64, start, goal, sim_world);
}

#[cfg(not(test))]
fn spawn(
    owner: &dyn crate::world::game_hooks::GameWorld,
    index: i32,
    caster: u64,
    start: Ge3DPoint,
    goal_at: Ge3DPoint,
    sim_world: &mut crate::World,
) {
    use crate::units::uck_dispatch;
    use ee_base::math::um::floor;

    let Some(created) =
        uck_dispatch::game::create_for_gaia(owner, index, caster, [floor(start.x), floor(start.y)], sim_world)
    else {
        return;
    };
    let _ = super::calamity_drop::Launch::Meteor {
        part: created.unit,
        class: created.class,
        point: goal_at,
        retained: None,
    }
    .run(owner, start, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launch_draws_x_then_y_and_rounds_the_launch_and_goal_y_separately() {
        let random = RandomStream::default();
        random.set_seed(10);
        let (start, goal) = trajectory(Ge3DPoint::new(20., 3.125, 2.), 11., &random);
        assert_eq!(random.seed(), 1_107_533_524);
        assert_eq!(start, Ge3DPoint::new(25.476072, 9.951909, 9.));
        assert_eq!(goal, Ge3DPoint::new(start.x, 2.9519095, 2.));
        assert_ne!(start.y, goal.y + 7.);
    }

    #[test]
    fn creation_callback_precedes_launcher_assignment_and_cannot_redirect_it() {
        use crate::{
            ids::{ClassId, UnitId},
            world::{
                game_hooks::{Access, GameWorld, OutputBatch, OutputSink, WorldStore},
                unit_class_fields::GraphicEffectHandle,
                Unit, UnitClass,
            },
        };
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Probe {
            store: WorldStore,
            part: UnitId,
            parent: UnitId,
            replacement: UnitId,
            edits: AtomicUsize,
        }
        impl GameWorld for Probe {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                self.edits.fetch_add(1, Ordering::SeqCst);
                Access::Connected { store: &self.store, sink: self }
            }
        }
        impl OutputSink for Probe {
            fn deliver(&self, batch: OutputBatch<'_>) {
                self.store.update(|world| self.deliver_in(batch, world));
            }
            fn deliver_in(&self, batch: OutputBatch<'_>, sim_world: &mut crate::World) {
                assert_eq!(batch.into_records().len(), 1);
                {
                    let world = &mut *sim_world;
                    {
                        assert!(world.units().get(self.parent).unwrap().complex.mLauncherClass.is_none());
                        world.units_mut().get_mut(self.part).unwrap().unit.mComplexUnit = Some(self.replacement);
                    }
                };
            }
        }
        for visual in [false, true] {
            let mut world = crate::World::new();
            let id = ClassId::new(1);
            let mut template = UnitClass::new();
            if visual {
                template.links.mCreationEffect =
                    GraphicEffectHandle::from_raw(world.shared.graphic_effects.fixture(Default::default(), 0));
            }
            let class = world.unit_classes_mut().insert(id, template);
            let (parent, meteor) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            let mut unit = Box::new(Unit::new(false));
            unit.unit.mComplexUnit = Some(parent);
            let (part, handle) = world.units_mut().insert(unit, false);
            let probe = Probe { store: WorldStore::new(world), part, parent, replacement, edits: Default::default() };
            use super::super::calamity_drop::{Launch, ProjectileOrder};
            let at = Ge3DPoint::new(0., 0., 0.);
            let result = (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
                Launch::Meteor { part: handle, class: Some(class), point: at, retained: None }
                    .run(&probe, at, sim_world)
            });
            assert!(matches!(result, Some(ProjectileOrder::Meteor { key, actor, .. }) if (key,actor)==(parent,meteor)));
            assert_eq!(probe.edits.load(Ordering::SeqCst), 1 + usize::from(visual));
            probe.store.inspect(|world| {
                assert_eq!(world.units().get(parent).unwrap().complex.mLauncherClass, Some(id));
                assert!(world.units().get(replacement).unwrap().complex.mLauncherClass.is_none());
                assert_eq!(
                    world.units().get(part).unwrap().unit.mComplexUnit,
                    Some(if visual { replacement } else { parent })
                );
            });
        }
    }

    #[test]
    fn a_new_meteor_gets_its_ground_order_and_initial_speed_in_one_edit() {
        use crate::{
            tech::calamity_drop::ProjectileOrder,
            units::{goal_obj::goal_b1c_in, goals::grow_unit_goal_queues},
            world::{
                game_hooks::{Access, GameWorld, WorldStore},
                GoalKind, Unit, UnitClassUpgrade,
            },
        };
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Probe {
            store: WorldStore,
            edits: AtomicUsize,
        }
        impl GameWorld for Probe {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                self.edits.fetch_add(1, Ordering::SeqCst);
                Access::Standalone(&self.store)
            }
        }
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.mMaxVelocity = 17.;
        let mut unit = Box::new(Unit::new(true));
        unit.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        world.units_mut().name(&mut unit);
        grow_unit_goal_queues(&mut unit, 1);
        let (key, actor) = world.units_mut().insert(unit, false);
        let probe = Probe { store: WorldStore::new(world), edits: Default::default() };
        let point = Ge3DPoint::new(12., 15., 0.);
        let start = Ge3DPoint::new(12., 22., 7.);
        (&probe as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                super::super::calamity_drop::Launch::Install(ProjectileOrder::Meteor { key, actor, point })
                    .run(&probe, start, sim_world)
            })
            .unwrap();
        assert_eq!(probe.edits.load(Ordering::SeqCst), 1);
        probe.store.inspect(|world| {
            let shot = &world.units().get(key).unwrap().complex;
            assert_eq!((shot.mProjectileStart, shot.mVelocity), (start, 17.));
            let goal = shot.mGoalState.unwrap();
            assert!(!goal_b1c_in(world, goal));
            let Some(GoalKind::AttackGround(state)) = world.goals().kind_state(goal) else { panic!("expected ground") };
            assert_eq!(state.target, [point.x, point.y, point.z].map(f32::to_bits));
        });
    }

    #[test]
    fn orientation_uses_the_post_move_pose_group_speed_and_velocity_floor() {
        let mut world = crate::World::new();
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mBC = 6.;
        stats.fields.mMaxVelocity = 12.;
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        unit.complex.mFlightTime = 11;
        let (key, _) = world.units_mut().insert(unit, false);
        let unit = set_speed(UnitStep::retained(&mut world, key), 1.).unwrap();
        assert_eq!(unit.complex.mVelocity, 12.);
        let mut group = crate::world::Group::default();
        group.fields.mMovesTogether = true;
        group.fields.mSpeed = 7.;
        let id = world.groups_mut().alloc(group);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.complex.mActiveGroup = Some(id);
        let at = Ge3DPoint::new(7., 12., 9.5);
        let mut pose = GeTransformation::IDENTITY;
        pm::set_position(&mut pose, at);
        unit.physical_model.location = pose;
        let oriented = orient(UnitStep::retained(&mut world, key), 10.).unwrap();
        let shot = &world.units().get(key).unwrap().complex;
        assert_eq!((shot.mHeight, shot.mFlightTime, shot.mProjectileStart), (10., 0, at));
        assert_eq!((shot.mVelocity, shot.mF21C), (um_cos(PITCH) * 7., 6.));
        assert_eq!(shot.mOrientation.pitch, PITCH);
        assert_eq!(pm::position(&oriented), at);
        assert_ne!(oriented, pose);
    }
}
