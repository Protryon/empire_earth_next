//! The command that a unit follows now, and the next one.

use super::*;

/// Starting an action skips the dying-command check for land buildings.
#[derive(Clone, Copy)]
pub(in crate::units) enum CurrentCommand {
    ForAction,
    ForMovement,
}

impl RecordQuery for CurrentCommand {
    type Value = EEUnitActionID;
    fn resolve(self, w: &crate::World, unit: Option<UnitHandle>) -> EEUnitActionID {
        let Some((u, class)) = super::super::rec::unit_and_class_in(w, unit) else {
            return EEUnitActionID::kActionInvalid;
        };
        if u.complex.command.is_none()
            || (matches!(self, Self::ForAction)
                && class.is_some_and(|c| super::super::cls_dispatch::is_land_building(c.fields.category)))
        {
            return EEUnitActionID::kActionInvalid;
        }
        crate::world::UnitView::from_world_handle(w, unit).map_or(EEUnitActionID::kActionInvalid, |u| u.command_type())
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> EEUnitActionID {
        use super::super::cu_records::Trace;
        if Query::HasCommand.recorded(None, &mut read) == 0
            || (matches!(self, Self::ForAction) && read(Trace::IsLandBuilding, 0, 0) != 0)
        {
            return EEUnitActionID::kActionInvalid;
        }
        EEUnitActionID::from_id(read(Trace::CommandType, 0, 0) as u32).expect("a recorded action")
    }
}

pub(super) fn accepts_action(current: EEUnitActionID, wanted: EEUnitActionID) -> bool {
    !(EEUnitActionID::kActionDying..=EEUnitActionID::kActionKill).contains(&current)
        || (EEUnitActionID::kActionDying..=EEUnitActionID::kActionKill).contains(&wanted)
}

#[derive(Clone, Copy)]
pub(super) enum ActionRecipient {
    Part(Option<UnitHandle>),
    Saved(u32),
    Order { id: u32, linked: bool },
    Actor(Option<UnitHandle>),
}

impl super::super::unit_queries::UnitAddress for ActionRecipient {
    fn handle(self, world: &crate::World) -> Option<UnitHandle> {
        match self {
            Self::Saved(id) => super::super::unit_queries::SavedComplex(id).handle(world),
            Self::Order { id, .. } => super::super::ffi::UnitLookup::Live.resolve_in(world, id),
            Self::Part(part) => super::super::rec::complex_of(world, part),
            Self::Actor(unit) => unit,
        }
    }
}

impl ActionRecipient {
    pub(super) fn change(self, world: &crate::World) -> Option<super::super::uck_kinds::ActionChange> {
        use super::super::unit_queries::UnitAddress;
        let handle = self.handle(world);
        match self {
            Self::Order { .. } if handle.is_none() => None,
            Self::Order { linked: true, .. } => Some(super::super::uck_kinds::ActionChange::for_part(world, handle)),
            _ => Some(super::super::uck_kinds::ActionChange::for_unit(world, handle)),
        }
    }
}

pub(in crate::units) enum MovementCommand {
    Prepare,
    Location(super::super::location::EeUnitsLocationGoal),
    Displaced,
}

impl MovementCommand {
    pub(in crate::units) fn request(self, step: &mut super::super::step::UnitStep<'_>) -> EEUnitActionID {
        match self {
            Self::Prepare => EEUnitActionID::kActionPrepareToMove,
            Self::Location(destination) => destination.prepare_start(step.world, step.handle.expect("a unit handle")),
            Self::Displaced => {
                // A unit pushed out of a footprint loses the old path even
                // when its dying command prevents installation of idle.
                step.drop_path();
                EEUnitActionID::kActionIdle
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) fn prepare_to_move_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    CommandChange::Movement { unit, command: MovementCommand::Prepare }.run(owner, sim_world);
}

#[cfg(not(test))]
pub(crate) fn special_order_action(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    attack: bool,
    sim_world: &mut crate::World,
) {
    CommandChange::Special { unit, attack }.run(owner, sim_world);
}

#[cfg(not(test))]
pub(in crate::units) enum CommandChange {
    Health { unit: Option<UnitHandle>, points: i64 },
    Created { unit: Option<UnitHandle>, class: Option<UnitClassHandle> },
    Special { unit: Option<UnitHandle>, attack: bool },
    Movement { unit: Option<UnitHandle>, command: MovementCommand },
    Start { unit: Option<UnitHandle>, action: EEUnitActionID },
    Defend { unit: Option<UnitHandle>, part: Option<UnitHandle> },
    Saved { id: u32, action: EEUnitActionID },
    Order { id: u32, request: super::super::uh_body::OrderAction },
    Camouflage { unit: Option<UnitHandle>, command: super::super::cu_misc::CamouflageCommand },
}

#[cfg(not(test))]
struct CommandPass {
    health: Option<Option<UnitClassHandle>>,
    request: Option<CommandChange>,
    recipient: Option<ActionRecipient>,
    install: Option<EEUnitActionID>,
}

#[cfg(not(test))]
enum CommandPause {
    Health(crate::world::ui_posts::IconRefresh),
    Camouflage(crate::app::minimap::live::UnitDot),
}

#[cfg(not(test))]
impl CommandPass {
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        source: super::super::step::StepUnit,
    ) -> std::ops::ControlFlow<Option<super::super::uck_kinds::ActionChange>, (Option<UnitHandle>, CommandPause)> {
        use super::super::cu_misc::CamouflageCommand;
        use super::super::step::UnitStep;
        use super::super::uh_body::OrderAction;
        use std::ops::ControlFlow;
        let mut step = UnitStep::resolve(world, source);
        // Take the health phase only once. If it posts a panel
        // refresh, keep the creation request for a fresh step.
        if let Some(panel) = self.health.take().and_then(|class| step.initialize_health(class)) {
            return ControlFlow::Continue((step.handle, CommandPause::Health(panel)));
        }
        let mut actor = step.handle;
        let command = match self.request.take() {
            Some(CommandChange::Health { points, .. }) => {
                return match super::super::eu_body::set_points_in(step.world, actor, points) {
                    Some(panel) => ControlFlow::Continue((actor, CommandPause::Health(panel))),
                    None => ControlFlow::Break(None),
                }
            }
            Some(CommandChange::Order { id, request }) => {
                if actor.is_none() {
                    return ControlFlow::Break(None);
                }
                let linked = matches!(request, OrderAction::Linked(_));
                self.recipient = Some(ActionRecipient::Order { id, linked });
                let action = request.resolve(|| {
                    let stats = step.key.and_then(|key| step.world.units().get(key)).and_then(|u| u.unit.stats);
                    step.world.upgrade(stats).map_or(0., |stats| stats.fields.max_velocity)
                });
                if linked {
                    actor = super::super::rec::complex_of(step.world, actor);
                }
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action))
            }
            Some(CommandChange::Special { unit, attack }) => {
                use crate::unit_ids::EEUnitActionID;
                // Setting the goal can re-enter the sim. Only mark the attack
                // once the new queue has been installed, before starting it.
                self.recipient = Some(ActionRecipient::Actor(unit));
                let action = if attack {
                    if let Some(u) = super::super::rec::unit_mut_in(step.world, unit) {
                        u.complex.is_special_attack = true;
                    }
                    EEUnitActionID::kActionAttackEnemyUnit
                } else {
                    EEUnitActionID::kActionSpecialLocation
                };
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action))
            }
            Some(CommandChange::Movement { unit, command }) => {
                // Location goals notify only when the class still exists.
                // Their host does that after the minimap callback.
                if !matches!(command, MovementCommand::Location(_)) {
                    self.recipient = Some(ActionRecipient::Actor(unit));
                }
                let action = command.request(&mut step);
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action))
            }
            Some(CommandChange::Saved { id, action }) => {
                self.recipient = Some(ActionRecipient::Saved(id));
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action))
            }
            Some(CommandChange::Created { class, .. }) => {
                // Resolve the unit after the health notification. Loadout
                // applies even when a dying unit refuses the idle action.
                step.initialize_loadout(class);
                self.install = Some(EEUnitActionID::kActionIdle);
                Some(CamouflageCommand::Requested(EEUnitActionID::kActionIdle))
            }
            Some(CommandChange::Defend { part, .. }) => {
                // The selected defender starts the command, but after
                // camouflage the hit part may point at a different unit.
                self.recipient = Some(ActionRecipient::Part(part));
                let action = crate::unit_ids::EEUnitActionID::kActionUnderAttack;
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action))
            }
            Some(CommandChange::Start { action, .. }) => {
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action))
            }
            Some(CommandChange::Camouflage { command, .. }) => Some(command),
            None => None,
        };
        let mut step = UnitStep::for_tick(step.world, actor);
        if let Some(command) = command {
            if let Some(action) = self.install {
                let current = CurrentCommand::ForAction.resolve(step.world, actor);
                if !accepts_action(current, action) {
                    // Dying actors refuse the command but an order still notifies them.
                    return ControlFlow::Break(match self.recipient {
                        Some(ActionRecipient::Part(part)) => {
                            Some(super::super::uck_kinds::ActionChange::for_part(step.world, part))
                        }
                        Some(_) => Some(super::super::uck_kinds::ActionChange::for_unit(step.world, actor)),
                        None => None,
                    });
                }
            }
            if let Some(dot) = step.adjust_camouflage(command) {
                return ControlFlow::Continue((actor, CommandPause::Camouflage(dot)));
            }
        } else {
            // The minimap notification ran first. The original actor
            // still gets the command even if the live ID changed.
            step.clear_camouflage();
        }
        if let Some(action) = self.install {
            step.install_command(action);
        }
        ControlFlow::Break(self.recipient.and_then(|r| r.change(step.world)))
    }
}

#[cfg(not(test))]
impl CommandChange {
    pub(in crate::units) fn run(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        use super::super::step::StepUnit;
        use std::ops::ControlFlow;
        let health = match self {
            Self::Created { class, .. } => Some(class),
            _ => None,
        };
        let mut source = match self {
            Self::Order { id, .. } => StepUnit::Live(id),
            Self::Saved { id, .. } => StepUnit::SavedComplex(id),
            Self::Created { unit, .. }
            | Self::Health { unit, .. }
            | Self::Special { unit, .. }
            | Self::Movement { unit, .. }
            | Self::Defend { unit, .. }
            | Self::Start { unit, .. }
            | Self::Camouflage { unit, .. } => StepUnit::Handle(unit),
        };
        let mut pass = CommandPass { health, request: Some(self), recipient: None, install: None };
        loop {
            let result = owner.update_in(sim_world, |world| pass.advance(world, source));
            match result {
                ControlFlow::Continue((actor, pause)) => {
                    match pause {
                        CommandPause::Health(panel) => {
                            panel.deliver(sim_world);
                            if pass.request.is_none() {
                                return;
                            }
                        }
                        CommandPause::Camouflage(dot) => {
                            dot.apply(crate::app::minimap::live::Movement::Show, sim_world)
                        }
                    }
                    source = StepUnit::Handle(actor);
                }
                ControlFlow::Break(change) => {
                    if let Some(change) = change {
                        change.deliver(owner, sim_world);
                    }
                    return;
                }
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) fn start_saved_action(
    owner: &dyn crate::world::game_hooks::GameWorld,
    id: u32,
    action: EEUnitActionID,
    sim_world: &mut crate::World,
) {
    CommandChange::Saved { id, action }.run(owner, sim_world);
}

/// `StartAction(action)`: a dying unit (not a land building) refuses any non-dying action; else the camouflage
/// and the class's action.
pub fn start_action<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    action: EEUnitActionID,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    {
        let current = h.read_record(unit, CurrentCommand::ForAction, sim_world);
        if !accepts_action(current, action) {
            return;
        }
        h.update_camouflage(unit, action, sim_world);
        let command = h.resolve_action(unit, action, sim_world);
        h.edit_unit(unit, crate::units::uc_body::UnitEdit::Command(command), sim_world);
    }
    #[cfg(not(test))]
    CommandChange::Start { unit, action }.run(h.world_owner(), sim_world);
}

/// Tells the mods that the unit is about to take an action, with the one it has (0 for none).
#[cfg(not(test))]
pub(in crate::units) fn announce_action(
    world: &mut crate::World,
    unit: impl crate::ids::UnitHandleKey,
    action: EEUnitActionID,
) {
    if world.hears(SimEvent::UnitActionChanging) {
        let command = world.units().get_by_handle(unit).and_then(|u| u.complex.command);
        let now = super::super::script::action_kind_in(&world.scripts, command);
        let actions = [now.unwrap_or_default(), action].map(|action| ScriptValue::Whole(action as i64));
        world.announce_unit(SimEvent::UnitActionChanging, unit, &actions);
    }
}

impl super::super::step::UnitStep<'_> {
    pub(super) fn install_command(&mut self, action: EEUnitActionID) {
        let Some(id) = self.key else { return };
        let command = self
            .world
            .units()
            .get(id)
            .and_then(|u| self.world.class(u.unit.unit_class?))
            .and_then(|class| super::super::script::class_action(self.world, class, action));
        #[cfg(not(test))]
        announce_action(self.world, self.handle, action);
        if let Some(u) = self.world.units_mut().get_mut(id) {
            u.complex.command = command;
        }
        self.world.announce_unit(SimEvent::UnitActionChanged, self.handle, &[ScriptValue::Whole(action as i64)]);
    }

    pub(super) fn switch_part(&mut self, part: i64, paused: bool) -> Option<bool> {
        let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else { return Some(false) };
        let cx = &mut unit.complex;
        if matches!(part, 2 | 0xd) && i64::from(cx.animation) == part {
            return None;
        }
        cx.animation = part as u32;
        if cx.is_foundation {
            cx.animation_time = 0;
            cx.is_animation_paused = paused;
        }
        Some(cx.is_foundation)
    }

    pub(super) fn advance_animation(&mut self, frame: i32) -> bool {
        let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else { return false };
        unit.complex.next_frame = frame;
        unit.complex.sound.is_some()
    }
}
