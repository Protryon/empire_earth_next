//! Whether the site may still be built on.

use super::*;

/// Resolve the build record and its related site/worker fields together.
/// Publish a preview before asking the player's economy about affordability.
pub struct SiteCheck {
    pub(super) goal: GoalId,
    pub(super) worker: UnitHandle,
    condition: SiteCondition,
}

enum SiteCondition {
    InRange,
    GateOpen,
    Clear,
    Valid,
    Destroyed,
    NotPaid,
    IsBuild,
    RepairCost,
    Visible,
}

pub(super) enum SiteAnswer {
    Clear(UnitHandle),
    Ready(bool),
    Repair { outer: Option<UnitHandle>, amount: i32 },
}

/// Orders issued to obstructing units can change goals. Release the World
/// before dispatching them, retaining the result of the original check.
pub(crate) enum SiteResult {
    Ready(bool),
    Clear(UnitHandle),
}

impl SiteResult {
    pub(super) fn finish(self, host: &mut (impl BuildHost + ?Sized), sim_world: &mut crate::World) -> bool {
        match self {
            Self::Ready(value) => value,
            Self::Clear(target) => {
                host.clear_site(target, sim_world);
                false
            }
        }
    }
}

impl super::super::goal_obj::GoalMutation for SiteCheck {
    type Pending = SiteResult;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let mut b = state_in(world, self.goal);
        let answer = self.test(&mut b, world);
        if matches!(answer, SiteAnswer::Repair { .. }) {
            GoalUpdate::Build(b).apply_in(world.goals_mut(), self.goal);
        }
        answer.resolve(self.worker, world)
    }
}

impl SiteAnswer {
    pub(super) fn resolve(self, worker: UnitHandle, records: &mut impl Construction) -> SiteResult {
        match self {
            Self::Ready(value) => SiteResult::Ready(value),
            Self::Clear(target) => SiteResult::Clear(target),
            Self::Repair { outer, amount } => SiteResult::Ready(!records.can_afford_repair((outer, worker), amount)),
        }
    }
}

impl SiteCheck {
    pub(super) fn test(&self, b: &mut Build, records: &mut impl Construction) -> SiteAnswer {
        let t = b.target.object();
        let unit = self.worker;
        SiteAnswer::Ready(match self.condition {
            SiteCondition::InRange => at_build_site(b, unit, records),
            SiteCondition::GateOpen => {
                let u = records.fields(t);
                u.category == EEUnitCategory::kUnitCategoryGate
                    && !u.complex.is_some_and(|gate| records.gate_side_part(gate))
                    && records.fields(u.complex).command != EEUnitActionID::kActionClosed
            }
            SiteCondition::Clear => {
                let clear = records.footprint_clear(b);
                if let Some(site) = t.filter(|_| !clear) {
                    if !records.fields(t).has_role(Role::Farm) {
                        return SiteAnswer::Clear(site);
                    }
                }
                clear
            }
            SiteCondition::Valid => records.site_free(b),
            SiteCondition::Destroyed => t.is_none() || records.fields(t).hit_points == 0,
            SiteCondition::NotPaid => {
                if t.is_none() {
                    return SiteAnswer::Ready(false);
                }
                let site = records.fields(t);
                let outer = site.first.or(t);
                !site.paid_for && !records.can_produce(t, outer)
            }
            SiteCondition::IsBuild => {
                !b.repair
                    || matches!(records.fields(t).unit_type, known::unit::B_GRANARY_IMPROVED | known::unit::B_GRANARY)
            }
            SiteCondition::RepairCost => {
                if !b.repair {
                    return SiteAnswer::Ready(false);
                }
                let outer = records.fields(t).first.or(t);
                let amount = BuildAmount { worker: unit, preview: true }.compute(b, records);
                return SiteAnswer::Repair { outer, amount };
            }
            SiteCondition::Visible => {
                if t.is_none() {
                    return SiteAnswer::Ready(false);
                }
                let w = records.fields(Some(unit));
                let scale = records.fields(t).tile_size;
                let mut range = w.line_of_sight * w.line_of_sight;
                range += scale as f32;
                let p = Ge3DPoint { x: w.location[0], y: w.location[1], z: w.location[2] };
                let c = Ge3DPoint { x: b.center[0], y: b.center[1], z: b.center[2] };
                p.distance_to_squared(c) <= range
            }
        })
    }
}

/// The triggers that ask about the building site. The others are the base goal's.
pub(in crate::units) fn is_site_trigger(event: EEUnitTriggerID) -> bool {
    matches!(
        event,
        EEUnitTriggerID::kTriggerBuildingRepaired
            | EEUnitTriggerID::kTriggerRepairSiteInRange
            | EEUnitTriggerID::kTriggerRepairIsSpecialUnit
            | EEUnitTriggerID::kTriggerBuildSiteClear
            | EEUnitTriggerID::kTriggerBuildSiteValid
            | EEUnitTriggerID::kTriggerBuildingDestroyed
            | EEUnitTriggerID::kTriggerBuildingNotPaidFor
            | EEUnitTriggerID::kTriggerGoalIsBuild
            | EEUnitTriggerID::kTriggerCannotAffordRepair
            | EEUnitTriggerID::kTriggerBuildSiteVisible
    )
}

/// `EvaluateCondition`: the build/repair triggers; others the base goal's.
pub fn evaluate(
    goal: GoalId,
    unit: UnitHandle,
    event: EEUnitTriggerID,
    host: &mut dyn BuildHost,
    sim_world: &mut crate::World,
) -> bool {
    let condition = match event {
        EEUnitTriggerID::kTriggerBuildingRepaired => return finish_building(goal, unit, host, sim_world),
        EEUnitTriggerID::kTriggerRepairSiteInRange => SiteCondition::InRange,
        EEUnitTriggerID::kTriggerRepairIsSpecialUnit => SiteCondition::GateOpen,
        EEUnitTriggerID::kTriggerBuildSiteClear => SiteCondition::Clear,
        EEUnitTriggerID::kTriggerBuildSiteValid => SiteCondition::Valid,
        EEUnitTriggerID::kTriggerBuildingDestroyed => SiteCondition::Destroyed,
        EEUnitTriggerID::kTriggerBuildingNotPaidFor => SiteCondition::NotPaid,
        EEUnitTriggerID::kTriggerGoalIsBuild => SiteCondition::IsBuild,
        EEUnitTriggerID::kTriggerCannotAffordRepair => SiteCondition::RepairCost,
        EEUnitTriggerID::kTriggerBuildSiteVisible => SiteCondition::Visible,
        _ => return base_condition(event),
    };
    host.check_site(SiteCheck { goal, worker: unit, condition }, sim_world)
}
