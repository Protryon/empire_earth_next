//! Drop Object creates an attacking projectile at the end of the cast.
//! The meteor and the dropped part both start flight after goal binding.

use super::calamity_record::EeCalamityLinks;
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::units::{
    cu_inline,
    goals::CombatOrder,
    step::{StepUnit, UnitStep},
};
use crate::world::game_hooks::GameWorld;
use ee_base::math::types::Ge3DPoint;

/// Test the casting part's health, then use its complex unit as the launcher.
/// The target need only exist. The combat query may redirect the attack.
fn launcher(world: &crate::World, links: &EeCalamityLinks) -> Option<UnitHandle> {
    let units = world.units();
    units.get_by_handle(links.mTargetUnit)?;
    let caster = units.get_by_handle(links.mCasterUnit)?;
    if caster.unit.mHitPoints <= 0 {
        return None;
    }
    units.key_of(caster.unit.mComplexUnit?)
}

impl EeCalamityLinks {
    /// Resolve the caster, trajectory and owner before the class lookup. The
    /// CBDP record is still emitted if the class or owner proves unavailable.
    pub(crate) fn drop_site(&self, world: &crate::World, index: i32) -> Option<crate::units::uck_dispatch::DropSite> {
        use crate::units::{rec::ClassRef, uck_dispatch::DropSite};
        let creator = launcher(world, self)?;
        let (target, at) = crate::combat::leaves::DropPlan::explicit_in(world, self.mTargetUnit?);
        let class = ClassRef::at(usize::try_from(index).ok()?)?;
        let player = world.player(world.units().get_by_handle(creator)?.rts.mPlayer?)?;
        Some(DropSite {
            creator: creator.raw_u64(),
            target: UnitHandle::opt_u64(target),
            at,
            class,
            player: player.raw_id() as i32,
        })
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
        let floor = cu_inline::velocity_floor(world, id);
        let Some(unit) = world.units_mut().get_mut(id) else { return };
        cu_inline::set_velocity(&mut unit.complex, floor, 0.);
        unit.complex.mProjectileStart = at;
        unit.complex.mHeight = at.z;
    }
}

/// A meteor keeps the original actor for its ground order. A dropped part
/// resolves its current complex link after SetOwner, then again if replacing
/// the previous goal invoked a destructor.
#[derive(Clone, Copy)]
pub(super) enum ProjectileOrder {
    Drop { part: crate::ids::UnitId, target: Option<UnitHandle> },
    Meteor { key: crate::ids::UnitId, actor: UnitHandle, point: Ge3DPoint },
}

impl ProjectileOrder {
    fn begin(self, world: &mut crate::World) -> Option<crate::units::goals::PendingCombatOrder> {
        let (actor, order) = match self {
            Self::Drop { part, target } => {
                let actor = world.units().key_of(Dropped(part).complex(world)?)?;
                (actor, CombatOrder::Attack { target, flag: false })
            }
            Self::Meteor { actor, point, .. } => {
                (actor, CombatOrder::Ground { point: [point.x, point.y, point.z], flag: false })
            }
        };
        Some(order.begin(world, Some(actor)))
    }
}

/// Creation notifications, SetOwner, replacing a goal and SetLocation can
/// all reenter gameplay. Carry keys and copied orders across those boundaries.
pub(super) enum Launch {
    Meteor {
        part: UnitHandle,
        class: Option<UnitClassHandle>,
        point: Ge3DPoint,
        retained: Option<crate::ids::UnitId>,
    },
    Drop {
        unit: UnitHandle,
        class: Option<UnitClassHandle>,
        target: Option<UnitHandle>,
    },
    Install(ProjectileOrder),
    Fly(ProjectileOrder),
    #[cfg(not(test))]
    Orient(ProjectileOrder),
}

enum Event {
    Creation(Launch),
    Attached(ProjectileOrder, UnitHandle),
    Replace(ProjectileOrder, Box<crate::units::goals::PendingCombatOrder>),
    Launched(ProjectileOrder),
    #[cfg(not(test))]
    Tile(ProjectileOrder, ee_base::math::types::GeTransformation),
}

impl Launch {
    fn advance(self, world: &mut crate::World, at: Ge3DPoint) -> Option<Event> {
        let order = match self {
            Self::Meteor { part, class, point, retained } => {
                use crate::world::effects::{EffectPlace, EffectRequest};
                let source = retained.map_or(StepUnit::ComplexOf(Some(part)), StepUnit::Retained);
                let step = UnitStep::resolve(world, source);
                let key = step.key?;
                let actor = step.handle?;
                if retained.is_none() {
                    let graphic_effect = step.world.unit_classes().by_handle(class)?.links.mCreationEffect.raw() as u64;
                    if graphic_effect != 0 {
                        let place =
                            EffectPlace::Unit { unit: actor.raw_u64(), keeps_unit: false, tag_point: 0, goal_index: 0 };
                        step.world.emit_effect(EffectRequest { graphic_effect, place });
                    }
                    if step.world.has_outputs() {
                        return Some(Event::Creation(Self::Meteor { part, class, point, retained: Some(key) }));
                    }
                }
                let launcher = step.world.unit_classes().id_of_handle(class);
                step.world.units_mut().get_mut(key)?.complex.mLauncherClass = launcher;
                return Some(Event::Attached(
                    ProjectileOrder::Meteor { key, actor: crate::ids::UnitHandle::opt_u64(actor), point },
                    crate::ids::UnitHandle::opt_u64(actor),
                ));
            }
            Self::Drop { unit, class, target } => {
                let part = UnitStep::for_tick(world, unit).key?;
                let id = Dropped(part).complex(world)?;
                let launcher = world.unit_classes().id_of_handle(class);
                let complex = world.units_mut().get_mut(id)?;
                complex.complex.mLauncherClass = launcher;
                return Some(Event::Attached(ProjectileOrder::Drop { part, target }, complex.key()?));
            }
            Self::Install(order) => {
                let pending = order.begin(world)?;
                if pending.needs_callback() || world.has_outputs() {
                    return Some(Event::Replace(order, Box::new(pending)));
                }
                order
            }
            Self::Fly(order) => order,
            #[cfg(not(test))]
            Self::Orient(order) => {
                let ProjectileOrder::Meteor { key, .. } = order else { unreachable!() };
                let pose = super::calamity_meteor::orient(UnitStep::retained(world, key), at.z)?;
                return Some(Event::Tile(order, pose));
            }
        };
        match order {
            ProjectileOrder::Drop { part, .. } => Dropped(part).launch(world, at),
            ProjectileOrder::Meteor { key, .. } => {
                super::calamity_meteor::set_speed(UnitStep::retained(world, key), 1.)?.complex.mProjectileStart = at
            }
        }
        Some(Event::Launched(order))
    }

    pub(super) fn run(
        mut self,
        owner: &dyn GameWorld,
        at: Ge3DPoint,
        sim_world: &mut crate::World,
    ) -> Option<ProjectileOrder> {
        #[cfg(not(test))]
        use crate::units::{cu_body::game::Game, u12a_small, uu_body};
        loop {
            let next = self.advance(sim_world, at);
            owner.flush_outputs_in(sim_world);
            self = match next? {
                Event::Creation(next) => next,
                Event::Attached(order, actor) => {
                    #[cfg(test)]
                    {
                        let _ = actor;
                        return Some(order);
                    }
                    #[cfg(not(test))]
                    {
                        u12a_small::set_owner(&mut Game::for_owner(owner), actor.raw_u64(), actor.raw_u64(), sim_world);
                        Self::Install(order)
                    }
                }
                Event::Replace(order, pending) => {
                    pending.finish(owner, sim_world);
                    Self::Fly(order)
                }
                #[cfg(not(test))]
                Event::Launched(order @ ProjectileOrder::Meteor { actor, .. }) => {
                    u12a_small::set_location(
                        &mut Game::for_owner(owner),
                        actor.raw_u64(),
                        [at.x, at.y, at.z],
                        true,
                        sim_world,
                    );
                    Self::Orient(order)
                }
                Event::Launched(order) => return Some(order),
                #[cfg(not(test))]
                Event::Tile(order, pose) => {
                    let ProjectileOrder::Meteor { actor, .. } = order else { unreachable!() };
                    uu_body::game::update_tile(owner, actor.raw_u64(), &pose.m, sim_world);
                    return Some(order);
                }
            };
        }
    }
}

#[cfg(not(test))]
pub(super) fn perform(
    owner: &dyn crate::world::game_hooks::GameWorld,
    links: &EeCalamityLinks,
    class: &super::calamity_class::ClassSnapshot,
    sim_world: &mut crate::World,
) {
    use crate::units::uck_dispatch;

    let Some((created, drop)) = uck_dispatch::game::create_drop(owner, links, class.unit_class, sim_world) else {
        return;
    };
    let Some(unit) = UnitHandle::from_u64(created.unit) else { return };
    let target = UnitHandle::from_u64(drop.target);
    let _ = Launch::Drop { unit, class: created.class, target }.run(owner, drop.at, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{heads::CalamityHead, Unit};

    #[test]
    fn a_living_part_can_drop_on_an_existing_zero_hp_target() {
        let mut world = crate::World::new();
        let (part, caster) = world.units_mut().insert_unit(Box::new(Unit::new(false)), false);
        let (complex, dropper) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let (target_id, target) = world.units_mut().insert_unit(Box::new(Unit::new(false)), false);
        world.units_mut().get_mut(target_id).unwrap().unit.mHitPoints = 0;
        let mut links = CalamityHead::empty().links;
        links.mCasterUnit = Some(caster);
        links.mTargetUnit = Some(target);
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
        let (victim, at) = crate::combat::leaves::DropPlan::explicit_in(
            &world,
            crate::ids::UnitHandle::from_u64(target.raw_u64()).unwrap(),
        );
        let drop = links.drop_site(&world, 1).unwrap();
        assert_eq!((drop.creator, drop.player), (dropper.raw_u64(), 2));
        assert_eq!((crate::ids::UnitHandle::from_u64(drop.target), drop.at), (victim, at));
        assert!(matches!(drop.class,crate::units::rec::ClassRef::Slot(id) if id == crate::ids::ClassId::new(1)));
        assert!(links.drop_site(&world, -1).is_none());
        world.units_mut().remove(target_id);
        assert_eq!(launcher(&world, &links), None);
    }

    #[test]
    fn a_retired_complex_link_skips_allocation_but_a_rebound_link_uses_the_current_actor() {
        let mut world = crate::World::new();
        let (part, handle_part) = world.units_mut().insert_unit(Box::new(Unit::new(false)), false);
        let (first, _) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(first);
        world.goals_mut().enable_fixture_orders();
        let attack = ProjectileOrder::Drop { part, target: None };
        world.units_mut().remove(first);
        let before = world.goals().counter();
        assert!(attack.begin(&mut world).is_none());
        assert_eq!(world.goals().counter(), before);
        let (second, handle) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(second);
        crate::units::goals::grow_unit_goal_queues(world.units_mut().get_mut(second).unwrap(), 1);
        let owner: &dyn GameWorld = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let at = Ge3DPoint::new(1., 2., 3.);
        let rebound = owner.update(|sim_world| {
            Launch::Drop { unit: handle_part, class: None, target: None }.run(owner, at, sim_world)
        });
        assert!(matches!(rebound,Some(ProjectileOrder::Drop{part:key,..}) if key==part));
        owner.update(|sim_world| Launch::Install(attack).run(owner, at, sim_world)).unwrap();
        owner.inspect(|world| {
            let row = world.units().get(second).unwrap();
            assert_eq!(row.complex.mProjectileStart, at);
            let goal = row.complex.mGoalState.unwrap();
            assert!(!crate::units::goal_obj::goal_b1c_in(world, goal));
            let state = crate::units::goal_obj::GoalRecord::in_world(world, goal).attack();
            assert_eq!(state.attacker, crate::ids::UnitHandle::from_u64(handle.raw_u64()));
        });
    }

    #[test]
    fn launch_follows_the_complex_link_after_the_goal_starts() {
        let mut world = crate::World::new();
        let (part, _) = world.units_mut().insert_unit(Box::new(Unit::new(false)), false);
        let (complex, handle) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let dropped = Dropped(part);
        assert_eq!(dropped.complex(&world), None);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(complex);
        world.units_mut().get_mut(complex).unwrap().complex.mVelocity = 3.;
        assert_eq!(world.units().handle_of_opt(dropped.complex(&world)), handle.raw_u64());
        let at = Ge3DPoint::new(5.25, 6.75, 4.);
        dropped.launch(&mut world, at);
        let shot = &world.units().get(complex).unwrap().complex;
        assert_eq!((shot.mVelocity, shot.mProjectileStart, shot.mHeight), (0., at, at.z));
    }
}
