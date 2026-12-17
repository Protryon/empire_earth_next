//! Authoritative remote inputs after packet validation. There is no local
//! preview or competing queue writer. Run pending restore work before play.
//! Keep the cursor with the save and start each new session with its own.
#[path = "replay_checkpoint.rs"]
mod checkpoint;
use super::{accepted_edit, command_sender, decode_order, AcceptedCommand, AcceptedEdit, OrderRoute, Record};
use super::{t, DaylightCommand, PlayerOrder, PlayerStep, Simulation, UnitCommand, View};
use crate::netmsg::{
    batch::{FastSelection, Framing, Removal, SelectionStep, Step, TickHeader},
    records::EE_NETMSG_RECORD_BYTES,
};
use crate::tech::{civ_file::Civilization, civ_session::GrantRules};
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
        let mut sequence = FastSelection::new(frame, kind, fast, true, false);
        let mut actor = None;
        loop {
            // Admission, actor lookup and the first edit use one generation.
            // Selection callbacks may mutate the roster before DisableJit.
            let work = store.update(|world| {
                if frame != Framing::Raw && actor.is_none() {
                    let Some(sender) = command_sender(world, slot) else { return Ok(None) };
                    let id = usize::from(sender.rts.mPlayerID as u8);
                    if id >= self.selection.len() {
                        return Err(Error::InvalidPlayer { index, slot });
                    }
                    actor = Some((sender.as_handle(), id));
                }
                while let Some(step) = sequence.next_step() {
                    match step {
                        Lock | Unlock => {}
                        CurrentId => sequence.provide_id(0),
                        LastId => sequence.provide_id(self.selection[actor.unwrap().1]),
                        Decision(d) => d.record(&world.shared.recording),
                        Run { mark_local } => {
                            debug_assert!(!mark_local);
                            let work = message
                                .begin(world, rules, &mut self.pending_daylight, player, extra)
                                .map_err(|()| Error::Unsupported { index, kind })?;
                            if work.is_some() {
                                return Ok(work);
                            }
                        }
                        Remember(id) => self.selection[actor.unwrap().1] = id,
                        Copy => unreachable!("remote selection has no local preview"),
                        Reset => return Ok(Some(Work::Reset(actor.unwrap().0))),
                        DisableJit => {
                            let _ = FastSelection::disable_jit(world, actor.unwrap().0);
                        }
                    }
                }
                Ok(None)
            })?;
            let Some(work) = work else { return Ok(()) };
            work.finish(store, message);
            // Remote commands have only an empty unlock after execution.
            if frame != Framing::Selection {
                return Ok(());
            }
        }
    }
}

fn local_handle(world: &crate::World, local: Option<crate::ids::PlayerId>) -> Option<u64> {
    match crate::world::WorldView::from_world(world) {
        Some(view) => Some(view.current_player()?.handle()),
        None => Some(world.player(local?)?.as_handle()),
    }
}

/// Only operations that can reenter the world leave the admission edit.
enum Work {
    Reset(u64),
    Player(PlayerStep),
    Replant(super::AcceptedReplant),
    Unload(super::AcceptedUnload),
    Selection(super::AcceptedSelection),
    Cheat(crate::app::cheats::CheatPlan),
    Grant(crate::ids::PlayerId, Civilization, GrantRules),
    Members(super::unit_walk::ReplayOrders),
    Group(u64, u64, super::Order),
    Jit(JitWalk, u64),
}

impl Work {
    fn finish(self, store: &WorldStore, message: &mut Message<'_>) {
        match self {
            Self::Reset(sender) => FastSelection::reset(store, sender),
            Self::Player(PlayerStep::Notice(_)) => {}
            Self::Player(PlayerStep::Stance(order)) => {
                order.finish(store, |map| map.expect("installed stance").request_redraw())
            }
            Self::Player(PlayerStep::Epoch(epoch)) => epoch.finish(store),
            Self::Player(PlayerStep::Improve(order)) => order.purchase(store),
            Self::Replant(order) => order.apply(store),
            Self::Unload(order) => order.apply(store),
            Self::Selection(order) => order.apply(store),
            Self::Cheat(mut plan) => while plan.advance(store).is_some() {},
            Self::Grant(seat, choice, grant) => {
                if let Some(application) = choice.accept(store, seat, grant) {
                    application.finish();
                }
            }
            Self::Members(orders) => orders.finish(store),
            Self::Group(player, group, order) => {
                let mut record = Record::new(message.kind, &mut message.fields);
                crate::units::ffi::unit_order(store, player, group, order).write_back(&mut record);
            }
            Self::Jit(mut walk, first) => {
                let record = Record::new(message.kind, &mut message.fields);
                let mut next = Some(first);
                while let Some(target) = next {
                    UnitCommand::Jit.apply(store, target);
                    next = store.update(|world| walk.advance(world, &record));
                }
            }
        }
    }
}

impl Message<'_> {
    fn begin(
        &mut self,
        world: &mut crate::World,
        rules: Rules,
        pending: &mut Vec<DaylightCommand>,
        local: Option<crate::ids::PlayerId>,
        extra: Supplement<'_>,
    ) -> Result<Option<Work>, ()> {
        let slot = self.slot;
        let record = Record::new(self.kind, &mut self.fields);
        match accepted_edit(slot, &record, self.list, || false) {
            Some(AcceptedEdit::Speed(speed)) => speed.apply(&world.shared.clock, rules.ticks_per_second, None),
            Some(AcceptedEdit::Replant(order)) => return Ok(Some(Work::Replant(order))),
            Some(AcceptedEdit::Unload(order)) => return Ok(Some(Work::Unload(order))),
            Some(AcceptedEdit::Selection(order)) => return Ok(Some(Work::Selection(order))),
            Some(AcceptedEdit::Player(order)) => return Ok(order.apply_in(world).map(Work::Player)),
            Some(AcceptedEdit::Daylight(command)) => pending.push(command),
            Some(AcceptedEdit::Cheat(order)) => return Ok(order.resolve(world, rules.cheats_enabled).map(Work::Cheat)),
            Some(AcceptedEdit::Resign(order)) => {
                let victory = rules.victory.ok_or(())?;
                order.apply_offline(world, victory.input(world));
            }
            // Only a recorded server approval commits the upgrades.
            None if self.kind == t::CIV_UPGRADES_REQUESTED => {}
            None if self.kind == t::CIV_UPGRADES_PURCHASED => {
                let Some(seat) = crate::ids::PlayerId::new(record.u8(1)) else { return Ok(None) };
                let Supplement::Civilization { name, resource, can_buy, allow_custom } = extra else {
                    return Err(());
                };
                if resource != record.i32(2) {
                    return Err(());
                }
                let choice = Civilization {
                    name: name.split(|&byte| byte == 0).next().unwrap_or_default().to_vec(),
                    upgrades: self.list.as_chunks::<4>().0.iter().copied().map(u32::from_le_bytes).collect(),
                };
                let grant = GrantRules { can_buy, allow_custom, local };
                return Ok(Some(Work::Grant(seat, choice, grant)));
            }
            None if matches!(self.kind, t::CIV_TIMER_EXPIRED | t::CHAT | t::IN_GAME_CHAT | t::END_CINEMATIC) => {
                if !apply_local(world, slot, &record, local, rules.victory, extra) {
                    return Err(());
                }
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
                return apply_player(world, slot, &record, extra)
            }
            None if super::unit_walk::supported(self.kind) => {
                return Ok(super::unit_walk::ReplayOrders::begin(world, slot, &record).map(Work::Members));
            }
            None => {
                if let Some(order) = decode_order(&record, self.kind) {
                    return Ok(order
                        .route(&record)
                        .resolve(world, slot)
                        .map(|(player, group)| Work::Group(player, group, order)));
                }
                AcceptedCommand::from_record(slot, &record).ok_or(())?.apply_in(world);
            }
        }
        Ok(None)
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

/// Keep the initial count. Each unit can alter the group before the next index.
struct JitWalk {
    sender: u64,
    group: u64,
    members: std::ops::Range<u32>,
}

impl JitWalk {
    fn advance(&mut self, world: &mut crate::World, record: &Record<'_>) -> Option<u64> {
        let mut view = View(world);
        for index in self.members.by_ref() {
            let unit = view.group_unit(self.group, index);
            if let Some(target) = super::jit_target(&mut view, unit) {
                return Some(target);
            }
        }
        let _ = PlayerOrder::Jit { sender: self.sender }.apply_in(world, record);
        None
    }
}

fn apply_player(
    world: &mut crate::World,
    slot: u8,
    record: &Record<'_>,
    extra: Supplement<'_>,
) -> Result<Option<Work>, ()> {
    let Some((sender, group)) = OrderRoute::SenderGroup.resolve(world, slot) else { return Ok(None) };
    let order = match record.message_type {
        t::JIT_MANUFACTURING => {
            let mut walk = JitWalk { sender, group, members: 0..View(world).group_count(group) };
            return Ok(walk.advance(world, record).map(|target| Work::Jit(walk, target)));
        }
        t::PAY_TRIBUTE => {
            let amounts = super::tribute_amounts(record);
            let Some((to, _)) = OrderRoute::NamedGroup(record.u8(6).into()).resolve(world, slot) else {
                return Ok(None);
            };
            let order = crate::netmsg::execute::tribute_order(&amounts, false);
            PlayerOrder::Tribute { message: 0, from: sender, to, amounts, order }
        }
        t::SELECT_CUSTOM_PLAYER_FOR_CHAT => PlayerOrder::ChatTarget { sender },
        t::SELECT_PLAYER_CHAT_TYPE => PlayerOrder::ChatType { sender },
        t::CHANGE_SELECTED_UNIT_COLLISION_SPHERE => {
            if group == 0 {
                return Ok(None);
            }
            let Supplement::CollisionMode(mode) = extra else { return Err(()) };
            if !matches!(mode, 9 | 10) {
                return Ok(None);
            }
            PlayerOrder::Sphere { group, mode }
        }
        _ => unreachable!(),
    };
    let _ = order.apply_in(world, record);
    Ok(None)
}
