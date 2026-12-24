//! Resolve a fresh unit view for each query. The dispatching class can differ
//! from the unit's class. Calls into goals and the random stream run separately.

use crate::ids::{UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use crate::world::UnitView;
#[cfg(not(test))]
use crate::world::{ClassView, WorldView};
#[derive(Clone, Copy)]
pub struct UnitQueries<U = Option<UnitHandle>> {
    pub unit: U,
    pub class: Option<UnitClassHandle>,
}

/// Whose class answers for a unit. A given class can be absent, and then no
/// class answers: that is not the same as asking the unit for its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DispatchClass {
    Own,
    Given(Option<UnitClassHandle>),
}

impl DispatchClass {
    pub(crate) fn resolve(self, world: &crate::World, unit: impl crate::ids::UnitHandleKey) -> Option<UnitClassHandle> {
        match self {
            Self::Own => super::rec::unit_class_handle_in(world, unit.key()),
            Self::Given(class) => class,
        }
    }
}

/// Resolve a handle once for this borrow. The class dispatching the action
/// may still exist after a unit vanishes, or differ from its current class.
pub(crate) struct Target<'w> {
    pub world: &'w crate::World,
    pub(super) handle: Option<UnitHandle>,
    unit: Option<crate::ids::UnitId>,
    dispatch: Option<UnitClassHandle>,
}

impl<'w> Target<'w> {
    pub(crate) fn unit(&self) -> Option<&'w crate::world::Unit> {
        self.world.units().get(self.unit?)
    }

    pub(super) fn current_goal(&self) -> super::goal_obj::GoalLink<'w> {
        super::goal_obj::GoalLink::read(self.world, self.unit().and_then(|u| u.complex.mGoalState))
    }

    pub(super) fn owner(&self) -> Option<&'w crate::world::Player> {
        let id = self.unit()?.rts.mPlayer?;
        self.world.player(id).or_else(|| self.world.player_by_handle(self.world.player_key(id)))
    }

    pub(super) fn stats(&self) -> Option<&'w crate::world::stats_fields::EeUnitsUnitClassUpgradeFields> {
        Some(&self.world.upgrade(self.unit()?.unit.mStats?)?.fields)
    }

    pub(crate) fn view(&self) -> Option<UnitView<'w>> {
        UnitView::from_world_id(self.world, self.unit?)
    }

    fn bomber(&self) -> bool {
        self.world
            .unit_classes()
            .by_handle(self.dispatch)
            .and_then(|c| self.world.class(c.links.mProjectileClass?))
            .is_some_and(|p| p.fields.mCategory == EEUnitCategory::kUnitCategoryBomb)
    }

    fn fleeing_bomber_needs_control(&self) -> bool {
        self.bomber()
            && self.view().is_some_and(|u| {
                u.is_complex()
                    && u.class_in(self.world).is_some()
                    && !u.commandable()
                    && u.complex_fields().mFlightTime != 0
            })
    }

    #[cfg(not(test))]
    pub(super) fn inspect_class<R>(
        &self,
        f: impl FnOnce(&crate::World, UnitView<'_>, ClassView<'_>) -> Option<R>,
    ) -> Option<R> {
        let unit = self.view()?;
        if !unit.is_complex() {
            return None;
        }
        let class = unit.class_in(self.world)?;
        f(self.world, unit, class)
    }

    /// The dispatching class for a unit that has a class of its own.
    #[cfg(not(test))]
    pub(super) fn inspect_dispatch<R>(&self, f: impl FnOnce(ClassView<'_>) -> R) -> Option<R> {
        self.inspect_class(|world, _, _| ClassView::from_world_handle(world, self.dispatch).map(f))
    }

    /// Actions without an explicit dispatch class use the unit's current
    /// class. An explicit "no class" still selects the base action.
    pub(super) fn current_class(mut self) -> Self {
        self.dispatch = self
            .unit()
            .and_then(|unit| self.world.class(unit.unit.mUnitClass?))
            .map(crate::world::UnitClass::as_handle);
        self
    }

    pub(super) fn class_handle(&self) -> Option<UnitClassHandle> {
        self.dispatch
    }

    pub(crate) fn dispatch_class(&self) -> Option<&'w crate::world::UnitClass> {
        self.world.unit_classes().by_handle(self.dispatch)
    }

    pub(super) fn dispatch(&self) -> Option<super::rec::ClassUnit<'w>> {
        Some(super::rec::ClassUnit { world: self.world, class: self.dispatch_class()?, unit: self.unit() })
    }
}

/// A missing unit, including a stale handle, tests type zero. Empty
/// sets can still match that type.
#[derive(Clone, Copy)]
pub struct UnitMembership {
    pub unit: Option<UnitHandle>,
    pub index: usize,
}

impl UnitMembership {
    pub fn resolve(self, world: &crate::World) -> bool {
        let kind = world
            .units()
            .get_by_handle(self.unit)
            .and_then(|unit| world.class(unit.unit.mUnitClass?))
            .map_or(0, |class| class.fields.mUnitType);
        crate::app::unit_sets::contains_in(world, self.index, kind)
    }
}

/// Orders must use the live command registry. It can resolve a different
/// generation from the saved-id bucket or a retained dying unit.
#[derive(Clone, Copy)]
pub(super) struct OrderId(u32);

/// Resolve a scenario order through the player's saved-id bucket and then
/// follow the part's complex link. The live command registry can disagree.
#[derive(Clone, Copy)]
pub(crate) struct SavedComplex(pub u32);

impl UnitAddress for SavedComplex {
    fn handle(self, world: &crate::World) -> Option<UnitHandle> {
        super::rec::complex_of(world, super::uu_cases::scenario_unit_in(world, self.0))
    }
}

pub trait UnitAddress: Copy {
    fn handle(self, world: &crate::World) -> Option<UnitHandle>;
    /// The unit at `handle`, which is this address's own.
    fn id(self, world: &crate::World, handle: Option<UnitHandle>) -> Option<crate::ids::UnitId> {
        world.units().id_of_handle(handle)
    }
}
impl UnitAddress for super::rec::UnitRef {
    fn handle(self, _: &crate::World) -> Option<UnitHandle> {
        self.handle
    }
    fn id(self, world: &crate::World, _: Option<UnitHandle>) -> Option<crate::ids::UnitId> {
        self.id_in(world.units())
    }
}
impl UnitAddress for Option<UnitHandle> {
    fn handle(self, _: &crate::World) -> Option<UnitHandle> {
        self
    }
}
impl UnitAddress for UnitHandle {
    fn handle(self, _: &crate::World) -> Option<UnitHandle> {
        Some(self)
    }
}
impl UnitAddress for u64 {
    fn handle(self, _: &crate::World) -> Option<UnitHandle> {
        UnitHandle::from_u64(self)
    }
}
impl UnitAddress for OrderId {
    fn handle(self, world: &crate::World) -> Option<UnitHandle> {
        super::ffi::UnitLookup::Live.resolve_in(world, self.0)
    }
}
impl UnitQueries {
    pub(super) fn order(id: u32) -> UnitQueries<OrderId> {
        UnitQueries { unit: OrderId(id), class: None }
    }
}

impl<U: UnitAddress> UnitQueries<U> {
    pub(crate) fn resolve<'w>(&self, world: &'w crate::World) -> Target<'w> {
        let handle = self.unit.handle(world);
        Target { world, handle, unit: self.unit.id(world, handle), dispatch: self.class }
    }

    pub(crate) fn inspect_target_for<R>(
        &self,
        _owner: &dyn crate::world::game_hooks::GameWorld,
        read: impl FnOnce(Target<'_>) -> R,
        sim_world: &crate::World,
    ) -> R {
        read(self.resolve(sim_world))
    }

    pub(crate) fn inspect_link_for<R>(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        f: impl FnOnce(&crate::World, Option<&crate::world::unit::Unit>) -> R,
        sim_world: &crate::World,
    ) -> R {
        self.inspect_target_for(owner, |target| f(target.world, target.unit()), sim_world)
    }

    #[cfg(test)]
    pub(super) fn inspect_target<R>(&self, read: impl FnOnce(Target<'_>) -> R) -> R {
        crate::world::game_hooks::with_world(|world| read(self.resolve(world)))
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(crate) struct ActionQueries<'a> {
    pub unit: Option<UnitHandle>,
    pub class: Option<UnitClassHandle>,
    pub owner: &'a dyn crate::world::game_hooks::GameWorld,
}

#[cfg(not(test))]
impl Target<'_> {
    pub(super) fn animation(&self) -> u32 {
        self.inspect_class(|_, u, _| Some(u.complex_fields().mAnimation)).unwrap_or_default()
    }
    pub(super) fn outside_attack_animation(&self) -> bool {
        self.animation() != super::uc_anim::UnitGraphic::attack_set(self.world, self.unit())
    }
    pub(super) fn swimming(&self) -> bool {
        self.unit().and_then(|unit| super::pm_host::swim_state(self.world, unit)).unwrap_or(false)
    }
    pub(crate) fn aircraft_carrier(&self) -> bool {
        self.inspect_class(|_, _, class| Some(class.ai_kind() == crate::unit_ids::AiKind::AIRCRAFT_CARRIER))
            .unwrap_or_default()
    }
    pub(super) fn can_idle_armed(&self) -> bool {
        self.inspect_dispatch(|host| !host.land_building() || host.unit_class().fields.mAttack > 0).unwrap_or(true)
    }
    pub(super) fn world_clearing(&self) -> bool {
        self.inspect_class(|w, _, _| Some(WorldView::from_world(w)?.clearing())).unwrap_or_default()
    }
    pub(super) fn is_human(&self) -> bool {
        self.inspect_class(|w, u, _| {
            Some(u.player_in(w)?.player().kind.mKind == crate::units::player_kind::EeUnitsPlayerKindTag::Human)
        })
        .unwrap_or_default()
    }
}

#[cfg(not(test))]
impl ActionQueries<'_> {
    fn queries(&self) -> UnitQueries {
        UnitQueries { unit: self.unit, class: self.class }
    }
    pub(super) fn inspect_target<R>(&self, read: impl FnOnce(Target<'_>) -> R, sim_world: &crate::World) -> R {
        self.queries().inspect_target_for(self.owner, read, sim_world)
    }
    pub(super) fn inspect_link<R>(
        &self,
        f: impl FnOnce(&crate::World, Option<&crate::world::unit::Unit>) -> R,
        sim_world: &crate::World,
    ) -> R {
        self.inspect_target(|target| f(target.world, target.unit()), sim_world)
    }
    fn inspect<R>(
        &self,
        f: impl FnOnce(&crate::World, UnitView<'_>, ClassView<'_>) -> Option<R>,
        sim_world: &crate::World,
    ) -> Option<R> {
        self.inspect_target(|target| target.inspect_class(f), sim_world)
    }
    pub(super) fn step<R>(
        &self,
        apply: impl FnOnce(super::step::UnitStep<'_>) -> R,
        sim_world: &mut crate::World,
    ) -> R {
        // Each action batch can queue presentation work. Resolve the actor
        // again after a callback before any subsequent batch.
        self.owner.update_in(sim_world, |world| apply(super::step::UnitStep::for_tick(world, self.unit)))
    }
    pub(crate) fn is_wall(&self, sim_world: &crate::World) -> bool {
        self.inspect(|_, _, class| Some(class.wall()), sim_world).unwrap_or_default()
    }
    pub(crate) fn rotting_time(&self, sim_world: &crate::World) -> i32 {
        self.inspect_target(|target| target.inspect_dispatch(|host| host.unit_class().fields.mRottingTime), sim_world)
            .unwrap_or_default()
    }
    pub(crate) fn path_attempts_exceeded(&self, sim_world: &mut crate::World) -> bool {
        let Some((attempts, call)) = self.inspect_target(
            |target| {
                target.inspect_class(|w, u, _| {
                    let goal = crate::units::goal_obj::GoalLink::read(w, u.goal_id());
                    let call = goal.prepare(crate::units::rust_goal::GoalAction::MaxPathAttempts);
                    Some((goal.record.map_or(0, |g| g.path_attempts), call))
                })
            },
            sim_world,
        ) else {
            return false;
        };
        attempts as u32 > call.invoke_in(self.owner, crate::units::rust_goal::GoalArgs::None, sim_world) as i32 as u32
    }
    pub(crate) fn no_heading(&self, sim_world: &crate::World) -> bool {
        self.inspect(|_, u, _| Some(u.complex_fields().mInitialContactHeading == -10000.0), sim_world)
            .unwrap_or_default()
    }
    pub(crate) fn build_queue_empty(&self, sim_world: &crate::World) -> bool {
        self.inspect(|_, u, _| Some(u.complex_fields().mCitizenBuildQueue.is_empty()), sim_world).unwrap_or_default()
    }
    pub(crate) fn carrier_traffic(&self, require_clearance: bool, sim_world: &crate::World) -> bool {
        self.inspect(
            |_, u, class| {
                Some(
                    matches!(class.unit_class().fields.mAirTrafficType, 2 | 4)
                        && (!require_clearance || u.complex_fields().mIsClearanceGranted),
                )
            },
            sim_world,
        )
        .unwrap_or_default()
    }
    pub(crate) fn waypoints(&self, sim_world: &crate::World) -> usize {
        self.inspect_link(
            |_, u| u.and_then(|u| u.waypoints.as_deref()).map(crate::units::waypoints::EeUnitsWaypoints::len),
            sim_world,
        )
        .unwrap_or(0)
    }
    pub(crate) fn home_base(&self, sim_world: &crate::World) -> bool {
        self.inspect_link(|_, u| u.is_some_and(|u| u.complex.mHomeBase.is_some()), sim_world)
    }
    pub(crate) fn bomber(&self, sim_world: &crate::World) -> bool {
        self.inspect_target(|target| target.bomber(), sim_world)
    }
    pub(crate) fn fleeing_bomber_needs_control(&self, sim_world: &crate::World) -> bool {
        self.inspect_target(|target| target.fleeing_bomber_needs_control(), sim_world)
    }
    pub(crate) fn pending_conversion_time(&self, sim_world: &crate::World) -> Option<i32> {
        self.inspect(
            |world, u, _| Some((u.complex_fields().mConversionStartTime == 0).then(|| world.game_time_ms() as i32)),
            sim_world,
        )
        .unwrap_or(Some(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass, World};

    #[test]
    fn fleeing_bombers_use_the_dispatch_projectile_and_the_live_aircraft() {
        let mut world = World::new();
        let projectile = ClassId::new(3);
        let mut bomb = UnitClass::new();
        bomb.fields.mCategory = EEUnitCategory::kUnitCategoryBomb;
        world.unit_classes_mut().insert(projectile, bomb);
        let mut bomber = UnitClass::new();
        bomber.links.mProjectileClass = Some(projectile);
        let class = world.unit_classes_mut().insert(ClassId::new(1), bomber);
        let current = ClassId::new(2);
        world.unit_classes_mut().insert(current, UnitClass::new());
        let mut plane = Box::new(Unit::new(true));
        plane.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        plane.unit.mUnitClass = Some(current);
        plane.complex.mIsCommandable = false;
        plane.complex.mFlightTime = 3;
        let (id, unit) = world.units_mut().insert(plane, true);
        let q = UnitQueries { unit, class: Some(class) };
        assert!(q.resolve(&world).fleeing_bomber_needs_control());
        world.units_mut().get_mut(id).unwrap().complex.mIsCommandable = true;
        assert!(!q.resolve(&world).fleeing_bomber_needs_control());
        world.units_mut().remove(id);
        assert!(q.resolve(&world).bomber());
        assert!(!q.resolve(&world).fleeing_bomber_needs_control());
    }

    #[test]
    fn current_goal_resolves_the_bound_generation_and_never_a_reused_slot() {
        let sim_world = &mut crate::World::new();
        use crate::unit_ids::EEUnitGoalKind as K;
        let mut world = World::new();
        let id = world.goals_mut().alloc(K::kGoalLocation as u8, true, 9);
        let point = [12.5, 0., -0.];
        world.goals_mut().set_kind_state(
            id,
            crate::world::GoalKind::Location(crate::units::location::EeUnitsLocationGoal {
                location: point,
                yaw: 0.75,
                ..Default::default()
            }),
        );
        let mut object = Box::new(Unit::new(true));
        object.complex.mGoalState = Some(id);
        let (_, unit) = world.units_mut().insert(object, true);
        let query = UnitQueries { unit, class: None };
        let goal = query.resolve(&world).current_goal();
        assert!(goal.is_kind(K::kGoalLocation));
        let movement = goal.movement().unwrap();
        assert_eq!(movement.location.map(f32::to_bits), point.map(f32::to_bits));
        assert_eq!(movement.yaw, 0.75);
        let prepared = goal.prepare(crate::units::rust_goal::GoalAction::Location);
        world.goals_mut().remove(id);
        let replacement = world.goals_mut().alloc(K::kGoalGather as u8, false, 11);
        assert_ne!(id, replacement);
        let stale = query.resolve(&world).current_goal();
        assert!(!stale.is_kind(K::kGoalGather));
        assert_eq!(stale.gather_resource(), None);
        assert!(stale.movement().is_none());
        // A missing service leaves the dump's seeded point untouched.
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        assert_eq!(prepared.point_for_owner(&owner, [9.; 3], sim_world), [9.; 3]);
    }

    #[test]
    fn action_and_unit_classes_resolve_independently_through_retirement() {
        let mut world = World::new();
        let action = world.unit_classes_mut().insert(ClassId::new(1), UnitClass::new());
        let other = ClassId::new(2);
        let current = world.unit_classes_mut().insert(other, UnitClass::new());
        let mut object = Box::new(Unit::new(true));
        object.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        object.unit.mUnitClass = Some(other);
        let (id, unit) = world.units_mut().insert(object, true);
        let query = UnitQueries { unit, class: Some(action) };
        let target = query.resolve(&world);
        assert_eq!(target.dispatch().unwrap().class.as_handle(), action);
        assert_eq!(target.view().unwrap().class_in(&world).unwrap().handle(), current);
        assert_eq!(target.unit().unwrap().as_handle(), unit);
        assert!(target.stats().is_none());
        let retained = world.units_mut().remove(id).unwrap();
        let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        assert_ne!(id, replacement);
        let target = query.resolve(&world);
        assert!(target.view().is_none());
        assert!(target.dispatch().unwrap().unit.is_none());
        drop(retained);
    }

    #[test]
    fn explicit_owners_isolate_queries_records_and_unit_edits_across_identical_slots() {
        use crate::app::unit_sets::{DbUnitSet, ReplaceSets};
        use crate::units::cu_records::{FloatField, Query, RecordQuery};
        use crate::units::eu_more::{self, record::UnitEdit, UnitRecords};
        use crate::units::uc_create::ClassProfile;
        use crate::world::game_hooks::GameWorld;

        struct StandaloneOwner(std::sync::Mutex<World>);
        impl GameWorld for StandaloneOwner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&World)) {
                f(&self.0.try_lock().expect("non-reentrant World read"));
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut World)) {
                f(&mut self.0.try_lock().expect("non-reentrant World write"));
            }
        }

        let owner_a = StandaloneOwner(std::sync::Mutex::new(World::new()));
        let owner_b = StandaloneOwner(std::sync::Mutex::new(World::new()));

        let setup = |owner: &StandaloneOwner, (unit_type, hp, growth): (u32, i32, f32)| {
            (owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
                eu_more::Game::for_owner(owner).records(
                    |world| {
                        world.skip_handles(unit_type);
                        let mut set = DbUnitSet { mID: 1, ..Default::default() };
                        set.mUnitTypes[0] = 7;
                        ReplaceSets(&[set]).apply_in(world);
                        let cid = ClassId::new(1);
                        let mut cls = UnitClass::new();
                        cls.fields.mUnitType = unit_type;
                        let class = world.unit_classes_mut().insert(cid, cls);
                        let mut unit = Box::new(Unit::new(true));
                        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
                        unit.unit.mUnitClass = Some(cid);
                        unit.unit.mHitPoints = hp;
                        unit.complex.mGrowth = growth;
                        let (id, handle) = world.units_mut().insert(unit, true);
                        (id, handle, class)
                    },
                    sim_world,
                )
            })
        };

        let (id_a, unit_a, class_a) = setup(&owner_a, (7, 45, 1.5));
        let (id_b, unit_b, class_b) = setup(&owner_b, (9, 80, 3.25));
        assert_eq!(id_a, id_b, "both worlds occupy the same initial arena slot and generation");

        // Mutate owner_a through eu_more::Game::for_owner without touching owner_b.
        (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            eu_more::Game::for_owner(&owner_a).records(
                |world| {
                    UnitEdit::HitPoints(60).apply_in(world, unit_a);
                },
                sim_world,
            )
        });

        // RecordQuery::live_in reads each owner independently and never bleeds across worlds.
        assert_eq!(
            (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| Query::HitPoints.live_in(
                &owner_a,
                crate::ids::UnitHandle::from_u64(unit_a),
                sim_world
            )),
            60
        );
        assert_eq!(
            (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| Query::HitPoints.live_in(
                &owner_b,
                crate::ids::UnitHandle::from_u64(unit_b),
                sim_world
            )),
            80
        );
        assert_eq!(
            (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| Query::HitPoints.live_in(
                &owner_b,
                crate::ids::UnitHandle::from_u64(unit_a),
                sim_world
            )),
            0
        );
        assert_eq!(
            (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| FloatField::Growth.live_in(
                &owner_a,
                crate::ids::UnitHandle::from_u64(unit_a),
                sim_world
            )),
            1.5
        );
        assert_eq!(
            (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| FloatField::Growth.live_in(
                &owner_b,
                crate::ids::UnitHandle::from_u64(unit_b),
                sim_world
            )),
            3.25
        );

        // UnitQueries::{inspect_target_for, inspect_link_for} and ClassProfile::in_world.
        let qa = UnitQueries { unit: unit_a, class: Some(class_a) };
        let qb = UnitQueries { unit: unit_b, class: Some(class_b) };
        assert_eq!(
            (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| qa.inspect_target_for(
                &owner_a,
                |t| (t.unit().unwrap().unit.mHitPoints, t.dispatch().unwrap().class.fields.mUnitType),
                sim_world
            )),
            (60, 7),
        );
        assert!((&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| qa.inspect_target_for(
            &owner_b,
            |t| t.unit().is_none() && t.dispatch().is_none(),
            sim_world
        )));
        assert_eq!(
            (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| qb.inspect_target_for(
                &owner_b,
                |t| t.view().unwrap().hit_points(),
                sim_world
            )),
            80,
        );
        assert_eq!(
            (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| qa.inspect_link_for(
                &owner_a,
                |_, u| u.map(|u| u.unit.mHitPoints),
                sim_world
            )),
            Some(60)
        );
        // Read membership with the same records as the rest of the caller.
        (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            qa.inspect_target_for(
                &owner_a,
                |t| {
                    assert_eq!(ClassProfile::in_world(t.world, ClassId::new(1)).unwrap().unit_type, 7);
                    assert!(UnitMembership { unit: UnitHandle::from_u64(unit_a), index: 0 }.resolve(t.world));
                },
                sim_world,
            )
        });
        (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            qb.inspect_target_for(
                &owner_b,
                |t| {
                    assert_eq!(ClassProfile::in_world(t.world, ClassId::new(1)).unwrap().unit_type, 9);
                    assert!(!UnitMembership { unit: UnitHandle::from_u64(unit_b), index: 0 }.resolve(t.world));
                    assert!(!UnitMembership { unit: UnitHandle::from_u64(unit_a), index: 0 }.resolve(t.world));
                },
                sim_world,
            )
        });
        assert_eq!(
            (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| Query::InUnitSet(0).live_in(
                &owner_a,
                crate::ids::UnitHandle::from_u64(unit_a),
                sim_world
            )),
            1
        );
        assert_eq!(
            (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| Query::InUnitSet(0).live_in(
                &owner_b,
                crate::ids::UnitHandle::from_u64(unit_b),
                sim_world
            )),
            0
        );
    }
}
