//! The steps of the goal, and the units that are replaced meanwhile.

use super::*;

/// A price is sampled before the cost trace. Credit the live worker's
/// player afterwards. The last credit shares the destination read.
pub struct FoundationRefund {
    pub(super) outer: UnitHandle,
    pub(super) worker: UnitHandle,
    pub(super) node: TechNodeId,
    pub(super) point: [f32; 3],
    pub(super) credit: Option<(ResourceType, i32)>,
}

impl FoundationRefund {
    pub(super) fn destination(self, records: &mut impl Construction) -> BuildAction {
        let point = if self.point[0] <= 0.0 { records.fields(Some(self.outer)).location } else { self.point };
        BuildAction::Location { outer: Some(self.outer), cancel: None, point }
    }
}

pub struct RefundPrice {
    pub(super) refund: FoundationRefund,
    pub(super) resource: ResourceType,
    pub(super) pricing: crate::tech::pricing::PreparedCost,
    pub(super) computer: Option<crate::cp::player::CostScale>,
}

impl RefundPrice {
    pub(super) fn finish(mut self, world: &crate::World) -> BuildStep {
        let cost = self.pricing.resource(world, self.resource, 1.);
        self.refund.credit = Some((self.resource, self.computer.map_or(cost, |scale| scale.apply(cost))));
        BuildStep::Refund(self.refund)
    }
}

pub enum BuildStep {
    Refund(FoundationRefund),
    Command(WorkTick),
    ClearSite(GoalId),
    Animated { worker: UnitHandle, target: Option<UnitHandle>, complex: Option<UnitHandle>, node: Option<TechNodeId> },
}

pub enum BuildAction {
    Price(RefundPrice),
    Gate {
        complex: UnitHandle,
        part: Option<UnitHandle>,
    },
    Resources,
    Wait,
    Clear(UnitHandle),
    Begin {
        target: Option<UnitHandle>,
        complex: Option<UnitHandle>,
        node: Option<TechNodeId>,
        effect: Option<TechnologyId>,
    },
    Deposit {
        complex: UnitHandle,
        schedule: BuildSchedule,
    },
    Location {
        outer: Option<UnitHandle>,
        cancel: Option<Option<TechNodeId>>,
        point: [f32; 3],
    },
    Gather(UnitHandle),
    Tend {
        target: Option<UnitHandle>,
        deposit: bool,
    },
    Wall,
    Drop(UnitHandle),
    Help(UnitHandle),
}

impl super::super::goal_obj::GoalMutation for BuildStep {
    type Pending = Option<BuildAction>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        self.advance(world)
    }
}

impl BuildStep {
    /// A shift-queued build only falls through to the smart task for a farm.
    /// Count users after queue checks, since the lookup can insert a zero entry.
    fn next_work(records: &mut impl Construction, tick: WorkTick) -> Option<BuildAction> {
        let worker = records.fields(Some(tick.worker));
        if !worker.human || records.other_goal_queued(tick.worker, tick.goal) {
            return None;
        }
        let Held::Object(unit) = records.build(tick.goal).target else { return None };
        let site = records.fields(Some(unit));
        let target = site.complex;
        if site.unit_type == known::unit::B_FARM {
            if (records.farm_users(Some(unit)) as i32) < 1 {
                Some(BuildAction::Gather(unit))
            } else {
                Some(BuildAction::Tend { target, deposit: false })
            }
        } else if worker.shift_queued_build {
            None
        } else if site.has_role(Role::FoodDropSite) {
            Some(BuildAction::Tend { target, deposit: true })
        } else if site.wall && !site.tower {
            Some(BuildAction::Wall)
        } else {
            let drop_site = target.filter(|_| site.drop_site);
            Some(drop_site.map_or(BuildAction::Help(unit), BuildAction::Drop))
        }
    }

    pub(super) fn advance(self, records: &mut impl Construction) -> Option<BuildAction> {
        let tick = match self {
            Self::Refund(refund) => return Some(records.refund(refund)),
            Self::Command(tick) => tick,
            Self::ClearSite(goal) => {
                let target = records.build(goal).target.object();
                let u = records.fields(target);
                return (!u.has_role(Role::Farm) && u.tile && u.valid)
                    .then(|| target.map(BuildAction::Clear))
                    .flatten();
            }
            Self::Animated { worker, target, complex, node } => {
                let site = records.fields(complex);
                let schedule = BuildSchedule::Begin { target, complex, node };
                if let Some(complex) = complex.filter(|_| site.hit_points > 0 && site.built) {
                    return Some(BuildAction::Deposit { complex, schedule });
                }
                schedule.apply(worker, records);
                return None;
            }
        };
        match records.command(tick.worker) {
            EEUnitActionID::kActionMoveToRepairSite => {
                records.reset_physics(tick.worker);
                None
            }
            EEUnitActionID::kActionChangeTargetForSpecialRepair => {
                let target = records.build(tick.goal).target.object();
                let u = records.fields(target);
                let complex = u.complex.filter(|_| u.category == EEUnitCategory::kUnitCategoryGate)?;
                Some(BuildAction::Gate { complex, part: records.attack_part(tick.worker, complex) })
            }
            EEUnitActionID::kActionInsufficientResources => Some(BuildAction::Resources),
            EEUnitActionID::kActionTaskSmartCitizen => Self::next_work(records, tick),
            EEUnitActionID::kActionConvertToLocationGoal => {
                let b = records.build(tick.goal);
                let complex = records.fields(b.target.object()).complex;
                let c = records.fields(complex);
                let outer = c.first.or(complex);
                let site = if outer == complex { c } else { records.fields(outer) };
                let cancel = (site.foundation && site.hit_points > 0).then_some(b.node);
                let point = if cancel.is_none() && b.location[0] <= 0.0 { site.location } else { b.location };
                Some(BuildAction::Location { outer, cancel, point })
            }
            EEUnitActionID::kActionWaitForBuildSiteToClear => {
                BuildSchedule::WaitForSite.apply(tick.worker, records);
                Some(BuildAction::Wait)
            }
            EEUnitActionID::kActionRepairBuilding => {
                let b = records.build(tick.goal);
                let target = b.target.object();
                let complex = records.fields(target).complex;
                Some(BuildAction::Begin { target, complex, node: b.node, effect: b.technology })
            }
            _ => None,
        }
    }
}

/// Only callbacks run outside the build step. Recheck the site after animation
/// and compute the production time from the post-deposit records.
pub fn step(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &mut crate::World) {
    let mut next = BuildStep::Command(WorkTick { goal, worker: unit });
    while let Some(action) = host.prepare_step(next, sim_world) {
        match action {
            BuildAction::Gate { complex, part } => {
                replace_unit(goal, Some(complex), part, host, sim_world);
            }
            BuildAction::Resources => host.build_event(goal, sim_world),
            BuildAction::Wait => {
                host.set_animation(unit, 7, sim_world);
                next = BuildStep::ClearSite(goal);
                continue;
            }
            BuildAction::Clear(target) => host.clear_site(target, sim_world),
            BuildAction::Begin { target, complex, node, effect } => {
                host.play_effect(unit, effect, sim_world);
                host.face_target(unit, target, sim_world);
                host.set_animation(unit, 1, sim_world);
                next = BuildStep::Animated { worker: unit, target, complex, node };
                continue;
            }
            BuildAction::Deposit { complex, schedule } => {
                host.deposit(unit, Some(complex), sim_world);
                host.schedule(unit, schedule, sim_world);
            }
            BuildAction::Location { outer, cancel, point } => {
                if let Some((node, outer)) = cancel.zip(outer) {
                    host.remove_foundation(outer, sim_world);
                    let node = node.expect("a live tech node");
                    next = BuildStep::Refund(FoundationRefund { outer, worker: unit, node, point, credit: None });
                    continue;
                }
                host.location_goal(unit, point, sim_world);
            }
            BuildAction::Price(price) => {
                next = price.finish(sim_world);
                continue;
            }
            BuildAction::Gather(resource) => {
                host.assign_gather(unit, Some(resource), None, sim_world);
                host.start_action(unit, EEUnitActionID::kActionMoveToResource, sim_world);
            }
            BuildAction::Tend { target, deposit } => {
                if deposit {
                    host.deposit(unit, target, sim_world);
                }
                host.tend_next_farm(unit, target, sim_world);
            }
            BuildAction::Wall => {
                let site = host.nearest_site(unit, sim_world);
                if site.is_some() {
                    let player = host.build_unit(site, sim_world).player;
                    let copy = host.new_goal(EEUnitGoalKind::kGoalBuildRepair, false, sim_world);
                    create(copy, player, site, host, sim_world);
                    host.set_goal(unit, copy, 0, 0, sim_world);
                    host.start_action(unit, EEUnitActionID::kActionMoveToRepairSite, sim_world);
                }
            }
            BuildAction::Drop(target) => {
                host.deposit(unit, Some(target), sim_world);
                if host.goal_arg(goal, sim_world) {
                    host.gather_near(unit, target, sim_world);
                }
            }
            BuildAction::Help(target) => host.help_build_nearby(unit, target, sim_world),
        }
        break;
    }
}
