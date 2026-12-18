//! Drop Object creates an attacking projectile at the end of the cast.
//! The meteor and the dropped part both start flight after goal binding.

use super::calamity_record::EeCalamityLinks;
use crate::units::{
    cu_inline,
    goals::CombatOrder,
    step::{StepUnit, UnitStep},
};
use crate::world::game_hooks::GameWorld;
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

impl EeCalamityLinks {
    /// Resolve the caster, trajectory and owner before the class lookup. The
    /// CBDP record is still emitted if the class or owner proves unavailable.
    pub(crate) fn drop_site(&self, world: &crate::World, index: i32) -> Option<crate::units::uck_dispatch::DropSite> {
        use crate::units::{rec::ClassRef, uck_dispatch::DropSite};
        let creator = launcher(world, self)?;
        let (target, at) =
            crate::combat::leaves::DropPlan::explicit_in(world, std::num::NonZeroU64::new(self.mTargetUnit as u64)?);
        let class = ClassRef::at(usize::try_from(index).ok()?)?;
        let player = world.player(world.units().get_by_handle(creator)?.rts.mPlayer?)?;
        Some(DropSite { creator, target, at, class, player: player.raw_id() as i32 })
    }
}

/// Unit creation can return a part. Follow its current complex link again
/// after setting the owner, constructing the attack and starting the goal.
#[derive(Clone, Copy)]
struct Dropped(crate::ids::UnitId);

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

/// A meteor keeps the original actor for its ground order. A dropped part
/// resolves its current complex link after SetOwner, then again if replacing
/// the previous goal invoked a destructor.
#[derive(Clone, Copy)]
pub(super) enum ProjectileOrder {
    Drop { part: crate::ids::UnitId, target: u64 },
    Meteor { key: crate::ids::UnitId, actor: u64, point: Ge3DPoint },
}

impl ProjectileOrder {
    fn begin(self, world: &mut crate::World) -> Option<crate::units::goals::PendingCombatOrder> {
        let (actor, order) = match self {
            Self::Drop { part, target } => {
                let actor = world.units().handle_of(Dropped(part).complex(world)?)?;
                (actor, CombatOrder::Attack { target, flag: false })
            }
            Self::Meteor { actor, point, .. } => {
                (actor, CombatOrder::Ground { point: [point.x, point.y, point.z], flag: false })
            }
        };
        Some(order.begin(world, actor))
    }

    pub(super) fn launch(self, owner: &dyn GameWorld, at: Ge3DPoint) -> Option<()> {
        use std::ops::ControlFlow::{Break, Continue};
        let key = match self {
            Self::Drop { part, .. } => part,
            Self::Meteor { key, .. } => key,
        };
        let mut installing = true;
        loop {
            let phase = UnitStep::with_world(owner, StepUnit::Retained(key), |step| {
                if installing {
                    let pending = self.begin(step.world)?;
                    if pending.needs_callback() || step.world.has_outputs() {
                        return Some(Continue(pending));
                    }
                }
                match self {
                    Self::Drop { part, .. } => Dropped(part).launch(step.world, at),
                    Self::Meteor { .. } => super::calamity_meteor::set_speed(step, 1.)?.complex.mProjectileStart = at,
                }
                Some(Break(()))
            })?;
            match phase {
                Continue(pending) => {
                    installing = false;
                    pending.finish(owner);
                }
                Break(()) => return Some(()),
            }
        }
    }
}

#[cfg(not(test))]
pub(super) fn perform(
    owner: &dyn crate::world::game_hooks::GameWorld,
    links: &EeCalamityLinks,
    class: &super::calamity_class::ClassSnapshot,
) {
    use crate::units::{cu_body::game::Game, u12a_small, uck_dispatch};

    let Some((created, drop)) = uck_dispatch::game::create_drop(owner, links, class.unit_class) else { return };
    let unit = created.unit;
    let Some((dropped, complex)) = UnitStep::with_world(owner, unit, |step| {
        let dropped = Dropped(step.key?);
        let id = dropped.complex(step.world)?;
        let launcher = step.world.unit_classes().id_of_handle(created.class);
        let complex = step.world.units_mut().get_mut(id)?;
        complex.complex.mLauncherClass = launcher;
        Some((dropped, complex.as_handle()))
    }) else {
        return;
    };
    u12a_small::set_owner(&mut Game::for_owner(owner), complex, complex);
    let _ = ProjectileOrder::Drop { part: dropped.0, target: drop.target }.launch(owner, drop.at);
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
        let seat = crate::ids::PlayerId::new(2).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.rts.mPlayerID = 2;
        world.set_player(seat, player);
        world.units_mut().get_mut(complex).unwrap().rts.mPlayer = Some(seat);
        let (victim, at) =
            crate::combat::leaves::DropPlan::explicit_in(&world, std::num::NonZeroU64::new(target).unwrap());
        let drop = links.drop_site(&world, 1).unwrap();
        assert_eq!((drop.creator, drop.player), (dropper, 2));
        assert_eq!((drop.target, drop.at), (victim, at));
        assert!(matches!(drop.class,crate::units::rec::ClassRef::Slot(id) if id == crate::ids::ClassId::new(1)));
        assert!(links.drop_site(&world, -1).is_none());
        world.units_mut().remove(target_id);
        assert_eq!(launcher(&world, &links), None);
    }

    #[test]
    fn a_retired_complex_link_skips_allocation_but_a_rebound_link_uses_the_current_actor() {
        let mut world = crate::World::new();
        let (part, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (first, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(first);
        world.goals_mut().enable_fixture_orders();
        let attack = ProjectileOrder::Drop { part, target: 0 };
        world.units_mut().remove(first);
        let before = world.goals().counter();
        assert!(attack.begin(&mut world).is_none());
        assert_eq!(world.goals().counter(), before);
        let (second, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(second);
        crate::units::goals::grow_unit_goal_queues(world.units_mut().get_mut(second).unwrap(), 1);
        let owner: &dyn GameWorld = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let at = Ge3DPoint::new(1., 2., 3.);
        attack.launch(owner, at).unwrap();
        owner.inspect(|world| {
            let row = world.units().get(second).unwrap();
            assert_eq!(row.complex.mProjectileStart, at);
            let goal = row.complex.mGoalState.unwrap().to_raw();
            assert!(!crate::units::goal_obj::goal_b1c_in(world, goal));
            let state = crate::units::goal_obj::GoalRecord::in_world(world, goal).attack();
            assert_eq!(state.attacker, handle);
        });
    }

    #[test]
    fn launch_follows_the_complex_link_after_the_goal_starts() {
        let mut world = crate::World::new();
        let (part, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (complex, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let dropped = Dropped(part);
        assert_eq!(dropped.complex(&world), None);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(complex);
        world.units_mut().get_mut(complex).unwrap().complex.mVelocity = 3.;
        assert_eq!(world.units().handle_of_opt(dropped.complex(&world)), handle);
        let at = Ge3DPoint::new(5.25, 6.75, 4.);
        dropped.launch(&mut world, at);
        let shot = &world.units().get(complex).unwrap().complex;
        assert_eq!((shot.mVelocity, shot.mProjectileStart, shot.mHeight), (0., at, at.z));
    }
}
