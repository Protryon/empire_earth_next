//! The work on the site.

use super::*;

pub enum WorkPhase {
    Begin(WorkTick),
    Finish(WorkReceipt),
    Foundation(WorkReceipt, Foundation),
    Schedule { worker: UnitHandle, schedule: BuildSchedule },
}

pub struct WorkReceipt {
    pub(super) worker: UnitHandle,
    pub(super) outer: Option<UnitHandle>,
    pub(super) node: Option<TechNodeId>,
    pub(super) repair: Option<(i32, i32)>,
}

pub enum Foundation {
    Start(UnitHandle),
    #[cfg(not(test))]
    Next(UnitHandle),
    #[cfg(not(test))]
    AfterWonder,
    #[cfg(not(test))]
    AfterSelection(UnitHandle),
}

pub struct WorkPause {
    pub(super) receipt: WorkReceipt,
    pub(super) effect: WorkEffect,
}

pub(super) enum WorkEffect {
    Selection(IconRefresh, Option<Foundation>),
    #[cfg(not(test))]
    Foundation(super::super::goal_view::FoundationEffect),
    #[cfg(test)]
    Foundation(UnitHandle),
}

impl WorkPause {
    pub(super) fn resume(self, host: &mut dyn BuildHost, sim_world: &mut crate::World) -> WorkPhase {
        let receipt = self.receipt;
        let next = match self.effect {
            WorkEffect::Selection(ui, next) => {
                ui.deliver(sim_world);
                next
            }
            #[cfg(not(test))]
            WorkEffect::Foundation(effect) => effect.run(host.world_owner(), receipt.outer, sim_world),
            #[cfg(test)]
            WorkEffect::Foundation(target) => {
                host.foundation_started((receipt.outer, target), receipt.node);
                None
            }
        };
        match next {
            Some(part) => WorkPhase::Foundation(receipt, part),
            None => WorkPhase::Finish(receipt),
        }
    }
}

impl WorkReceipt {
    pub(super) fn finish(self, records: &mut impl Construction) {
        // A foundation callback can change the payer and the remaining work.
        if let Some((amount, max)) = self.repair {
            let player = records.fields(self.outer).player;
            records.pay(player, self.node, amount as f32 / max as f32);
        }
        BuildSchedule::Tick { outer: self.outer, paid_work: Some(self.node) }.apply(self.worker, records);
    }
}

impl super::super::goal_obj::GoalMutation for WorkPhase {
    type Pending = Option<WorkPause>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        self.advance(world)
    }
}

impl WorkPhase {
    pub(super) fn advance(self, records: &mut impl Construction) -> Option<WorkPause> {
        let tick = match self {
            Self::Begin(tick) => tick,
            Self::Foundation(receipt, part) => {
                let effect = records.prepare_part(part, &receipt);
                return Some(WorkPause { receipt, effect });
            }
            Self::Finish(receipt) => {
                receipt.finish(records);
                return None;
            }
            Self::Schedule { worker, schedule } => {
                schedule.apply(worker, records);
                return None;
            }
        };
        let worker = tick.worker;
        let PreparedWork { target, outer, max, work } = records.begin_work(tick)?;
        let approved = work.filter(|credit| {
            if let Some(player) = credit.payer {
                records.pay(Some(player), credit.node, 1.0);
            }
            !credit.repair || records.can_afford_repair((outer, worker), credit.amount)
        });
        let Some(WorkCredit { amount, node, repair, .. }) = approved else {
            BuildSchedule::Tick { outer, paid_work: None }.apply(worker, records);
            return None;
        };
        let building = records.fields(outer);
        let points = building.hit_points.wrapping_add(amount).min(max);
        let notice = outer.and_then(|outer| records.set_hit_points(outer, points));
        let foundation = (building.foundation && points > 1).then_some(Foundation::Start(target));
        let receipt = WorkReceipt { worker, outer, node, repair: repair.then_some((amount, max)) };
        if let Some(ui) = notice {
            return Some(WorkPause { receipt, effect: WorkEffect::Selection(ui, foundation) });
        }
        if let Some(part) = foundation {
            let effect = records.prepare_part(part, &receipt);
            return Some(WorkPause { receipt, effect });
        }
        receipt.finish(records);
        None
    }
}

/// Commit the work and both timers together unless a notification or a
/// foundation transition must run before repair payment and scheduling.
pub fn work(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &mut crate::World) {
    let mut phase = WorkPhase::Begin(WorkTick { goal, worker: unit });
    while let Some(pause) = host.advance_work(phase, sim_world) {
        phase = pause.resume(host, sim_world);
    }
}

/// `Abandon`: the computer player's build manager told of its unbuilt building.
pub(super) fn abandon(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &crate::World) {
    let t = state(host, goal, sim_world).target.object();
    if !host.build_unit(Some(unit), sim_world).computer || t.is_none() {
        return;
    }
    let complex = host.build_unit(t, sim_world).complex;
    if !host.build_unit(complex, sim_world).built {
        host.abandon_building(unit, complex);
    }
}

/// `Start`: to the site, or to the next job without a building.
pub(super) fn start(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &mut crate::World) {
    let action = if state(host, goal, sim_world).target == Held::None {
        EEUnitActionID::kActionTaskSmartCitizen
    } else {
        EEUnitActionID::kActionMoveToRepairSite
    };
    host.start_action(unit, action, sim_world);
}
