//! The goal's host for casts.

use super::*;
use crate::units::player_stats::Statistic;

pub(super) struct PendingCast {
    pub(super) class: CalamityId,
    pub(super) caster: u32,
    pub(super) payer: Option<UnitHandle>,
    pub(super) target: CastAim,
}

pub(super) enum CastAim {
    Unit(Option<UnitHandle>),
    Location(i32, i32),
    Global,
}

impl PendingCast {
    /// Resolve only the requested target. Location and global casts can
    /// carry a stale handle, and the paying unit need not be the caster.
    pub(super) fn resolve(self, world: &crate::World) -> crate::tech::calamity_record::CastOrder {
        use crate::tech::calamity_record::{CastOrder, CastTarget};
        let player = crate::world::UnitView::from_world_handle(world, self.payer)
            .and_then(|u| u.player_in(world))
            .map_or(0, |p| p.id());
        let target = match self.target {
            CastAim::Unit(handle) => {
                CastTarget::Unit(crate::world::UnitView::from_world_handle(world, handle).expect("a unit handle").id())
            }
            CastAim::Location(x, y) => CastTarget::Location(x, y),
            CastAim::Global => CastTarget::Global,
        };
        CastOrder { class: self.class, caster: self.caster, player, target }
    }
}

impl CastAim {
    pub(super) fn from_goal(kind: TargetKind, handle: Option<UnitHandle>, tile: (i32, i32)) -> Self {
        match kind {
            TargetKind::Unit => Self::Unit(handle),
            TargetKind::Location => Self::Location(tile.0, tile.1),
            TargetKind::Global => Self::Global,
        }
    }
}

/// Capture class and original owner together before replacement can transfer ownership.
pub(in crate::units) fn replacement_for(
    world: &crate::World,
    unit: UnitHandle,
    class: ClassId,
) -> Option<super::super::uu_body::Replacement> {
    let class = world.class(class)?.as_handle();
    let player = world
        .units()
        .get_by_handle(unit)
        .and_then(|u| u.rts.player)
        .and_then(|id| world.player_by_handle(world.player_key(id)))
        .map_or(crate::ids::PlayerId::GAIA, crate::world::Player::player_id);
    Some(super::super::uu_body::Replacement {
        unit: Some(unit),
        class: Some(class),
        player: super::super::uu_body::SpawnOwner::Player(player),
    })
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::units) enum StorageAction {
    Clear(crate::ids::GroupId),
    Search(Option<UnitClassHandle>, bool),
}

/// Which class and order to use at entry to FindStorage. A dispatched
/// class is authoritative. The two goal paths instead resolve the worker
/// under the same borrow as the search.
#[derive(Clone, Copy)]
pub(in crate::units) enum StorageRequest {
    Dispatched { class: Option<UnitClassHandle>, any: bool },
    Worker { any: bool },
    Released { command: EEUnitActionID },
    Cleared,
}

impl StorageRequest {
    pub(in crate::units) fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> StorageAction {
        let view = |unit: Option<UnitHandle>| {
            unit.and_then(|unit| crate::world::UnitView::from_world_handle(world, unit)).expect("a unit handle")
        };
        match self {
            Self::Dispatched { class, any } => StorageAction::Search(class, any),
            Self::Worker { any } => StorageAction::Search(super::super::rec::unit_class_handle_in(world, unit), any),
            Self::Released { command } => {
                let u = view(unit);
                StorageAction::after_release(world, &u, command)
            }
            Self::Cleared => {
                let u = view(unit);
                let (class, renew) = StorageAction::search(world, &u);
                StorageAction::Search(class, renew)
            }
        }
    }
}

impl StorageAction {
    fn after_release(world: &crate::World, u: &crate::world::UnitView, command: EEUnitActionID) -> Self {
        if matches!(command, EEUnitActionID::kActionFindStorage | EEUnitActionID::kActionFindNewStorage)
            && !player_human_in(world, u)
        {
            if let Some(cp) = u.player_in(world).and_then(|p| world.player_by_handle(p.computer_player_key())) {
                if let Some(group) =
                    cp.objects.active_group.filter(|&id| world.groups().get(id).is_some_and(|g| !g.units.is_empty()))
                {
                    return Self::Clear(group);
                }
            }
        }
        let (class, renew) = Self::search(world, u);
        Self::Search(class, renew)
    }

    fn search(world: &crate::World, u: &crate::world::UnitView) -> (Option<UnitClassHandle>, bool) {
        (u.class_in(world).map(|c| c.handle()), u.command_type() == EEUnitActionID::kActionFindNewStorage)
    }
}

impl CastClass {
    pub(in crate::units) fn read_in(world: &crate::World, unit: UnitHandle, technology: TechnologyId) -> Option<Self> {
        let caster = super::super::tech_cases::Caster::read_in(world, unit, technology)?;
        let class = caster.class?;
        class.handle?;
        Some(Self {
            id: caster.calamity?,
            target: class.kind.map(crate::tech::calamity_class::target_kind),
            cost: class.cost,
            range: class.range,
            volcano_unit: class.unit_class.filter(|_| class.kind == Some(Calamity::kCalamityVolcano)),
        })
    }
}

impl super::super::step::UnitStep<'_> {
    pub(super) fn cast_after_animation(
        mut self,
        order: super::super::calamity::Cast,
    ) -> Option<crate::tech::calamity_record::CastAdmission> {
        UnitEdit::PhysicsAction(6).apply_in(self.world, self.handle);
        self.drop_path();
        let class = CastClass::read_in(self.world, self.handle?, order.technology())?;
        let source = order.source.object();
        let admission = class.target.map(|target| {
            let cast = PendingCast {
                class: class.id,
                caster: self.world.units().get_by_handle(source).map_or(0, |u| u.rts.unit_id),
                payer: self.handle,
                target: CastAim::from_goal(target, order.target.object(), (order.x, order.y)),
            }
            .resolve(self.world);
            cast.issue(self.world)
        });
        // Count the attempt even on rejection. Charge only admitted casts,
        // before any conscription can change the caster or its owner.
        super::super::player_stats::series(super::super::player_units::Roster::OwnerOf(source), Statistic::Calamities)
            .raise_in(self.world, 1);
        if matches!(&admission, Some(cast) if cast.accepted()) {
            if let Some(unit) = self.goal_unit() {
                unit.complex.power = unit.complex.power.wrapping_sub(class.cost);
            }
        }
        admission
    }
}

/// Select the command and enter its physics state before animation can
/// change the caster, the goal, or the terrain under the target.
pub(super) struct BeginCastStep {
    pub(super) unit: UnitHandle,
    pub(super) goal: GoalId,
}

impl goal_obj::GoalMutation for BeginCastStep {
    type Pending = Option<super::super::calamity::CastStep>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use super::super::calamity::{Cast, CastStep};
        let Self { unit, goal } = self;
        let cast = Cast::from_record(&goal_obj::GoalRecord::in_world(world, goal));
        let command = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").command_type();
        let step = cast.next_step(command, |technology| CastClass::read_in(world, unit, technology))?;
        if matches!(step, CastStep::Cast(_) | CastStep::Face) {
            UnitEdit::PhysicsAction(1).apply_in(world, unit);
        }
        Some(step)
    }
}

impl CalamityHost for OpHost<'_> {
    fn next_step(
        &mut self,
        goal: GoalId,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> Option<super::super::calamity::CastStep> {
        use goal_obj::GoalMutation;
        BeginCastStep { unit, goal }.commit_for(self.owner, sim_world)
    }
    fn place_volcano(&mut self, unit_class: ClassId, unit: UnitHandle, x: i32, y: i32, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            let site =
                super::super::uu_world::ClearanceSite::Volcano { caster: Some(unit), class: unit_class, at: [x, y] };
            super::super::uu_ffi::step_aside_in(self.owner, site, sim_world);
        }
        #[cfg(test)]
        {
            let _ = (unit_class, unit, x, y);
        }
    }
    fn after_animation(
        &mut self,
        unit: UnitHandle,
        order: Option<super::super::calamity::Cast>,
        sim_world: &mut crate::World,
    ) {
        GoalPhase::Cast(order).run(self.owner, unit, sim_world);
    }
    fn evaluate_cast(
        &mut self,
        goal: GoalId,
        unit: UnitHandle,
        trigger: super::super::calamity::CastTrigger,
        sim_world: &crate::World,
    ) -> bool {
        // Fallback for actions dispatched without a prepared unit and event.
        goal_obj::read_goal(
            self.owner,
            goal,
            |record| super::super::calamity::CastCondition::read(record, unit, trigger),
            sim_world,
        )
        .finish()
    }
    fn unit_height(&mut self, unit: UnitHandle, sim_world: &crate::World) -> f32 {
        read_unit_for(self.owner, unit, |_, u| u.height(), sim_world)
    }
    fn complex_unit(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitHandle> {
        read_unit_for(self.owner, unit, |world, u| u.complex_key_in(world), sim_world)
    }
}
