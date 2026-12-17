//! Authoritative remote inputs after packet validation. There is no local
//! preview or competing queue writer. Run pending restore work before play.
//! Keep the cursor with the save and start each new session with its own.
#[path = "replay_checkpoint.rs"]
mod checkpoint;
use super::{accepted_edit, command_sender, decode_order, AcceptedCommand, AcceptedEdit, OrderRoute, Record};
use super::{t, DaylightCommand, PlayerOrder, Simulation, UnitCommand, View};
use crate::netmsg::{
    batch::{FastSelection, Framing, Removal, SelectionStep, Step, TickHeader},
    records::EE_NETMSG_RECORD_BYTES,
};
use crate::units::game_over::OfflineVictory;
use crate::world::game_hooks::WorldStore;

/// Replay never submits local output back to the transport. Include any
/// accepted response (such as a visibility change) in the recorded stream.
#[derive(Clone, Copy)]
pub struct Rules {
    pub ticks_per_second: u32,
    pub cheats_enabled: bool,
    pub victory: Option<OfflineVictory>,
}

/// Inputs kept outside the fixed network record. Indexed by the original
/// batch position, including any frames skipped by fast selection.
#[derive(Clone, Copy, Default)]
pub struct LocalInputs<'a> {
    pub player: Option<crate::ids::PlayerId>,
    pub fields: &'a [Supplement<'a>],
}

#[derive(Clone, Copy, Default)]
pub enum Supplement<'a> {
    #[default]
    None,
    Chat(&'a [u8]),
    /// Captured editor mode. Modes other than 9 and 10 do not edit a sphere.
    CollisionMode(i32),
    /// For a grant, capture the wire name or, when resource is nonzero,
    /// its resolved localized replacement. Replay has no string catalog.
    Civilization {
        name: &'a [u8],
        resource: i32,
        can_buy: bool,
        allow_custom: bool,
    },
}

#[derive(Clone, Copy)]
pub struct Message<'a> {
    pub slot: u8,
    pub target: u8,
    pub kind: u8,
    pub fast: u8,
    pub fields: [u8; EE_NETMSG_RECORD_BYTES],
    pub list: &'a [u8],
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub processed: i32,
    pub selection: [u8; 16],
    /// Deliver in order at the recorded physics queue boundary.
    pub pending_daylight: Vec<DaylightCommand>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Count,
    InvalidPlayer { index: u32, slot: u8 },
    Unsupported { index: u32, kind: u8 },
}

impl Cursor {
    /// Path destinations and created classes are written back into the
    /// executed messages. Skipped messages retain their original fields.
    /// Install the tick debt once, including for empty batches. A rejected
    /// body stops at its input position. Restore before retrying since
    /// preceding inputs and the broadcast counter have already committed.
    pub fn play(
        &mut self,
        store: &WorldStore,
        rules: Rules,
        header: TickHeader,
        messages: &mut [Message<'_>],
    ) -> Result<(), Error> {
        self.play_with_local(store, rules, header, messages, LocalInputs::default())
    }

    /// Play a batch with the local seat and any captured variable fields.
    /// Missing required data stops execution at the affected frame.
    pub fn play_with_local(
        &mut self,
        store: &WorldStore,
        rules: Rules,
        header: TickHeader,
        messages: &mut [Message<'_>],
        local: LocalInputs<'_>,
    ) -> Result<(), Error> {
        if header.inputs as usize != messages.len() {
            return Err(Error::Count);
        }
        let clock = &store.shared().clock;
        let batch = header.begin(clock.saved().mCurrentTick);
        clock.update(|p| batch.install(p));
        clock.set_standalone_rate(rules.ticks_per_second, batch.speed);
        for (input, message) in batch.zip(messages) {
            input.record(message.target, &mut self.processed);
            for step in input.steps(message.kind) {
                match step {
                    Step::Log(_) => {} // Packet logging belongs to the transport.
                    Step::Execute(frame) => {
                        self.execute_with_local(store, rules, input.index, frame, message, local)?
                    }
                    Step::RemovePlayer => {
                        let removal = Removal::from(*message.fields.first_chunk::<4>().unwrap());
                        store.update(|world| removal.apply_in(world));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn execute(
        &mut self,
        store: &WorldStore,
        rules: Rules,
        index: u32,
        frame: Framing,
        message: &mut Message<'_>,
    ) -> Result<(), Error> {
        self.execute_with_local(store, rules, index, frame, message, LocalInputs::default())
    }

    pub fn execute_with_local(
        &mut self,
        store: &WorldStore,
        rules: Rules,
        index: u32,
        frame: Framing,
        message: &mut Message<'_>,
        local: LocalInputs<'_>,
    ) -> Result<(), Error> {
        let player = local.player.or_else(|| rules.victory.and_then(|v| v.local));
        let extra = local.fields.get(index as usize).copied().unwrap_or_default();
        use SelectionStep::*;
        let (slot, kind, fast) = (message.slot, message.kind, message.fast);
        if frame == Framing::Raw {
            return message
                .apply(store, rules, &mut self.pending_daylight, player, extra)
                .then_some(())
                .ok_or(Error::Unsupported { index, kind });
        }
        // Match the live queue. Departed slots no longer execute a command.
        let Some((sender, id)) =
            store.inspect(|world| command_sender(world, slot).map(|p| (p.as_handle(), p.rts.mPlayerID as u8)))
        else {
            return Ok(());
        };
        let last = self.selection.get_mut(usize::from(id)).ok_or(Error::InvalidPlayer { index, slot })?;
        let mut sequence = FastSelection::new(frame, kind, fast, true, false);
        while let Some(step) = sequence.next_step() {
            match step {
                Lock | Unlock => {}
                CurrentId => sequence.provide_id(0),
                LastId => sequence.provide_id(*last),
                Decision(d) => d.record(&store.shared().recording),
                Run { mark_local } => {
                    debug_assert!(!mark_local);
                    if !message.apply(store, rules, &mut self.pending_daylight, player, extra) {
                        return Err(Error::Unsupported { index, kind });
                    }
                }
                Remember(id) => *last = id,
                Copy => unreachable!("remote selection has no local preview"),
                Reset => FastSelection::reset(store, sender),
                DisableJit => {
                    let _ = store.update(|world| FastSelection::disable_jit(world, sender));
                }
            }
        }
        Ok(())
    }
}

fn local_handle(world: &crate::World, local: Option<crate::ids::PlayerId>) -> Option<u64> {
    match crate::world::WorldView::from_world(world) {
        Some(view) => Some(view.current_player()?.handle()),
        None => Some(world.player(local?)?.as_handle()),
    }
}

impl Message<'_> {
    fn apply(
        &mut self,
        store: &WorldStore,
        rules: Rules,
        pending: &mut Vec<DaylightCommand>,
        local: Option<crate::ids::PlayerId>,
        extra: Supplement<'_>,
    ) -> bool {
        let slot = self.slot;
        let mut record = Record::new(self.kind, &mut self.fields);
        match accepted_edit(slot, &record, self.list, || false) {
            Some(AcceptedEdit::Speed(speed)) => speed.apply(&store.shared().clock, rules.ticks_per_second, None),
            Some(AcceptedEdit::Epoch(order)) => order.apply(store),
            Some(AcceptedEdit::Stance(order)) => order.apply(store),
            Some(AcceptedEdit::Replant(order)) => order.apply(store),
            Some(AcceptedEdit::Unload(order)) => order.apply(store),
            Some(AcceptedEdit::Selection(order)) => order.apply(store),
            Some(AcceptedEdit::Improve(order)) => order.apply(store),
            Some(AcceptedEdit::Player(order)) => {
                let _ = store.update(|world| order.apply_in(world));
            }
            Some(AcceptedEdit::Daylight(command)) => pending.push(command),
            Some(AcceptedEdit::Cheat(order)) => {
                if let Some(mut plan) = store.inspect(|world| order.resolve(world, rules.cheats_enabled)) {
                    while plan.advance(store).is_some() {}
                }
            }
            Some(AcceptedEdit::Resign(order)) => {
                let Some(victory) = rules.victory else { return false };
                store.update(|world| order.apply_offline(world, victory.input(world)));
            }
            // A remote request is answered by the server. Only the recorded
            // approval commits upgrades. Never generate a second response.
            None if self.kind == t::CIV_UPGRADES_REQUESTED => {}
            None if self.kind == t::CIV_UPGRADES_PURCHASED => {
                use crate::tech::{civ_file::Civilization, civ_session::GrantRules};
                let Some(seat) = crate::ids::PlayerId::new(record.u8(1)) else { return true };
                let Supplement::Civilization { name, resource, can_buy, allow_custom } = extra else {
                    return false;
                };
                if resource != record.i32(2) {
                    return false;
                }
                let choice = Civilization {
                    name: name.split(|&byte| byte == 0).next().unwrap_or_default().to_vec(),
                    upgrades: self.list.as_chunks::<4>().0.iter().copied().map(u32::from_le_bytes).collect(),
                };
                let grant = GrantRules { can_buy, allow_custom, local };
                if let Some(application) = choice.accept(store, seat, grant) {
                    application.finish();
                }
            }
            None if matches!(self.kind, t::CIV_TIMER_EXPIRED | t::CHAT | t::IN_GAME_CHAT | t::END_CINEMATIC) => {
                return store.update(|world| apply_local(world, slot, &record, local, rules.victory, extra));
            }
            None if matches!(
                self.kind,
                t::JIT_MANUFACTURING
                    | t::PAY_TRIBUTE
                    | t::SELECT_CUSTOM_PLAYER_FOR_CHAT
                    | t::SELECT_PLAYER_CHAT_TYPE
                    | t::CHANGE_SELECTED_UNIT_COLLISION_SPHERE
            ) =>
            {
                return apply_player(store, slot, &record, extra);
            }
            None if super::unit_walk::replay(store, slot, &record) => {}
            None => {
                if let Some(order) = decode_order(&record, self.kind) {
                    let route = order.route(&record);
                    if let Some((player, group)) = store.inspect(|world| route.resolve(world, slot)) {
                        crate::units::ffi::unit_order(store, player, group, order).write_back(&mut record);
                    }
                    return true;
                }
                let Some(input) = AcceptedCommand::from_record(slot, &record) else { return false };
                store.update(|world| input.apply_in(world));
            }
        }
        true
    }
}

impl OrderRoute {
    /// Published players take precedence during load. Copy the handles
    /// before the order can run scripts or change selection membership.
    fn resolve(self, world: &crate::World, slot: u8) -> Option<(u64, u64)> {
        let player = match self {
            Self::Independent => return Some((0, 0)),
            Self::Sender => return Some((command_sender(world, slot)?.as_handle(), 0)),
            Self::SenderGroup => command_sender(world, slot)?,
            Self::NamedGroup(index) => {
                let index = usize::try_from(index).ok()?;
                if let Some(view) = crate::world::WorldView::from_world(world) {
                    view.player(index)?.player()
                } else {
                    world.player(crate::ids::PlayerId::from_index(index)?)?
                }
            }
        };
        Some((player.as_handle(), player.objects.mActiveGroup.raw() as u64))
    }
}

/// Local presentation is absent, but the timer and scenario changes
/// still take effect at the accepted frame's position in the batch.
fn apply_local(
    world: &mut crate::World,
    slot: u8,
    record: &Record<'_>,
    local: Option<crate::ids::PlayerId>,
    victory: Option<OfflineVictory>,
    extra: Supplement<'_>,
) -> bool {
    match record.message_type {
        t::CIV_TIMER_EXPIRED => {
            // Countdown warnings are local audio and text only.
            if record.u8(1) == 0 {
                let Some(local) = local_handle(world, local) else { return false };
                if super::civ_timer_active(&mut View(world), local) {
                    let _ = PlayerOrder::LockCivilizations { local }.apply_in(world, record);
                }
            }
        }
        t::CHAT => {} // Unused lobby chat.
        t::IN_GAME_CHAT => {
            // A live sender and viewer are required even when chat
            // preferences suppress the local line.
            if command_sender(world, slot).is_none() || local_handle(world, local).is_none() {
                return true;
            }
            let Some(manager) =
                crate::scenario::entry::current_manager_in(world).or_else(|| victory.map(|v| v.manager))
            else {
                return true;
            };
            let Supplement::Chat(text) = extra else { return false };
            let Some(manager) = world.scenario_mut().manager_mut(manager) else { return false };
            manager.data.mLastChatText.assign_bytes(text.split(|&b| b == 0).next().unwrap_or_default());
        }
        t::END_CINEMATIC => {
            let Some(victory) = victory else { return false };
            return crate::scenario::round::end_cinematic(world, victory).is_ok();
        }
        _ => unreachable!(),
    }
    true
}

/// Resolve the sender and tribute recipient in the same generation.
/// JIT is the only order that releases the edit to call a unit. Keep
/// the initial count, and resolve the next member after that call.
fn apply_player(store: &WorldStore, slot: u8, record: &Record<'_>, extra: Supplement<'_>) -> bool {
    enum Pending {
        Jit(u64),
        MissingMode,
    }
    let mut resume = None;
    loop {
        let pending = store.update(|world| {
            let (sender, group, mut members) = match resume.take() {
                Some(saved) => saved,
                None => {
                    let (sender, group) = OrderRoute::SenderGroup.resolve(world, slot)?;
                    let count =
                        if record.message_type == t::JIT_MANUFACTURING { View(world).group_count(group) } else { 0 };
                    (sender, group, 0..count)
                }
            };
            let order = match record.message_type {
                t::JIT_MANUFACTURING => {
                    let mut view = View(world);
                    if let Some(target) = members.find_map(|index| {
                        let unit = view.group_unit(group, index);
                        super::jit_target(&mut view, unit)
                    }) {
                        resume = Some((sender, group, members));
                        return Some(Pending::Jit(target));
                    }
                    PlayerOrder::Jit { sender }
                }
                t::PAY_TRIBUTE => {
                    let amounts = super::tribute_amounts(record);
                    let (to, _) = OrderRoute::NamedGroup(record.u8(6).into()).resolve(world, slot)?;
                    let order = crate::netmsg::execute::tribute_order(&amounts, false);
                    PlayerOrder::Tribute { message: 0, from: sender, to, amounts, order }
                }
                t::SELECT_CUSTOM_PLAYER_FOR_CHAT => PlayerOrder::ChatTarget { sender },
                t::SELECT_PLAYER_CHAT_TYPE => PlayerOrder::ChatType { sender },
                t::CHANGE_SELECTED_UNIT_COLLISION_SPHERE => {
                    if group == 0 {
                        return None;
                    }
                    let Supplement::CollisionMode(mode) = extra else { return Some(Pending::MissingMode) };
                    if !matches!(mode, 9 | 10) {
                        return None;
                    }
                    PlayerOrder::Sphere { group, mode }
                }
                _ => unreachable!(),
            };
            let _ = order.apply_in(world, record);
            None
        });
        match pending {
            Some(Pending::Jit(target)) => UnitCommand::Jit.apply(store, target),
            Some(Pending::MissingMode) => return false,
            None => return true,
        }
    }
}
