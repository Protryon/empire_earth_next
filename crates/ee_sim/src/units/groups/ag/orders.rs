//! The orders of a group's members, one by one.

use super::*;

#[derive(Debug, PartialEq)]
pub(super) enum DropOff {
    Queue,
    Store {
        storage: UnitHandle,
        gathering: Option<GoalId>,
    },
    /// An empty gatherer keeps its gather goal (port divergence, below).
    Keep,
    Move([f32; 3]),
}

/// Resolve the existing goal, the cargo type and a fallback destination in
/// one read. Clearing gathered resources and assigning goals can reenter.
///
/// Port divergence: the original sent every member without a load it could deposit to a plain Location goal beside
/// the storage, so a gatherer that was empty at the click (waiting for a place at a bush or mine, or just back from
/// a trip) dropped its gather goal and stood idle at the building. A right click on a drop site with a gathering
/// group then left most of the group idle there. Such a member now keeps its gather goal: it has nothing to drop
/// off and goes on gathering, as the carriers do after their deposit.
fn drop_off(
    records: &impl AgRecords,
    member: (UnitHandle, EeUnitsAgUnit),
    storage: Option<UnitHandle>,
    queued: bool,
) -> DropOff {
    let (unit, s) = member;
    if queued && s.has_work() {
        return DropOff::Queue;
    }
    if let Some(storage) = storage.filter(|&u| s.resource_amount > 0 && records.can_take(u, s.resource_type)) {
        let gathering = records.gather_targets(s.goal_state).and(s.goal_state);
        return DropOff::Store { storage, gathering };
    }
    if s.resource_amount <= 0 && records.gather_targets(s.goal_state).is_some_and(|(resource, _)| resource.is_some()) {
        return DropOff::Keep;
    }
    let st = records.unit(storage);
    let mut tile = st.tile_or_far();
    if let Some(storage) = storage.filter(|_| st.tile_size > 1) {
        let (x, y) = records.nearest_footprint(unit, storage);
        if records.has_tile(x, y) {
            tile = (x, y);
        }
    }
    DropOff::Move([tile.0 as f32, tile.1 as f32, 0.])
}

/// Only data read before the first member receives its order belongs here.
/// Member state, suitability and conversion flags are refreshed after callbacks.
#[derive(Clone, Copy)]
pub(super) enum GroupTask {
    Disband,
    Formation { unload: bool },
    DropOff(Option<UnitHandle>),
    Gather(Option<UnitHandle>),
    AttackLocation,
    AttackUnit(Option<UnitHandle>),
    Heal { patient: Option<UnitHandle>, location: [f32; 3] },
    Explore,
    Patrol,
    None,
}

pub(super) enum MemberOrder {
    DropOff(DropOff),
    Gather {
        resource: Option<UnitHandle>,
        tile: (i32, i32),
        current_goal: Option<GoalId>,
        behind: bool,
        reachable: Option<bool>,
    },
    GatherOrder {
        clear: bool,
        behind: bool,
    },
    Ground {
        behind: bool,
    },
    Attack {
        behind: bool,
        plan: AttackPlan,
    },
    Heal {
        location: [f32; 3],
        commandable: bool,
        mobile: bool,
    },
    HeldGoal {
        behind: bool,
    },
    HeldLocation(NewLocation),
    Explore {
        airport: Option<(i32, i32)>,
        takeoff: bool,
    },
    Move([f32; 3]),
    Follow,
}

/// Decisions that depend on records a reachability or conversion callback
/// can change. If the callback leaves no order, scan the next member in place.
pub(super) enum AfterCheck {
    Reachable { unit: UnitHandle, resource: Option<UnitHandle>, current_goal: Option<GoalId>, behind: bool },
    Conversion { unit: UnitHandle, class: Option<UnitClassHandle>, behind: bool, converts: bool },
}

impl AfterCheck {
    fn resolve(self, r: &impl AgRecords, state: EeUnitsAgGroup) -> Option<(UnitHandle, MemberOrder)> {
        match self {
            Self::Reachable { unit, resource, current_goal, behind } => {
                let current = r.gather_targets(current_goal).map(|(resource, _)| resource);
                if current == Some(resource) {
                    return None;
                }
                let clear = !behind
                    && current.flatten().is_some_and(|id| {
                        let old = r.unit(id);
                        old.resource_type != ResourceType::WOOD && old.family != known::family::ANIMAL
                    });
                Some((unit, MemberOrder::GatherOrder { clear, behind }))
            }
            Self::Conversion { unit, class, behind, converts } => {
                let plan = if converts && r.is_convert_attack(state.goal) {
                    AttackPlan::Convert
                } else if r.can_attack_class(unit, class) {
                    AttackPlan::PriestAttack
                } else {
                    return None;
                };
                Some((unit, MemberOrder::Attack { behind, plan }))
            }
        }
    }
}

/// Keep the original member count and goal targets. Resolve each eligible
/// member and its order together, stopping before the first callback.
pub(super) struct Orders {
    group: crate::ids::GroupId,
    pub(super) state: EeUnitsAgGroup,
    pub(super) task: GroupTask,
    pub(super) remaining: std::ops::Range<u32>,
}

impl Orders {
    fn begin(r: &impl AgRecords, group: crate::ids::GroupId) -> Self {
        let state = r.group(group);
        let goal = state.goal;
        let task = if state.count == 0 {
            GroupTask::None
        } else {
            match state.action {
                EEUnitActionID::kActionDisband => GroupTask::Disband,
                EEUnitActionID::kActionUnloadTransport | EEUnitActionID::kActionPrepareToMove => {
                    GroupTask::Formation { unload: state.action == EEUnitActionID::kActionUnloadTransport }
                }
                EEUnitActionID::kActionDropoffResource => {
                    GroupTask::DropOff(r.gather_targets(goal).unwrap_or_default().1)
                }
                EEUnitActionID::kActionGatherResource => {
                    GroupTask::Gather(r.gather_targets(goal).unwrap_or_default().0)
                }
                EEUnitActionID::kActionAttackLocation => GroupTask::AttackLocation,
                EEUnitActionID::kActionAttackEnemyUnit => GroupTask::AttackUnit(r.attack_target(goal)),
                EEUnitActionID::kActionHealUnit => {
                    let patient = r.heal_target(goal);
                    GroupTask::Heal { patient, location: r.unit(patient).location }
                }
                EEUnitActionID::kActionFindUnexploredArea => GroupTask::Explore,
                EEUnitActionID::kActionMoveToNextPatrolPoint => GroupTask::Patrol,
                _ => GroupTask::None,
            }
        };
        Self { group, state, task, remaining: 0..state.count }
    }

    pub(super) fn next(&mut self, r: &impl AgRecords) -> Option<(UnitHandle, MemberOrder)> {
        if matches!(self.task, GroupTask::None | GroupTask::Disband | GroupTask::Formation { .. }) {
            return None;
        }
        let queued = self.state.queued != 0;
        for i in self.remaining.by_ref() {
            let Some((u, s)) = r.member(self.group, i) else { continue };
            let commandable = s.commandable != 0;
            if !commandable && !matches!(self.task, GroupTask::Heal { .. }) {
                continue;
            }
            let held = s.flies() && s.container.is_some();
            let behind = queued && s.has_work();
            let order = match self.task {
                GroupTask::DropOff(storage) => MemberOrder::DropOff(drop_off(r, (u, s), storage, queued)),
                GroupTask::Gather(resource) => {
                    let t = r.unit(resource);
                    MemberOrder::Gather {
                        resource,
                        tile: t.tile_or_far(),
                        current_goal: s.goal_state,
                        behind,
                        reachable: None,
                    }
                }
                GroupTask::AttackLocation if s.can_attack_ground == 0 => continue,
                GroupTask::AttackLocation if held => MemberOrder::HeldGoal { behind },
                GroupTask::AttackLocation => MemberOrder::Ground { behind },
                GroupTask::AttackUnit(enemy) => {
                    MemberOrder::Attack { behind, plan: AttackPlan::choose(r, (u, s), enemy, queued) }
                }
                GroupTask::Heal { location, .. } if held => {
                    MemberOrder::HeldLocation(NewLocation::plain(location, false))
                }
                GroupTask::Heal { location, .. } => {
                    let mobile = s.max_velocity > 0.;
                    if !commandable && !mobile {
                        continue;
                    }
                    MemberOrder::Heal { location, commandable, mobile }
                }
                GroupTask::Explore if held => MemberOrder::HeldGoal { behind: false },
                GroupTask::Explore => MemberOrder::Explore {
                    airport: (s.unit_type == known::unit::B_AIRPORT).then_some(s.tile_or_far()),
                    takeoff: s.flies() && s.landed(),
                },
                GroupTask::Patrol => {
                    let location = || r.unit(r.patrol_point(self.state.goal)).location;
                    if held {
                        MemberOrder::HeldLocation(NewLocation::plain(location(), true))
                    } else if s.can_patrol == 0
                        && (s.detached == 0 || !r.has_action(s.class_obj, EEUnitActionID::kActionGetNextPatrolPoint))
                    {
                        MemberOrder::Move(location())
                    } else {
                        MemberOrder::Follow
                    }
                }
                GroupTask::None | GroupTask::Disband | GroupTask::Formation { .. } => return None,
            };
            return Some((u, order));
        }
        None
    }
}

/// Carry only decisions and the original scan bounds across callbacks.
pub struct Plan {
    pub(in crate::units) group: crate::ids::GroupId,
    pub(super) orders: Option<Orders>,
    pub(super) resume: Option<AfterCheck>,
    pub(super) pending: Option<(UnitHandle, MemberOrder)>,
    pub(in crate::units) location: Option<[f32; 3]>,
}

impl Plan {
    pub(in crate::units) fn new(group: crate::ids::GroupId) -> Self {
        Self { group, orders: None, resume: None, pending: None, location: None }
    }

    /// A previous assignment may still owe an output callback. Keep its
    /// selected member and tile stable until reachability can be tested.
    /// A standalone runner can retain outputs through the entire tick.
    /// Crossing the edit boundary once is sufficient even if they remain.
    pub(in crate::units) fn prepare<R: AgRecords>(
        &mut self,
        records: &mut R,
        outputs_pending: bool,
        check: impl FnOnce(&mut R, UnitHandle, (i32, i32)) -> bool,
    ) -> Option<(Option<GoalId>, bool)> {
        let resuming = self.pending.is_some();
        let location = self.advance(records);
        if resuming || !outputs_pending {
            self.check_target(|unit, tile| check(records, unit, tile));
        }
        location
    }

    fn check_target(&mut self, check: impl FnOnce(UnitHandle, (i32, i32)) -> bool) {
        if let Some((unit, MemberOrder::Gather { tile, reachable, .. })) = &mut self.pending {
            *reachable = Some(check(*unit, *tile));
        }
    }
    /// Prepare the next command or request a formation goal location. The
    /// caller publishes the unload flag before resolving the location.
    pub(super) fn advance(&mut self, r: &impl AgRecords) -> Option<(Option<GoalId>, bool)> {
        if matches!(self.pending, Some((_, MemberOrder::Gather { reachable: None, .. }))) {
            return None;
        }
        let orders = self.orders.get_or_insert_with(|| Orders::begin(r, self.group));
        if let GroupTask::Formation { unload } = orders.task {
            if unload {
                orders.state.moves_together = 1;
            }
            return Some((orders.state.goal, unload));
        }
        self.pending = self.resume.take().and_then(|check| check.resolve(r, orders.state)).or_else(|| orders.next(r));
        None
    }
}

/// `Plan`: hands the group's goal to its units by the group's action.
pub fn plan<H: AgHost + ?Sized>(h: &mut H, g: crate::ids::GroupId, sim_world: &mut crate::World) {
    let mut cursor = Plan::new(g);
    h.advance_plan(&mut cursor, sim_world);
    plan_from(h, cursor, sim_world);
}

/// A hunt puts a temporary attack in front of its gather order, and Shift
/// leaves further waypoints or jobs behind the current one. SetGoal alone
/// replaces only the front goal, so the rest would resume after this order.
/// Only a Shift order should leave a unit's pending orders in place.
pub(super) fn replace_work<H: AgHost + ?Sized>(
    h: &mut H,
    unit: UnitHandle,
    goal: Option<GoalId>,
    world: &mut crate::World,
) {
    if super::super::goals::queue_len(unit, 0, world).is_some_and(|len| len > 1) {
        h.clear_goal_queue(unit, 0, world);
    }
    h.set_goal(unit, QueueEntry { goal, index: 0 }, world);
}
