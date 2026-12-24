//! A selected member can die or be replaced while its command runs.
//! Keep the index, never a borrow of the group, across that boundary.
use super::*;
use crate::ids::{GroupId, PlayerHandle, UnitHandle};
use crate::message_ids::GameMessageKind as Kind;

/// Copy wire values only. Resolve actor, group and units together under
/// the admitting borrow, even when a slot changes between commands.
pub(super) enum Input {
    Scramble { aircraft: u32, x: i32, y: i32 },
    Return { base: u32, keep: bool },
    Selection(SelectedInput),
    Jit,
    Disband,
    Fanatic,
    Halt,
    Destruct,
}

impl Input {
    fn decode(record: &Record<'_>) -> Option<Self> {
        Some(match record.message_type {
            Kind::ScrambleAircraft => Self::Scramble { aircraft: record.u32(3), x: record.i32(1), y: record.i32(2) },
            Kind::ReturnToBase => Self::Return { base: record.u32(1), keep: record.bool(2) },
            Kind::JitManufacturing => Self::Jit,
            Kind::Disband => Self::Disband,
            Kind::GoFanatic => Self::Fanatic,
            Kind::HaltSelectedGroup => Self::Halt,
            Kind::SelfDestruct => Self::Destruct,
            _ => Self::Selection(SelectedInput::decode(record)?),
        })
    }
}

enum Walk {
    Jit { changed: bool },
    Disband,
    Fanatic,
    Halt,
    Return { base: UnitHandle, keep: bool, last: Option<UnitHandle>, index: u32 },
    Destruct,
    Selection(SelectedOrders),
    Single,
}

#[cfg(not(test))]
enum Pending {
    Replacement(unit_commands::Replaced),
    Tint(UnitHandle),
}

pub(super) struct Orders {
    no_room: bool,
    #[cfg(not(test))]
    pending: Option<Pending>,
    group: Option<GroupId>,
    player: Option<PlayerHandle>,
    members: std::ops::Range<u32>,
    walk: Walk,
}

struct Step {
    unit: Option<UnitHandle>,
    command: Option<UnitCommand>,
    trace: Option<[i64; 5]>,
    refund: Option<DeleteRefund>,
    repeats: u8,
}

impl Step {
    fn one(unit: Option<UnitHandle>, command: UnitCommand) -> Self {
        Self { unit, command: Some(command), trace: None, refund: None, repeats: 1 }
    }

    fn disband(v: &mut dyn Simulation, player: Option<PlayerHandle>, unit: Option<UnitHandle>) -> Self {
        let hp = i64::from(v.hp(unit));
        let (max, source) =
            if hp > 0 { (i64::from(v.max_hp(unit)), v.disband_source(player, unit)) } else { (1, None) };
        let can = source.is_some();
        let refund = crate::netmsg::execute::disband_refund(hp, max, can);
        let trace =
            [hp, max, i64::from(can), i64::from(refund.is_some()), i64::from(refund.unwrap_or_default().to_bits())];
        let command = source.zip(refund).map(|(source, fraction)| UnitCommand::Disband { player, source, fraction });
        Self { unit, command, trace: Some(trace), refund: None, repeats: 1 }
    }
}

enum Action {
    #[cfg(not(test))]
    Fanatic {
        unit: Option<UnitHandle>,
        notice: Option<crate::world::ui_posts::IconRefresh>,
    },
    Run(Step),
    Research(Step),
    NoRoom,
}

impl Orders {
    fn start(
        v: &mut dyn Simulation,
        input: Input,
        (player, group): (Option<PlayerHandle>, Option<GroupId>),
        map: PlacementMap,
    ) -> Option<(Self, Option<Action>)> {
        let mut orders = Self {
            group,
            player,
            members: 0..0,
            walk: Walk::Single,
            no_room: false,
            #[cfg(not(test))]
            pending: None,
        };
        orders.walk = match input {
            Input::Scramble { aircraft, x, y } => {
                if !super::is_near_tile([x, y].map(i64::from)) {
                    return None;
                }
                let u = v.unit_by_id(aircraft);
                u?;
                let aircraft = v.complex(u);
                if aircraft.is_none() || !v.is_airplane(aircraft) {
                    return None;
                }
                let command = UnitCommand::Scramble { x: i64::from(x), y: i64::from(y) };
                return Some((orders, Some(Action::Run(Step::one(aircraft, command)))));
            }
            Input::Return { base, keep } => {
                let u = v.unit_by_id(base);
                u?;
                Walk::Return { base: v.complex(u)?, keep, last: None, index: 0 }
            }
            Input::Selection(selected) => {
                let (selection, step) = SelectedOrders::start(v, selected, (player, group), map)?;
                orders.walk = Walk::Selection(selection);
                return Some((orders, step.map(|step| Self::selected(player, step))));
            }
            _ => {
                if matches!(input, Input::Disband | Input::Destruct) && v.group_unit(group, 0).is_none() {
                    return None;
                }
                orders.members = 0..v.group_count(group);
                match input {
                    Input::Jit => Walk::Jit { changed: false },
                    Input::Disband => Walk::Disband,
                    Input::Fanatic => Walk::Fanatic,
                    Input::Halt => Walk::Halt,
                    Input::Destruct => Walk::Destruct,
                    _ => unreachable!(),
                }
            }
        };
        let action = orders.next(v);
        Some((orders, action))
    }

    fn selected(owner: Option<PlayerHandle>, action: SelectedAction) -> Action {
        match action {
            SelectedAction::Delete(unit, refund) => {
                Action::Run(Step { refund, ..Step::one(Some(unit), UnitCommand::Kill) })
            }
            SelectedAction::Replace(Replacement { unit, class, player: player_id }, packed) => {
                let command = if packed {
                    UnitCommand::Pack { class, player_id }
                } else {
                    UnitCommand::Unpack { class, player_id, owner }
                };
                Action::Run(Step::one(unit, command))
            }
            SelectedAction::NoRoom => Action::NoRoom,
            SelectedAction::Research(unit, change) => Action::Research(match change {
                Research::Toggle => Step::one(Some(unit), UnitCommand::JitToggle),
                Research::Remove { technology, count } => {
                    Step { repeats: count, ..Step::one(Some(unit), UnitCommand::RemoveResearch { technology }) }
                }
            }),
        }
    }

    fn pending(&self) -> bool {
        match &self.walk {
            Walk::Selection(orders) => orders.pending(),
            Walk::Jit { .. } | Walk::Return { .. } => true,
            _ => !self.members.is_empty(),
        }
    }

    fn next(&mut self, v: &mut dyn Simulation) -> Option<Action> {
        let group = self.group;
        match &mut self.walk {
            Walk::Single => return None,
            Walk::Selection(orders) => return Some(Self::selected(self.player, orders.next(v)?)),
            Walk::Return { base, keep, last, index } => {
                // Landing can change membership. Recount before every index.
                while *index < v.group_count(group) {
                    let unit = v.group_unit(group, *index);
                    *index += 1;
                    if unit.is_some() && v.is_airplane(unit) && v.flight_time(unit) > 0 {
                        *last = unit;
                        return Some(Action::Run(Step::one(unit, UnitCommand::HomeBase { base: *base, keep: *keep })));
                    }
                }
                return None;
            }
            _ => {}
        }
        loop {
            let index =
                if matches!(self.walk, Walk::Fanatic) { self.members.next_back()? } else { self.members.next()? };
            let unit = v.group_unit(group, index);
            let step = match self.walk {
                Walk::Jit { .. } => {
                    let target = jit_target(v, unit);
                    if target.is_none() {
                        continue;
                    }
                    Step::one(target, UnitCommand::Jit)
                }
                Walk::Disband => Step::disband(v, self.player, unit),
                Walk::Fanatic if v.in_set(unit, UNIT_SET_FANATICS) && v.hp(unit) > 0 => {
                    #[cfg(not(test))]
                    return Some(Action::Fanatic { unit, notice: None });
                    #[cfg(test)]
                    Step::one(unit, UnitCommand::GoFanatic)
                }
                Walk::Halt => Step::one(unit, UnitCommand::Halt),
                Walk::Destruct if v.hp(unit) > 0 && v.death_spawn(unit) => Step::one(unit, UnitCommand::Kill),
                _ => continue,
            };
            return Some(Action::Run(step));
        }
    }
}

/// A live command starts in its own edit. Playback has already resolved the
/// first member during admission. Both continue from the original index.
pub(super) struct Members {
    orders: Orders,
    action: Option<Action>,
}

impl Members {
    fn start(
        v: &mut dyn Simulation,
        input: Input,
        selection: (Option<PlayerHandle>, Option<GroupId>),
        map: PlacementMap,
    ) -> Option<Self> {
        let (orders, action) = Orders::start(v, input, selection, map)?;
        Some(Self { orders, action })
    }

    fn next(mut orders: Orders, view: &mut dyn Simulation) -> Self {
        let action = if orders.pending() { orders.next(view) } else { None };
        Self { orders, action }
    }

    /// EEMJITManufacturing (0x4c036f) toggles the sender only after all
    /// cancellations. Even an empty selection reaches this edit.
    fn finish_jit(&mut self, world: &mut crate::World) {
        let Walk::Jit { changed } = &mut self.orders.walk else { return };
        if let Some(player) = world.player_by_handle_mut(self.orders.player) {
            player.fields.jit_manufacturing = !player.fields.jit_manufacturing;
            *changed = true;
        }
    }

    /// Apply the health cost or refund in the edit that selected this member.
    /// Publish both the receipt and emitter before the kill callback.
    #[cfg(not(test))]
    fn admit(&mut self, world: &mut crate::World) {
        if self.action.is_none() {
            self.finish_jit(world);
            return;
        }
        if let Some(Action::Fanatic { unit, notice }) = &mut self.action {
            *notice = crate::units::cu_world::go_fanatic(world, *unit);
            return;
        }
        let Some(Action::Run(step)) = &self.action else { return };
        if let Some(trace) = &step.trace {
            crate::netmsg::decisions::capture_decision(&world.shared.recording, DecisionKind::DisbandRefund, trace);
        }
        if let Some(quote) = step.refund {
            quote.credit(world);
        }
        if let Some(UnitCommand::Disband { player, source, fraction }) = step.command {
            crate::units::player_econ::game::refund_in(world, player, source.technology, source.class, fraction);
            const DISBAND_EMITTER: u32 = 0xbc;
            let effect = world.shared.graphic_effects.id(DISBAND_EMITTER);
            world.emit_effect(crate::units::host_fwd::unit_request(step.unit, effect, true));
        }
    }

    #[cfg(not(test))]
    pub(super) fn has_action(&self) -> bool {
        self.action.is_some()
    }

    pub(super) fn deliver(
        self,
        #[cfg(not(test))] owner: &dyn crate::world::game_hooks::GameWorld,
        #[cfg(test)] host: &mut (impl MsgHost + ?Sized),
        sim_world: &mut crate::World,
    ) -> (Option<Pass>, Option<Feedback>) {
        let Self { mut orders, action } = self;
        let Some(action) = action else { return (None, Some(Feedback::Done(orders))) };
        let research = matches!(action, Action::Research(_));
        match action {
            #[cfg(not(test))]
            Action::Fanatic { unit, notice: Some(ui) } => {
                ui.deliver(sim_world);
                orders.pending = unit.map(Pending::Tint);
            }
            #[cfg(not(test))]
            Action::Fanatic { notice: None, .. } => {}
            Action::NoRoom => orders.no_room = true,
            Action::Run(step) | Action::Research(step) => {
                #[cfg(test)]
                {
                    if let Some(trace) = step.trace {
                        host.decision(DecisionKind::DisbandRefund, &trace);
                    }
                    if let Some(quote) = step.refund {
                        host.refund(quote);
                    }
                }
                if let Some(command) = step.command {
                    for _ in 0..step.repeats {
                        #[cfg(not(test))]
                        {
                            orders.pending = command.apply(owner, step.unit, sim_world).map(Pending::Replacement);
                        }
                        #[cfg(test)]
                        host.unit_command(step.unit, command);
                    }
                }
            }
        }
        #[cfg(not(test))]
        let complete = orders.pending.is_none();
        #[cfg(test)]
        let complete = true;
        // Research reports each change. It never has a final placement
        // warning, so its last change needs only this single notice.
        let notice = research.then_some(Feedback::Research(orders.player));
        if complete && !orders.pending() {
            return (None, notice.or(Some(Feedback::Done(orders))));
        }
        (Some(Pass::Next(orders)), notice)
    }
}

pub(super) enum Pass {
    #[cfg(not(test))]
    Start {
        input: Input,
        slot: u8,
        map: PlacementMap,
    },
    Next(Orders),
}

#[cfg(not(test))]
impl Pass {
    pub(super) fn decode(record: &Record<'_>, slot: u8, map: PlacementMap) -> Option<Self> {
        Some(Self::Start { input: Input::decode(record)?, slot, map })
    }

    pub(super) fn advance(self, world: &mut crate::World) -> Option<Members> {
        let mut members = match self {
            Self::Start { input, slot, map } => {
                let selection = if matches!(input, Input::Scramble { .. }) {
                    (None, None)
                } else {
                    let p = command_sender(world, slot)?;
                    (Some(p.handle()), p.objects.active_group)
                };
                Members::start(&mut View(world), input, selection, map)?
            }
            Self::Next(mut orders) => {
                match orders.pending.take() {
                    Some(Pending::Replacement(done)) => done.finish(world),
                    Some(Pending::Tint(unit)) => {
                        crate::units::uc_body::UnitEdit::Tinted(true).apply_in(world, unit);
                    }
                    None => {}
                }
                Members::next(orders, &mut View(world))
            }
        };
        members.admit(world);
        Some(members)
    }
}

pub(super) enum Feedback {
    Research(Option<PlayerHandle>),
    Done(Orders),
}

impl Feedback {
    fn deliver(self, h: &mut (impl MsgHost + ?Sized), sim_world: &mut crate::World) {
        let orders = match self {
            Self::Research(player) => return h.player_command(player, PlayerCommand::UpdateJit, sim_world),
            Self::Done(orders) => orders,
        };
        let player = orders.player;
        match orders.walk {
            Walk::Jit { changed: true } => h.player_command(player, PlayerCommand::UpdateJit, sim_world),
            Walk::Disband if player == h.current(sim_world) => h.sound(MessageSound::CashRegister),
            Walk::Destruct => {
                let unit = h.inspect(|v| v.group_unit(orders.group, 0), sim_world);
                h.player_command(player, PlayerCommand::Acknowledge { unit }, sim_world);
            }
            Walk::Return { last, .. } if last.is_some() => {
                h.player_command(player, PlayerCommand::Acknowledge { unit: last }, sim_world)
            }
            _ if orders.no_room && player == h.current(sim_world) => h.chat_text(ChatText::MayNotUnpack, true),
            _ => {}
        }
    }
}

pub(super) fn live<H: MsgHost + ?Sized>(b: &mut Body<'_, '_, H>, sim_world: &mut crate::World) -> bool {
    #[cfg(not(test))]
    {
        let Some(pass) = Pass::decode(&b.m, b.slot, PlacementMap::Published) else { return false };
        UnitPass::Members(pass).run(b.owner, |event, sim_world| event.deliver(b.h, sim_world), sim_world);
    }
    #[cfg(test)]
    {
        let Some(input) = Input::decode(&b.m) else { return false };
        let selection = if matches!(input, Input::Scramble { .. }) { (None, None) } else { b.selection(sim_world) };
        let mut next = b.h.inspect(|v| Members::start(v, input, selection, PlacementMap::Published), sim_world);
        while let Some(mut members) = next {
            if members.action.is_none() && matches!(members.orders.walk, Walk::Jit { .. }) {
                b.h.simulation_owner().update(|world| members.finish_jit(world));
            }
            let (resume, notice) = members.deliver(b.h, sim_world);
            if let Some(event) = notice {
                event.deliver(b.h, sim_world);
            }
            next = resume.map(|Pass::Next(orders)| b.h.inspect(|v| Members::next(orders, v), sim_world));
        }
    }
    true
}
