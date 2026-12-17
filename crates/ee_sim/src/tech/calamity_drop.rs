//! Drop Object creates an attacking projectile at the end of the cast.

use super::calamity_record::EeCalamityLinks;
use crate::units::{cu_inline, unit_queries::UnitAddress};
use ee_base::math::types::Ge3DPoint;

/// Test the casting part's health, then use its complex unit as the launcher.
/// The target need only exist. The combat query may redirect the attack.
fn launcher(world: &crate::World, links: &EeCalamityLinks) -> Option<u64> {
    let units = world.units();
    units.get_by_handle(links.mTargetUnit as u64)?;
    let caster = units.get_by_handle(links.mCasterUnit as u64)?;
    if caster.unit.mHitPoints <= 0 {
        return None;
    }
    units.handle_of(caster.unit.mComplexUnit?)
}

/// Unit creation can return a part. Follow its current complex link again
/// after setting the owner, constructing the attack and starting the goal.
#[derive(Clone, Copy)]
struct Dropped(crate::ids::UnitId);

impl UnitAddress for Dropped {
    fn handle(self, world: &crate::World) -> u64 {
        world.units().handle_of_opt(self.complex(world))
    }
}

impl Dropped {
    fn complex(self, world: &crate::World) -> Option<crate::ids::UnitId> {
        world.units().get(self.0)?.unit.mComplexUnit
    }

    fn launch(self, world: &mut crate::World, at: Ge3DPoint) {
        let Some(id) = self.complex(world) else { return };
        let Some(unit) = world.units_mut().get_mut(id) else { return };
        cu_inline::ee_units_cu_set_velocity(&unit.unit, &mut unit.complex, 0.);
        unit.complex.mProjectileStart = at;
        unit.complex.mHeight = at.z;
    }
}

#[cfg(not(test))]
pub(super) fn perform(
    owner: &dyn crate::world::game_hooks::GameWorld,
    links: &EeCalamityLinks,
    class: &super::calamity_class::ClassSnapshot,
) {
    use crate::combat::{cg_context::with_stored_query_for, leaves::DropPlan};
    use crate::units::{
        cu_body::game::Game,
        goal_calls, goals, rec,
        step::{StepUnit, UnitStep},
        u12a_small, uck_dispatch,
    };
    use ee_base::math::um::floor;

    let Some(dropper) = owner.inspect(|world| launcher(world, links)) else { return };
    // The target is explicit. Sample the class and player in the prediction's
    // read, then finish the CBDP capture before creation can re-enter.
    let (target, [x, y, z], spawn) = with_stored_query_for(owner, dropper, 0, |query| {
        DropPlan::aim(query, dropper, links.mTargetUnit as u64, |world| {
            let class = rec::ClassRef::at(usize::try_from(class.unit_class).ok()?)?.resolve(world)?;
            let dropper = world.units().get_by_handle(dropper)?;
            let player = world.player(dropper.rts.mPlayer?)?;
            Some((class.as_handle(), player.raw_id() as i32))
        })
    });
    let Some((projectile, player)) = spawn else { return };
    let unit = uck_dispatch::game::create_unit(owner, projectile, dropper, [floor(x), floor(y)], player, false) as u64;
    let Some((dropped, complex)) = UnitStep::for_owner(owner, unit, |step| {
        let dropped = Dropped(step.key?);
        let id = dropped.complex(step.world)?;
        let launcher = step.world.unit_classes().id_of_handle(projectile);
        let complex = step.world.units_mut().get_mut(id)?;
        complex.complex.mLauncherClass = launcher;
        Some((dropped, complex.as_handle()))
    }) else {
        return;
    };
    u12a_small::set_owner(&mut Game::for_owner(owner), complex, complex);
    let attacker = owner.inspect(|world| dropped.handle(world));
    if attacker == 0 {
        return;
    }
    let goal = goal_calls::attack_in(owner, false, attacker, target, false);
    goals::unit_set_goal_in(owner, dropped, goals::QueueEntry { index: 0, goal }, false);
    UnitStep::for_owner(owner, StepUnit::Retained(dropped.0), |step| {
        dropped.launch(step.world, Ge3DPoint::new(x, y, z))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{heads::CalamityHead, Unit};

    #[test]
    fn a_living_part_can_drop_on_an_existing_zero_hp_target() {
        let mut world = crate::World::new();
        let (part, caster) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (complex, dropper) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let (target_id, target) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        world.units_mut().get_mut(target_id).unwrap().unit.mHitPoints = 0;
        let mut links = CalamityHead::empty().links;
        links.mCasterUnit = caster as usize;
        links.mTargetUnit = target as usize;
        let unit = world.units_mut().get_mut(part).unwrap();
        unit.unit.mComplexUnit = Some(complex);
        unit.unit.mHitPoints = 0;
        assert_eq!(launcher(&world, &links), None);
        world.units_mut().get_mut(part).unwrap().unit.mHitPoints = 1;
        assert_eq!(launcher(&world, &links), Some(dropper));
        world.units_mut().remove(target_id);
        assert_eq!(launcher(&world, &links), None);
    }

    #[test]
    fn launch_follows_the_complex_link_after_the_goal_starts() {
        let mut world = crate::World::new();
        let (part, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (complex, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let dropped = Dropped(part);
        assert_eq!(dropped.handle(&world), 0);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(complex);
        world.units_mut().get_mut(complex).unwrap().complex.mVelocity = 3.;
        assert_eq!(dropped.handle(&world), handle);
        let at = Ge3DPoint::new(5.25, 6.75, 4.);
        dropped.launch(&mut world, at);
        let shot = &world.units().get(complex).unwrap().complex;
        assert_eq!((shot.mVelocity, shot.mProjectileStart, shot.mHeight), (0., at, at.z));
    }
}
