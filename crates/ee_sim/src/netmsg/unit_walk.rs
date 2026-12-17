//! A selected member can die or be replaced while its command runs.
//! Keep the index, never a borrow of the group, across that boundary.
use super::*;

pub(super) fn supported(kind: u8) -> bool {
    matches!(
        kind,
        t::JIT_MANUFACTURING
            | t::DISBAND
            | t::GO_FANATIC
            | t::HALT_SELECTED_GROUP
            | t::RETURN_TO_BASE
            | t::SCRAMBLE_AIRCRAFT
            | t::SELF_DESTRUCT
            | t::PACK_UNPACK
            | t::KILL_UNIT
            | t::REMOVE_TECHNOLOGY
    )
}

enum Walk {
    Jit { changed: bool },
    Disband,
    Fanatic,
    Halt,
    Return { base: u64, keep: bool, last: u64, index: u32 },
    Destruct,
    Selection(SelectedOrders),
    Single,
}

struct Orders {
    group: u64,
    player: u64,
    members: std::ops::Range<u32>,
    walk: Walk,
}

struct Step {
    unit: u64,
    command: Option<UnitCommand>,
    trace: Option<[i64; 5]>,
    refund: Option<DeleteRefund>,
    repeats: u8,
}

impl Step {
    fn one(unit: u64, command: UnitCommand) -> Self {
        Self { unit, command: Some(command), trace: None, refund: None, repeats: 1 }
    }

    fn disband(v: &mut dyn Simulation, player: u64, unit: u64) -> Self {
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
        unit: u64,
        notice: Option<std::sync::Arc<crate::world::game_hooks::SharedWorld>>,
    },
    Run(Step),
    Research(Step),
    NoRoom,
}

impl Orders {
    fn start(
        v: &mut dyn Simulation,
        record: &Record<'_>,
        (player, group): (u64, u64),
        map: PlacementMap,
    ) -> Option<(Self, Option<Action>)> {
        let mut orders = Self { group, player, members: 0..0, walk: Walk::Single };
        let kind = record.message_type;
        orders.walk = match kind {
            t::SCRAMBLE_AIRCRAFT => {
                let u = v.unit_by_id(record.u32(3));
                if u == 0 {
                    return None;
                }
                let aircraft = v.complex(u);
                if aircraft == 0 || !is_aircraft(v.category(aircraft)) {
                    return None;
                }
                let command = UnitCommand::Scramble { x: i64::from(record.i32(1)), y: i64::from(record.i32(2)) };
                return Some((orders, Some(Action::Run(Step::one(aircraft, command)))));
            }
            t::RETURN_TO_BASE => {
                let u = v.unit_by_id(record.u32(1));
                if u == 0 {
                    return None;
                }
                let base = v.complex(u);
                if base == 0 {
                    return None;
                }
                Walk::Return { base, keep: record.bool(2), last: 0, index: 0 }
            }
            t::PACK_UNPACK | t::KILL_UNIT | t::REMOVE_TECHNOLOGY => {
                let (selection, step) = SelectedOrders::start(v, record, (player, group), map)?;
                orders.walk = Walk::Selection(selection);
                return Some((orders, step.map(|step| Self::selected(player, step))));
            }
            _ => {
                if matches!(kind, t::DISBAND | t::SELF_DESTRUCT) && v.group_unit(group, 0) == 0 {
                    return None;
                }
                orders.members = 0..v.group_count(group);
                match kind {
                    t::JIT_MANUFACTURING => Walk::Jit { changed: false },
                    t::DISBAND => Walk::Disband,
                    t::GO_FANATIC => Walk::Fanatic,
                    t::HALT_SELECTED_GROUP => Walk::Halt,
                    t::SELF_DESTRUCT => Walk::Destruct,
                    _ => unreachable!(),
                }
            }
        };
        let action = orders.next(v);
        Some((orders, action))
    }

    fn selected(owner: u64, action: SelectedAction) -> Action {
        match action {
            SelectedAction::Delete(unit, refund) => Action::Run(Step { refund, ..Step::one(unit, UnitCommand::Kill) }),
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
                Research::Toggle => Step::one(unit, UnitCommand::JitToggle),
                Research::Remove { technology, count } => {
                    Step { repeats: count, ..Step::one(unit, UnitCommand::RemoveResearch { technology }) }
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
                    if unit != 0 && is_aircraft(v.category(unit)) && v.flight_time(unit) > 0 {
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
                    let Some(target) = jit_target(v, unit) else { continue };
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
    fn start(v: &mut dyn Simulation, record: &Record<'_>, selection: (u64, u64), map: PlacementMap) -> Option<Self> {
        let (orders, action) = Orders::start(v, record, selection, map)?;
        Some(Self { orders, action })
    }

    #[cfg(not(test))]
    pub(super) fn begin(world: &mut crate::World, slot: u8, record: &Record<'_>) -> Option<Self> {
        let selection = if record.message_type == t::SCRAMBLE_AIRCRAFT {
            (0, 0)
        } else {
            let p = command_sender(world, slot)?;
            (p.as_handle(), p.objects.mActiveGroup.raw() as u64)
        };
        let mut members = Self::start(&mut View(world), record, selection, PlacementMap::Active)?;
        members.admit(world);
        Some(members)
    }

    /// EEMJITManufacturing (0x4c036f) toggles the sender only after all
    /// cancellations. Even an empty selection reaches this edit.
    fn finish_jit(&mut self, world: &mut crate::World) {
        let Walk::Jit { changed } = &mut self.orders.walk else { return };
        if let Some(player) = world.player_by_handle_mut(self.orders.player) {
            player.fields.mJITManufacturing = !player.fields.mJITManufacturing;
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
            crate::units::player_econ::game::refund_in(world, player, source.technology, source.kind, fraction);
            const DISBAND_EMITTER: u32 = 0xbc;
            let effect = world.shared.graphic_effects.get(DISBAND_EMITTER);
            world.emit_effect(crate::units::host_fwd::unit_request(step.unit, effect as u64, true));
        }
    }

    #[cfg(not(test))]
    pub(super) fn finish(self, store: &crate::world::game_hooks::WorldStore) {
        run(Pass::Ready(self), store, |_| {});
    }
}

enum Pass<'a, 'r> {
    Start(&'a Record<'r>, (u64, u64)),
    #[cfg(not(test))]
    Ready(Members),
    Next(Orders),
}

impl Pass<'_, '_> {
    fn read(self, v: &mut dyn Simulation) -> Option<Members> {
        match self {
            Self::Start(record, selection) => Members::start(v, record, selection, PlacementMap::Published),
            Self::Next(mut orders) => {
                let action = if orders.pending() { orders.next(v) } else { None };
                Some(Members { orders, action })
            }
            #[cfg(not(test))]
            Self::Ready(_) => unreachable!("already admitted"),
        }
    }
}

enum Feedback {
    Research(u64),
    Done(Orders, bool),
}

impl Feedback {
    fn deliver(self, h: &mut (impl MsgHost + ?Sized)) {
        let (orders, no_room) = match self {
            Self::Research(player) => return h.player_command(player, PlayerCommand::UpdateJit),
            Self::Done(orders, no_room) => (orders, no_room),
        };
        let player = orders.player;
        match orders.walk {
            Walk::Jit { changed: true } => h.player_command(player, PlayerCommand::UpdateJit),
            Walk::Disband if player == h.current() => h.sound(MessageSound::CashRegister),
            Walk::Destruct => {
                let unit = h.inspect(|v| v.group_unit(orders.group, 0));
                h.player_command(player, PlayerCommand::Acknowledge { unit });
            }
            Walk::Return { last, .. } if last != 0 => {
                h.player_command(player, PlayerCommand::Acknowledge { unit: last })
            }
            _ if no_room && player == h.current() => h.chat_text(ChatText::MayNotUnpack, true),
            _ => {}
        }
    }
}

pub(super) fn live<H: MsgHost + ?Sized>(b: &mut Body<'_, '_, H>, kind: u8) -> bool {
    if !supported(kind) {
        return false;
    }
    let selection = if kind == t::SCRAMBLE_AIRCRAFT { (0, 0) } else { b.selection() };
    let pass = Pass::Start(&b.m, selection);
    #[cfg(not(test))]
    run(pass, b.owner, |event| event.deliver(b.h));
    #[cfg(test)]
    run(pass, b.h);
    true
}

fn run(
    mut pass: Pass<'_, '_>,
    #[cfg(not(test))] owner: &dyn crate::world::game_hooks::GameWorld,
    #[cfg(not(test))] mut notify: impl FnMut(Feedback),
    #[cfg(test)] host: &mut (impl MsgHost + ?Sized),
) {
    let mut no_room = false;
    #[cfg(not(test))]
    enum Pending {
        Replacement(unit_commands::Replaced),
        Tint(u64),
    }
    #[cfg(not(test))]
    let mut pending = None;
    loop {
        #[cfg(not(test))]
        let next = match pass {
            Pass::Ready(members) => Some(members),
            _ => owner.update(|world| {
                match pending.take() {
                    Some(Pending::Replacement(done)) => done.finish(world),
                    Some(Pending::Tint(unit)) => {
                        crate::units::uc_body::UnitEdit::Tinted(true).apply_in(world, unit);
                    }
                    None => {}
                }
                let mut members = pass.read(&mut View(world))?;
                members.admit(world);
                Some(members)
            }),
        };
        #[cfg(test)]
        let next = host.inspect(|v| pass.read(v)).map(|mut members| {
            if members.action.is_none() && matches!(members.orders.walk, Walk::Jit { .. }) {
                host.simulation_owner().update(|world| members.finish_jit(world));
            }
            members
        });
        let Some(Members { orders, action }) = next else { return };
        let exhausted = action.is_none();
        let research = matches!(action, Some(Action::Research(_)));
        match action {
            #[cfg(not(test))]
            Some(Action::Fanatic { unit, notice: Some(ui) }) => {
                crate::units::host_fwd::post_424(&ui);
                pending = Some(Pending::Tint(unit));
            }
            #[cfg(not(test))]
            Some(Action::Fanatic { notice: None, .. }) => {}
            Some(Action::NoRoom) => no_room = true,
            Some(Action::Run(step) | Action::Research(step)) => {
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
                            pending = command.apply(owner, step.unit).map(Pending::Replacement);
                        }
                        #[cfg(test)]
                        host.unit_command(step.unit, command);
                    }
                }
                if research {
                    let event = Feedback::Research(orders.player);
                    #[cfg(not(test))]
                    notify(event);
                    #[cfg(test)]
                    event.deliver(host);
                }
            }
            None => {}
        }
        #[cfg(not(test))]
        let complete = pending.is_none();
        #[cfg(test)]
        let complete = true;
        if exhausted || (complete && !orders.pending()) {
            let event = Feedback::Done(orders, no_room);
            #[cfg(not(test))]
            notify(event);
            #[cfg(test)]
            event.deliver(host);
            return;
        }
        pass = Pass::Next(orders);
    }
}
