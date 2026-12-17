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
fn set_speed(step: UnitStep<'_>, scale: f32) -> Option<&mut crate::world::Unit> {
    let key = step.key?;
    let unit = step.world.units().get(key)?;
    let max = pm_flight::rates_in(step.world, unit).linear.max;
    let floor = unit.unit.mStats.and_then(|id| step.world.upgrade(id.raw_u64())).map_or(0., |s| s.fields.mBC);
    let unit = step.world.units_mut().get_mut(key)?;
    cu_inline::set_velocity(&mut unit.complex, floor, scale * max);
    Some(unit)
}

fn orient(step: UnitStep<'_>, height: f32) -> Option<GeTransformation> {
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
) {
    // Both draws precede class lookup, creation and all effect callbacks.
    let (start, goal) = trajectory(links.mTargetLocation, class.radius, random);
    #[cfg(not(test))]
    spawn(owner, class.unit_class, links.mCasterUnit as u64, start, goal);
}

#[cfg(not(test))]
fn spawn(
    owner: &dyn crate::world::game_hooks::GameWorld,
    index: i32,
    caster: u64,
    start: Ge3DPoint,
    goal_at: Ge3DPoint,
) {
    use crate::{
        units::{cu_body::game::Game, goal_calls, goals, rec, step::StepUnit, u12a_small, uck_dispatch, uu_body},
        world::effects::{EffectPlace, EffectRequest},
    };
    use ee_base::math::um::floor;

    let Some((class, gaia)) = owner.inspect(|world| {
        let class = rec::ClassRef::at(usize::try_from(index).ok()?)?.resolve(world)?;
        let player = world.player(crate::ids::PlayerId::from_index(0)?)?;
        Some((class.as_handle(), player.raw_id() as i32))
    }) else {
        return;
    };
    let part =
        uck_dispatch::game::create_unit(owner, class, caster, [floor(start.x), floor(start.y)], gaia, false) as u64;
    let Some(id) = UnitStep::for_owner(owner, StepUnit::ComplexOf(part), |step| {
        let id = step.key?;
        let graphic_effect = step.world.unit_classes().by_handle(class)?.links.mCreationEffect.raw() as u64;
        if graphic_effect != 0 {
            let place = EffectPlace::Unit { unit: step.handle, keeps_unit: false, tag_point: 0, goal_index: 0 };
            step.world.emit_effect(EffectRequest { graphic_effect, place });
        }
        Some(id)
    }) else {
        return;
    };
    // Creation effects must run before installing the launcher and owner.
    let Some(meteor) = UnitStep::for_owner(owner, StepUnit::Retained(id), |step| {
        let launcher = step.world.unit_classes().id_of_handle(class);
        let unit = step.world.units_mut().get_mut(step.key?)?;
        unit.complex.mLauncherClass = launcher;
        Some(step.handle)
    }) else {
        return;
    };
    let mut game = Game::for_owner(owner);
    u12a_small::set_owner(&mut game, meteor, meteor);
    let goal = goal_calls::attack_ground_in(owner, false, [goal_at.x, goal_at.y, goal_at.z]);
    goals::unit_set_goal_in(owner, meteor, goals::QueueEntry { index: 0, goal }, false);

    let Some(()) = UnitStep::for_owner(owner, StepUnit::Retained(id), |step| {
        set_speed(step, 1.)?.complex.mProjectileStart = start;
        Some(())
    }) else {
        return;
    };
    u12a_small::set_location(&mut game, meteor, [start.x, start.y, start.z], true);
    if let Some(pose) = UnitStep::for_owner(owner, StepUnit::Retained(id), |step| orient(step, start.z)) {
        uu_body::game::update_tile(owner, meteor, &pose.m);
    }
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
