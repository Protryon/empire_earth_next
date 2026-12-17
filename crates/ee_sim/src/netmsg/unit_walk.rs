//! A selected member can die or be replaced while its command runs.
//! Keep the index, never a borrow of the group, across that boundary.
use super::*;

pub(super) fn supported(kind: u8) -> bool {
    matches!(
        kind,
        t::DISBAND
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

    fn commands(self) -> impl Iterator<Item = UnitCommand> {
        let deletion = matches!(self.command, Some(UnitCommand::Kill)).then_some(self.refund);
        let other = self.command.filter(|_| deletion.is_none());
        deletion
            .into_iter()
            .flat_map(UnitCommand::deletion)
            .chain(std::iter::repeat_n(other, self.repeats.into()).flatten())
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
            Walk::Return { .. } => true,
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
                Walk::Disband => Step::disband(v, self.player, unit),
                Walk::Fanatic if v.in_set(unit, UNIT_SET_FANATICS) && v.hp(unit) > 0 => {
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

pub(super) fn live<H: MsgHost + ?Sized>(b: &mut Body<'_, '_, H>, kind: u8) -> bool {
    if !supported(kind) {
        return false;
    }
    let selection = if kind == t::SCRAMBLE_AIRCRAFT { (0, 0) } else { b.selection() };
    let Some((mut orders, mut pending)) = b.h.inspect(|v| Orders::start(v, &b.m, selection, PlacementMap::Published))
    else {
        return true;
    };
    let player = orders.player;
    let mut no_room = false;
    while let Some(action) = pending {
        let research = matches!(action, Action::Research(_));
        match action {
            Action::NoRoom => no_room = true,
            Action::Run(step) | Action::Research(step) => {
                if let Some(trace) = step.trace {
                    b.decision(DecisionKind::DisbandRefund, &trace);
                }
                let unit = step.unit;
                for command in step.commands() {
                    b.unit_command(unit, command);
                }
                if research {
                    b.h.player_command(player, PlayerCommand::UpdateJit);
                }
            }
        }
        if !orders.pending() {
            break;
        }
        pending = b.h.inspect(|v| orders.next(v));
    }
    match orders.walk {
        Walk::Disband if player == b.current() => b.sound(MessageSound::CashRegister),
        Walk::Destruct => {
            let unit = b.h.inspect(|v| v.group_unit(orders.group, 0));
            b.h.player_command(player, PlayerCommand::Acknowledge { unit });
        }
        Walk::Return { last, .. } if last != 0 => b.h.player_command(player, PlayerCommand::Acknowledge { unit: last }),
        _ if no_room && player == b.current() => b.chat_text(ChatText::MayNotUnpack, true),
        _ => {}
    }
    true
}

#[cfg(not(test))]
pub(super) struct ReplayOrders {
    orders: Orders,
    first: Action,
}

#[cfg(not(test))]
impl ReplayOrders {
    pub(super) fn begin(world: &crate::World, slot: u8, record: &Record<'_>) -> Option<Self> {
        let selection = if record.message_type == t::SCRAMBLE_AIRCRAFT {
            (0, 0)
        } else {
            let p = command_sender(world, slot)?;
            (p.as_handle(), p.objects.mActiveGroup.raw() as u64)
        };
        let (orders, first) = Orders::start(&mut View(world), record, selection, PlacementMap::Active)?;
        Some(Self { orders, first: first? })
    }

    pub(super) fn finish(self, store: &crate::world::game_hooks::WorldStore) {
        let Self { mut orders, first } = self;
        let mut pending = Some(first);
        while let Some(action) = pending {
            if let Action::Run(step) | Action::Research(step) = action {
                if let Some(trace) = step.trace {
                    crate::netmsg::decisions::capture_decision(
                        &store.shared().recording,
                        DecisionKind::DisbandRefund,
                        &trace,
                    );
                }
                let unit = step.unit;
                for command in step.commands() {
                    command.apply(store, unit);
                }
            }
            if !orders.pending() {
                break;
            }
            pending = store.inspect(|world| orders.next(&mut View(world)));
        }
    }
}
