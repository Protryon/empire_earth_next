//! Respond to the current attacker, then recruit nearby allies in reverse scan order.
//! Reachability, goal changes and final reference releases can reenter simulation.

use super::leaves::{sight_in, Sight};
use super::store::{player_of_in, stats_of_in, unit_of_in};
use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::step::FinalRelease;
use crate::world::UnitView;
use crate::World;

const NAVAL_CITIZEN: u32 = 0x16;
const ATTACK_UNIT: i32 = 2;

pub(super) struct Behavior {
    targets_enemies: bool,
    pub(super) moves_freely: bool,
}

impl Behavior {
    pub(super) fn read(world: &World, unit: &crate::world::Unit) -> Option<Self> {
        let b = crate::world::unit_fields::behavior_fields(world, unit.complex.mBehavior)?;
        let melee = world.class(unit.unit.mUnitClass?)?.fields.mIsMelee;
        Some(Self {
            targets_enemies: b.mCanTargetEnemies,
            moves_freely: b.mCanMoveFreely || if melee { b.mMeleeCanMoveFreely } else { b.mRangedCanMoveFreely },
        })
    }
}

fn attacker_in(world: &World, unit: Option<UnitHandle>) -> Option<UnitHandle> {
    world.units().key_of(world.units().get_by_handle(unit)?.complex.mLastAttacker?)
}

#[derive(Clone, Copy)]
struct Retaliation {
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    attacker_id: u32,
}

impl Retaliation {
    fn begin(world: &World, unit: Option<UnitHandle>) -> (Self, Sight) {
        let attacker = world
            .units()
            .get_by_handle(unit)
            .and_then(|u| u.complex.mLastAttacker)
            .and_then(|id| world.units().get(id));
        let (target, attacker_id) = attacker.map_or((None, 0), |u| (u.key(), u.rts.mUnitID));
        let player = UnitView::from_world_handle(world, unit).and_then(|u| u.player_in(world)).map(|p| p.key());
        (Self { unit, target, attacker_id }, sight_in(world, target, Some(player), true))
    }

    fn destination(self, world: &World, visible: bool) -> Option<[f32; 3]> {
        if visible {
            return None;
        }
        let record = unit_of_in(world, self.unit)?;
        let velocity = stats_of_in(world, record.stats).map_or(0., |s| f32::from_bits(s.max_velocity));
        if velocity == 0. {
            return None;
        }
        let [x, y, _] =
            UnitView::from_world_handle(world, self.target).map(|u| u.location_in(world)).unwrap_or_default();
        Some([x, y, 0.])
    }

    /// The defending player can change during retaliation. Citizens do
    /// not call allies against nature, and nature never calls for help.
    fn recruit_for(self, world: &World) -> Option<PlayerHandle> {
        let caller = unit_of_in(world, self.unit)?;
        if player_of_in(world, caller.player)?.id == 0 {
            return None;
        }
        if matches!(caller.category, super::world::W_CATEGORY_LAND_CITIZEN | NAVAL_CITIZEN) {
            let other = unit_of_in(world, self.target)?;
            if player_of_in(world, other.player)?.id == 0 {
                return None;
            }
        }
        caller.player
    }
}

/// Read each helper just before asking it. An earlier helper may have changed
/// its owner, its orders, or even whether it is still alive.
fn eligible_in(world: &World, helper: Option<UnitHandle>, player: Option<PlayerHandle>) -> bool {
    let Some(unit) = unit_of_in(world, helper) else { return false };
    if unit.hit_points <= 0
        || unit.player != player
        || unit.category == super::world::W_CATEGORY_LAND_CITIZEN
        || u32::from(unit.class_flags) & super::reads::EE_COMBAT_CLASS_PROJECTILE != 0
    {
        return false;
    }
    world
        .units()
        .get_by_handle(helper)
        .and_then(|u| Behavior::read(world, u))
        .is_some_and(|b| b.targets_enemies && b.moves_freely)
}

/// Check the current order after the recorded ignore test. An idle unit may
/// help, as may one besieging a land building with no attack strength.
fn available_in(world: &World, helper: Option<UnitHandle>) -> bool {
    let Some(unit) = unit_of_in(world, helper) else { return false };
    if unit.goal_kind == -1 {
        return true;
    }
    if unit.goal_kind != ATTACK_UNIT {
        return false;
    }
    let Some(goal) = world.units().get_by_handle(helper).and_then(|u| u.complex.mGoalState) else { return false };
    if crate::units::goal_obj::goal_b1c_in(world, goal) {
        return false;
    }
    let target = super::goal_objects::GoalRecord::in_world(world, goal).attack().target;
    let Some(building) = unit_of_in(world, target) else { return false };
    building.land_building != 0 && stats_of_in(world, building.stats).is_none_or(|s| f32::from_bits(s.attack) == 0.)
}

#[cfg(not(test))]
pub(super) fn can_attack_in(world: &World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
    let class = crate::units::rec::unit_class_handle_in(world, UnitHandle::opt_u64(target));
    crate::units::uh_body::attack_class(world, UnitHandle::opt_u64(unit), class)
}

impl Retaliation {
    /// Assistance can replace the original attacker. The last holder must
    /// keep the current link visible to destruction callbacks.
    fn release_attacker(self, world: &mut World) -> Option<FinalRelease> {
        FinalRelease::take(world, UnitHandle::from_u64(attacker_in(world, self.unit)?.raw_u64()))
    }

    fn clear_attacker(self, world: &mut World) {
        if let Some(u) = world.units_mut().get_by_handle_mut(self.unit) {
            u.complex.mLastAttacker = None;
        }
    }

    fn order(world: &mut World, unit: Option<UnitHandle>) -> (Self, crate::units::goals::PendingCombatOrder) {
        let (response, sight) = Self::begin(world, unit);
        let seen = sight.resolve(world, response.target, true);
        let order = crate::units::goals::CombatOrder::Retaliate {
            target: UnitHandle::opt_u64(response.target),
            location: response.destination(world, seen),
        };
        (response, order.begin(world, UnitHandle::opt_u64(unit)))
    }
}

#[cfg(not(test))]
pub(crate) fn attacked(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    use super::{capture_units::game::ActionSample, cg_context, cg_query, cg_world};
    use std::ops::ControlFlow::{Break, Continue};

    enum Next {
        Resume,
        Search(UnitHandle, super::world::AttackSearch),
        Assist(UnitHandle),
        Release(FinalRelease),
        Done(u32),
    }

    let mut response = None;
    let mut goal = None;
    let mut candidates = None;
    let mut completed = None;
    let mut released = false;
    // Reachability can leave its input unchanged. Reuse the previous tile.
    let mut tile = [0; 2];
    loop {
        let mut order = None;
        let mut sample = None;
        let next = (|w: &mut crate::World| {
            let response = *response.get_or_insert_with(|| {
                let (response, pending) = Retaliation::order(w, unit);
                order = Some(pending);
                response
            });
            // A queue callback can change the defender's player before
            // recruitment. A completed queue only needs its goal handle.
            if order.as_ref().is_some_and(|pending| pending.needs_callback() || w.has_outputs()) {
                return Next::Resume;
            }
            let target = response.target;
            let (player, nearby) = candidates.get_or_insert_with(|| {
                response.recruit_for(w).map(|p| (Some(p), cg_world::nearby_allies(w, unit, 5.))).unwrap_or_default()
            });
            loop {
                // Do not repeat eligibility or the recorded ignore check
                // when a path search resumes for an admitted helper.
                let (near, route) = if let Some((helper, route)) = completed.take() {
                    (helper, Some(route))
                } else {
                    let Some(near) = nearby.pop() else { break };
                    let helper = Some(near);
                    if !eligible_in(w, helper, *player)
                        || !can_attack_in(w, helper, target)
                        || super::world::is_target_ignored(w, helper, target, true)
                        || !available_in(w, helper)
                    {
                        continue;
                    }
                    (near, None)
                };
                let [x, y] = &mut tile;
                let mut request = cg_query::ReachRequest::Candidate(x, y);
                match request.advance(w, [Some(near), target], route) {
                    Continue(search) => return Next::Search(near, search),
                    Break(true) => return Next::Assist(near),
                    Break(false) => super::world::ignore_target(w, Some(near), target),
                }
            }
            if !released {
                if let Some(release) = response.release_attacker(w) {
                    return Next::Release(release);
                }
            }
            response.clear_attacker(w);
            sample = ActionSample::read(w, unit, None);
            Next::Done(response.attacker_id)
        })(sim_world);
        if let Some(pending) = order {
            goal = Some(pending.finish(owner, sim_world));
        }
        match next {
            Next::Resume => {}
            Next::Search(near, search) => completed = Some((near, search.run(owner, sim_world))),
            Next::Assist(near) => cg_context::assist(owner, Some(near), goal, sim_world),
            Next::Release(release) => {
                release.finish(owner, sim_world);
                released = true;
            }
            Next::Done(attacker_id) => {
                if let Some(sample) = sample {
                    sample.commit(cg_query::EE_COMBAT_XA_ATTACKED, attacker_id);
                }
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{BehaviorId, ClassId, PlayerId, StatsHandle};
    use crate::world::{Player, Unit, UnitClass, UnitClassUpgrade};
    use ee_data::tables::{EeDataUnitBehaviorFields, SimulationData};

    fn arena() -> (World, [Option<UnitHandle>; 3]) {
        let mut w = World::new();
        let mut data = SimulationData::default();
        data.behaviors.push(Some((
            1,
            EeDataUnitBehaviorFields { mCanTargetEnemies: true, mRangedCanMoveFreely: true, ..Default::default() },
        )));
        data.behaviors.push(Some((2, EeDataUnitBehaviorFields { mCanMoveFreely: true, ..Default::default() })));
        w.install_data(std::sync::Arc::new(data));
        for slot in [1u8, 2] {
            let mut p = Box::new(Player::new());
            p.rts.mPlayerID = u32::from(slot);
            w.set_player(PlayerId::new(slot).unwrap(), p);
        }
        let handles = [1u16, 2, 3].map(|n| {
            let class = ClassId::new(n);
            w.unit_classes_mut().insert(class, UnitClass::new());
            let mut u = Box::new(Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.rts.mPlayer = PlayerId::new(if n == 2 { 2 } else { 1 });
            u.unit.mHitPoints = 10;
            u.unit.mUnitClass = Some(class);
            u.complex.mBehavior = Some(BehaviorId::new(0));
            u.physical_model.location.m[0][3] = f32::from(n);
            u.physical_model.location.m[1][3] = 5.;
            u.physical_model.location.m[2][3] = 8.;
            let (id, h) = w.units_mut().insert(u, false);
            w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            h
        });
        let target = w.units().id_of_handle(handles[1]);
        w.units_mut().get_by_handle_mut(handles[0]).unwrap().complex.mLastAttacker = target;
        (w, handles.map(UnitHandle::from_u64))
    }

    #[test]
    fn hidden_attacker_gets_a_ground_goal_only_for_a_mobile_defender() {
        let (mut w, [unit, target, helper]) = arena();
        w.units_mut().get_by_handle_mut(target).unwrap().rts.mUnitID = 55;
        let (response, sight) = Retaliation::begin(&w, unit);
        w.units_mut().get_by_handle_mut(target).unwrap().rts.mUnitID = 56;
        assert_eq!(response.attacker_id, 55);
        assert_eq!(sight, Sight::Visible(true));
        assert_eq!(response.target, target);
        assert_eq!(response.destination(&w, false), None);
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.mMaxVelocity = 1.5;
        let id = StatsHandle::from_u64(w.register_upgrade(stats));
        w.units_mut().get_by_handle_mut(unit).unwrap().unit.mStats = id;
        assert_eq!(response.destination(&w, true), None);
        assert_eq!(response.destination(&w, false), Some([2., 5., 0.]));
        let next = w.units().id_of_handle(helper);
        w.units_mut().get_by_handle_mut(unit).unwrap().complex.mLastAttacker = next;
        assert_eq!(attacker_in(&w, unit), helper);
        w.units_mut().remove(next.unwrap());
        assert_eq!(attacker_in(&w, unit), None);
    }

    #[test]
    fn retaliation_binds_the_initial_target_before_recruitment() {
        let sim_world = &mut crate::World::new();
        use crate::world::game_hooks::{GameWorld, TestOwner};
        let (mut w, [unit, target, _]) = arena();
        w.goals_mut().enable_fixture_orders();
        crate::units::goals::grow_unit_goal_queues(w.units_mut().get_by_handle_mut(unit).unwrap(), 1);
        w.units_mut().get_by_handle_mut(target).unwrap().rts.mUnitID = 123;
        let (response, pending) = Retaliation::order(&mut w, unit);
        assert_eq!((response.target, response.attacker_id), (target, 123));
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(w));
        let goal = pending.finish(owner, sim_world);
        owner.inspect(|world| {
            assert_eq!(super::super::goal_objects::GoalRecord::in_world(world, goal).attack().target, target);
            assert_eq!(attacker_in(world, unit), target);
        });
    }

    #[test]
    fn retaliation_releases_the_current_link_and_preserves_the_original_capture_id() {
        let (mut w, [unit, target, helper]) = arena();
        w.units_mut().get_by_handle_mut(target).unwrap().rts.mUnitID = 77;
        let response = Retaliation::begin(&w, unit).0;
        let changed = w.units().id_of_handle(helper).unwrap();
        w.units_mut().get_by_handle_mut(unit).unwrap().complex.mLastAttacker = Some(changed);
        w.units_mut().add_holder(changed);
        assert!(response.release_attacker(&mut w).is_none());
        assert_eq!(w.units().holders(changed), Some(1));
        assert!(response.release_attacker(&mut w).is_some());
        assert_eq!(attacker_in(&w, unit), helper);
        response.clear_attacker(&mut w);
        assert_eq!(attacker_in(&w, unit), None);
        assert_eq!(response.attacker_id, 77);
    }

    #[test]
    fn caller_uses_current_player_and_citizens_do_not_recruit_against_nature() {
        let (mut w, [unit, _, _]) = arena();
        let (response, _) = Retaliation::begin(&w, unit);
        let second = PlayerId::new(2).unwrap();
        w.player_mut(second).unwrap().rts.mPlayerID = 0;
        assert_eq!(response.recruit_for(&w), w.player_key(PlayerId::new(1).unwrap()));
        w.unit_classes_mut().get_mut(ClassId::new(1)).unwrap().fields.mCategory = NAVAL_CITIZEN;
        assert_eq!(response.recruit_for(&w), None);
        w.units_mut().get_by_handle_mut(unit).unwrap().rts.mPlayer = Some(second);
        w.player_mut(second).unwrap().rts.mPlayerID = 2;
        assert_eq!(response.recruit_for(&w), w.player_key(second));
    }

    #[test]
    fn helpers_need_live_allied_units_with_matching_movement_and_target_permissions() {
        let (mut w, [unit, _, helper]) = arena();
        let player = Retaliation::begin(&w, unit).0.recruit_for(&w).unwrap();
        assert!(eligible_in(&w, helper, Some(player)));
        assert!(!eligible_in(&w, helper, PlayerHandle::from_u64(w.player_handle(PlayerId::new(2).unwrap()))));
        let class = ClassId::new(3);
        w.unit_classes_mut().get_mut(class).unwrap().fields.mIsMelee = true;
        assert!(!eligible_in(&w, helper, Some(player)));
        w.unit_classes_mut().get_mut(class).unwrap().fields.mIsMelee = false;
        w.units_mut().get_by_handle_mut(helper).unwrap().complex.mBehavior = Some(BehaviorId::new(1));
        assert!(!eligible_in(&w, helper, Some(player)));
        w.units_mut().get_by_handle_mut(helper).unwrap().complex.mBehavior = Some(BehaviorId::new(0));
        w.unit_classes_mut().get_mut(class).unwrap().fields.mIsProjectile = true;
        assert!(!eligible_in(&w, helper, Some(player)));
        w.unit_classes_mut().get_mut(class).unwrap().fields.mIsProjectile = false;
        assert!(eligible_in(&w, helper, Some(player)));
        w.units_mut().get_by_handle_mut(helper).unwrap().unit.mHitPoints = 0;
        assert!(!eligible_in(&w, helper, Some(player)));
    }

    #[test]
    fn only_idle_and_interruptible_unarmed_building_attacks_can_assist() {
        use crate::combat::goal_attack::EeCombatAttackGoal;
        use crate::world::goal::GoalKind;
        let (mut w, [_, target, helper]) = arena();
        assert!(available_in(&w, helper));
        let goal = w.goals_mut().alloc(2, false, 0);
        w.units_mut().get_by_handle_mut(helper).unwrap().complex.mGoalState = Some(goal);
        w.goals_mut().set_kind_state(goal, GoalKind::AttackUnit(EeCombatAttackGoal { target, ..Default::default() }));
        assert!(!available_in(&w, helper));
        w.unit_classes_mut().get_mut(ClassId::new(2)).unwrap().fields.mIsLandBuildingClass = true;
        assert!(available_in(&w, helper));
        w.goals_mut().get_mut(goal).unwrap().b1c = true;
        assert!(!available_in(&w, helper));
        w.goals_mut().get_mut(goal).unwrap().b1c = false;
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.mAttack = 4.;
        let id = StatsHandle::from_u64(w.register_upgrade(stats));
        w.units_mut().get_by_handle_mut(target).unwrap().unit.mStats = id;
        assert!(!available_in(&w, helper));
        w.goals_mut().remove(goal);
        assert!(!available_in(&w, helper));
    }
}
