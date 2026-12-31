//! Authoritative remote inputs after packet validation. There is no local
//! preview or competing queue writer. Run pending restore work before play.
//! Keep the cursor with the save and start each new session with its own.
#[path = "replay_checkpoint.rs"]
mod checkpoint;
use super::{accepted_edit, command_sender, decode_order, AcceptedCommand, AcceptedEdit, OrderRoute, Record};
use super::{DaylightCommand, PlayerOrder, PlayerStep, View};
use crate::ids::PlayerHandle;
use crate::message_ids::{GameMessageKind as Kind, MessageKind};
use crate::netmsg::{
    batch::{FastSelection, Framing, Input, Removal, SelectionStep, Step, TickHeader},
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
    pub dialog: Option<crate::scenario::round::DialogCompletion>,
}

#[derive(Clone, Copy, Default)]
pub enum Supplement<'a> {
    #[default]
    None,
    Chat(&'a [u8]),
    /// Other message strings (including empty ones). These are recorded
    /// bytes only. A lobby field or filename does not authorize host I/O,
    /// and a civilization request never implies a successful grant.
    Text(&'a [u8]),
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
    pub kind: MessageKind,
    pub fast: u8,
    pub fields: [u8; EE_NETMSG_RECORD_BYTES],
    pub list: &'a [u8],
}

// Indexed by world player ID. Gaia occupies index zero.
const SEATS: usize = crate::ids::PlayerId::MAX_SLOTS;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub processed: i32,
    pub selection: [u8; SEATS],
    /// Deliver in order at the recorded physics queue boundary.
    pub pending_daylight: Vec<DaylightCommand>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Count,
    InvalidPlayer { index: u32, slot: u8 },
    Unsupported { index: u32, kind: MessageKind },
}

/// Supplemental fields are indexed by command. Trailing defaults may
/// be omitted, but every supplied field must have a command on the tape.
pub(crate) fn valid_counts(header: TickHeader, messages: usize, fields: usize) -> bool {
    header.inputs as usize == messages && fields <= messages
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
        store.update(|world| self.play_at_speed(store, rules, header, messages, local, None, world))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn play_at_speed(
        &mut self,
        store: &WorldStore,
        rules: Rules,
        header: TickHeader,
        messages: &mut [Message<'_>],
        local: LocalInputs<'_>,
        speed: Option<f32>,
        sim_world: &mut crate::World,
    ) -> Result<(), Error> {
        if !valid_counts(header, messages.len(), local.fields.len()) {
            return Err(Error::Count);
        }
        let frames =
            (0..header.inputs).zip(messages).map(|(index, message)| (Admission::Batch(Input { index }), message));
        self.drain(store, rules, local, Some((header, speed)), frames, sim_world)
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
        store.update(|world| {
            self.drain(store, rules, local, None, std::iter::once((Admission::Direct(index, frame), message)), world)
        })
    }

    /// Only callbacks need to release the standalone world. Run adjacent
    /// record edits, including departures, under the same borrow. Count
    /// broadcasts on admission so an error leaves later frames untouched.
    fn drain<'a, 'data: 'a>(
        &mut self,
        store: &WorldStore,
        rules: Rules,
        local: LocalInputs<'_>,
        mut header: Option<(TickHeader, Option<f32>)>,
        frames: impl Iterator<Item = (Admission, &'a mut Message<'data>)>,
        sim_world: &mut crate::World,
    ) -> Result<(), Error> {
        let player = local.player.or_else(|| rules.victory.and_then(|v| v.local));
        let mut pending: Option<(_, Option<super::UnitPass>)> = None;
        let mut frames = frames.peekable();
        // Completions are host inputs, never network messages. They precede
        // the first frame and must run even in a zero-input, zero-tick batch.
        let mut dialog = local.dialog.zip(rules.victory);
        // Even a batch with no messages installs debt and speed. Preserve
        // the current round when there is no command or dialog to bind.
        let mut opening = (dialog.is_some() || frames.peek().is_some()).then_some(rules.victory);
        while header.is_some() || dialog.is_some() || pending.is_some() || frames.peek().is_some() {
            let next = (|world: &mut crate::World| -> Result<_, Error> {
                loop {
                    if let Some((batch, speed)) = header.take() {
                        world.admit_replay_batch(batch, rules.ticks_per_second, speed);
                    }
                    // Direct playback can bypass Server::step. Bind once before
                    // admission, never again after a command has reentered.
                    if let Some(round) = opening.take() {
                        world.bind_offline_round(round);
                    }
                    if let Some((completion, victory)) = dialog.take() {
                        completion.apply(world, victory);
                    }
                    let (mut current, resume) = if let Some(continuation) = pending.take() {
                        continuation
                    } else {
                        let Some((admission, message)) = frames.next() else { return Ok(None) };
                        let (index, frame) = match admission {
                            Admission::Direct(index, frame) => (index, frame),
                            Admission::Batch(input) => {
                                input.record(message.target, &mut self.processed);
                                let step = input.steps(message.kind).find(|step| !matches!(step, Step::Log(_)));
                                match step {
                                    Some(Step::Execute(frame)) => (input.index, frame),
                                    Some(Step::RemovePlayer) => {
                                        Removal::from(*message.fields.first_chunk::<4>().unwrap()).apply_in(world);
                                        continue;
                                    }
                                    _ => unreachable!("one execution step per input"),
                                }
                            }
                        };
                        let Some(current) = Execution::begin(world, index, frame, message)? else { continue };
                        (current, None)
                    };
                    if let Some(pass) = resume {
                        if let Some(work) = pass.advance(world).and_then(Work::unit) {
                            return Ok(Some((current, work)));
                        }
                    }
                    let extra = local.fields.get(current.index as usize).copied().unwrap_or_default();
                    if let Some(work) = current.advance(world, self, rules, player, extra)? {
                        return Ok(Some((current, work)));
                    }
                }
            })(sim_world)?;
            let Some((current, work)) = next else { break };
            let resume = work.finish(store, current.message, sim_world);
            // Preserve the original actor across callbacks, including the
            // final fast-selection bookkeeping after the command completes.
            if resume.is_some() || current.frame == Framing::Selection {
                pending = Some((current, resume));
            }
        }
        Ok(())
    }
}

enum Admission {
    Batch(Input),
    Direct(u32, Framing),
}

struct Execution<'a, 'data> {
    index: u32,
    frame: Framing,
    message: &'a mut Message<'data>,
    sequence: FastSelection,
    actor: Option<(PlayerHandle, usize)>,
}

impl<'a, 'data> Execution<'a, 'data> {
    fn begin(
        world: &crate::World,
        index: u32,
        frame: Framing,
        message: &'a mut Message<'data>,
    ) -> Result<Option<Self>, Error> {
        let slot = message.slot;
        let actor = if frame == Framing::Raw {
            None
        } else {
            let Some(sender) = command_sender(world, slot) else { return Ok(None) };
            let id = sender.player_id().index();
            if id >= SEATS {
                return Err(Error::InvalidPlayer { index, slot });
            }
            Some((sender.handle(), id))
        };
        let sequence = FastSelection::new(frame, message.kind, message.fast, true, false);
        Ok(Some(Self { index, frame, message, sequence, actor }))
    }

    fn advance(
        &mut self,
        world: &mut crate::World,
        cursor: &mut Cursor,
        rules: Rules,
        player: Option<crate::ids::PlayerId>,
        extra: Supplement<'_>,
    ) -> Result<Option<Work>, Error> {
        use SelectionStep::*;
        let sequence = &mut self.sequence;
        let actor = self.actor;
        let index = self.index;
        let kind = self.message.kind;
        while let Some(step) = sequence.next_step() {
            match step {
                CurrentId => sequence.provide_id(0),
                LastId => sequence.provide_id(cursor.selection[actor.unwrap().1]),
                Decision(d) => d.record(&world.shared.recording),
                Run { mark_local } => {
                    debug_assert!(!mark_local);
                    let work = self
                        .message
                        .begin(world, rules, &mut cursor.pending_daylight, player, extra)
                        .map_err(|()| Error::Unsupported { index, kind })?;
                    if work.is_some() {
                        return Ok(work);
                    }
                }
                Remember(id) => cursor.selection[actor.unwrap().1] = id,
                Copy => unreachable!("remote selection has no local preview"),
                Reset => return Ok(Some(Work::Reset(actor.unwrap().0))),
                DisableJit => {
                    let _ = FastSelection::disable_jit(world, actor.unwrap().0);
                }
            }
        }
        Ok(None)
    }
}

fn local_handle(world: &crate::World, local: Option<crate::ids::PlayerId>) -> Option<PlayerHandle> {
    match crate::world::WorldView::from_world(world) {
        Some(view) => Some(view.current_player()?.key()),
        None => Some(world.player(local?)?.handle()),
    }
}

/// Only operations that can reenter the world leave the admission edit.
enum Work {
    Reset(PlayerHandle),
    Player(PlayerStep),
    Unit(super::UnitWork),
    Cheat(crate::app::cheats::CheatPlan),
    Grant(crate::ids::PlayerId, Civilization, GrantRules),
    Computer(crate::ids::PlayerId, Vec<u8>, u8),
    Group(Option<PlayerHandle>, Option<crate::ids::GroupId>, super::Order),
}

impl Work {
    /// Replacement flags, tinting and final JIT toggles already committed
    /// during admission. Live feedback alone need not split the replay edit.
    fn unit(work: super::UnitWork) -> Option<Self> {
        if matches!(&work, super::UnitWork::Members(members) if !members.has_action()) {
            return None;
        }
        Some(Self::Unit(work))
    }

    fn finish(
        self,
        store: &WorldStore,
        message: &mut Message<'_>,
        sim_world: &mut crate::World,
    ) -> Option<super::UnitPass> {
        match self {
            Self::Reset(sender) => FastSelection::reset(store, sender, sim_world),
            Self::Player(PlayerStep::Notice(_)) => {}
            Self::Player(PlayerStep::Stance(order)) => order.finish(store, |world| world.minimap.redraw(), sim_world),
            Self::Player(PlayerStep::Epoch(epoch)) => epoch.finish(store, sim_world),
            Self::Unit(work) => return work.deliver(store, sim_world).0,
            Self::Cheat(mut plan) => while plan.advance(store, sim_world).is_some() {},
            Self::Computer(player, id, difficulty) => {
                crate::ai::next_game::change_computer(store, player, &id, difficulty, sim_world);
            }
            Self::Grant(seat, choice, grant) => {
                if let Some(application) = choice.accept(store, seat, grant, sim_world) {
                    application.finish(sim_world);
                }
            }
            Self::Group(player, group, order) => {
                let mut record = message.record().expect("an order is a message of the game");
                crate::units::ffi::unit_order(store, player, group, order, sim_world).write_back(&mut record);
            }
        }
        None
    }
}

impl Message<'_> {
    /// The message's record; an engine message has none.
    pub fn record(&mut self) -> Option<Record<'_>> {
        Some(Record::new(self.kind.game()?, &mut self.fields))
    }

    fn begin(
        &mut self,
        world: &mut crate::World,
        rules: Rules,
        pending: &mut Vec<DaylightCommand>,
        local: Option<crate::ids::PlayerId>,
        extra: Supplement<'_>,
    ) -> Result<Option<Work>, ()> {
        let slot = self.slot;
        let MessageKind::Game(kind) = self.kind else { return Err(()) };
        let record = Record::new(kind, &mut self.fields);
        if super::claim(world, slot, &record) != super::Claim::Holds {
            return Ok(None);
        }
        match accepted_edit(slot, &record, self.list, || false) {
            Some(AcceptedEdit::Speed(speed)) => speed.apply_in(world, rules.ticks_per_second),
            Some(AcceptedEdit::Replant(order)) => return Ok(order.into_pass().advance(world).map(Work::Unit)),
            Some(AcceptedEdit::Unload(order)) => return Ok(order.into_pass().advance(world).map(Work::Unit)),
            Some(AcceptedEdit::Selection(order)) => return Ok(order.into_pass().advance(world).map(Work::Unit)),
            Some(AcceptedEdit::Player(order)) => return Ok(order.apply_in(world).map(Work::Player)),
            Some(AcceptedEdit::Daylight(command)) => pending.push(command),
            Some(AcceptedEdit::Cheat(order)) => return Ok(order.resolve(world, rules.cheats_enabled).map(Work::Cheat)),
            Some(AcceptedEdit::Mod(command)) => command.apply(world),
            Some(AcceptedEdit::Voices(voices)) => world.set_voices(voices),
            Some(AcceptedEdit::EndCinematic) => {
                crate::scenario::round::end_cinematic(world, rules.victory.ok_or(())?).map_err(|_| ())?;
            }
            Some(AcceptedEdit::Resign(order)) => {
                let victory = rules.victory.ok_or(())?;
                order.apply_offline(world, victory.input(world));
            }
            None if kind == Kind::SendFlare => {
                let tile = [record.i32(1), record.i32(2)];
                if super::is_near_tile(tile.map(i64::from)) {
                    if let Some(sender) = command_sender(world, slot).map(|p| p.handle()) {
                        // Standalone sessions have no live GameWorld front end.
                        // Run the same ally callbacks as the desktop simulator.
                        crate::units::player_events::notify_flare(world, sender, tile.into());
                    }
                }
            }
            None if kind == Kind::MigrationSlotInfo => {
                let Some(seat) = crate::ids::PlayerId::new(record.u8(1)) else { return Ok(None) };
                let migration = crate::units::game_over::Migration { seat, slot: record.u8(2) };
                migration.replay(world, rules.victory.ok_or(())?.input(world));
            }
            // Legacy requests omit the proposed name. New tapes retain
            // it as Text. Only an explicit approval commits the upgrades.
            None if kind == Kind::CivUpgradesRequested => {}
            None if kind == Kind::ComputerAi => {
                // Record the resolved AI id so a changed menu order can't
                // silently switch the AI during a replay.
                let Supplement::Text(ai) = extra else { return Err(()) };
                if slot != crate::ids::NetSlot::Host.raw() {
                    return Ok(None);
                }
                let player = crate::ids::PlayerId::from_index(record.u32(1) as usize).ok_or(())?;
                let difficulty = u8::try_from(record.u32(3)).map_err(|_| ())?;
                return Ok(Some(Work::Computer(player, ai.to_vec(), difficulty)));
            }
            None if kind == Kind::CivUpgradesPurchased => {
                let Some(seat) = crate::ids::PlayerId::new(record.u8(1)) else { return Ok(None) };
                let Supplement::Civilization { name, resource, can_buy, allow_custom } = extra else {
                    return Err(());
                };
                if resource != record.i32(2) {
                    return Err(());
                }
                let numbers = self.list.as_chunks::<4>().0.iter();
                let choice = Civilization {
                    name: ee_base::ustring::until_nul(name).to_vec(),
                    upgrades: numbers.map(|&n| crate::ids::CivUpgrade::from_record(u32::from_le_bytes(n))).collect(),
                };
                let grant = GrantRules { can_buy, allow_custom, local };
                return Ok(Some(Work::Grant(seat, choice, grant)));
            }
            None if matches!(kind, Kind::CivTimerExpired | Kind::Chat | Kind::InGameChat) => {
                if !apply_local(world, slot, &record, local, rules.victory, extra) {
                    return Err(());
                }
            }
            None if matches!(
                kind,
                Kind::PayTribute
                    | Kind::SelectCustomPlayerForChat
                    | Kind::SelectPlayerChatType
                    | Kind::ChangeSelectedUnitCollisionSphere
            ) =>
            {
                return apply_player(world, slot, &record, extra)
            }
            None => {
                if let Some(pass) = super::unit_walk::Pass::decode(&record, slot, super::PlacementMap::Active) {
                    return Ok(super::UnitPass::Members(pass).advance(world).and_then(Work::unit));
                }
                if let Some(order) = decode_order(&record, kind) {
                    if !order.is_near() {
                        return Ok(None);
                    }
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
    fn resolve(self, world: &crate::World, slot: u8) -> Option<(Option<PlayerHandle>, Option<crate::ids::GroupId>)> {
        let player = match self {
            Self::Independent => return Some((None, None)),
            Self::Sender => return Some((Some(command_sender(world, slot)?.handle()), None)),
            Self::SenderGroup => command_sender(world, slot)?,
            Self::NamedGroup(player) => {
                let player = player?;
                if let Some(view) = crate::world::WorldView::from_world(world) {
                    view.player(player.index())?.player()
                } else {
                    world.player(player)?
                }
            }
        };
        Some((Some(player.handle()), player.objects.active_group))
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
        Kind::CivTimerExpired => {
            // Countdown warnings are local audio and text only.
            if record.u8(1) == 0 {
                let Some(local) = local_handle(world, local) else { return false };
                if super::civ_timer_active(&mut View(world), Some(local)) {
                    let _ = PlayerOrder::LockCivilizations { local: Some(local) }.apply_in(world, record);
                }
            }
        }
        Kind::Chat => {} // Unused lobby chat.
        Kind::InGameChat => {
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
            manager.data.last_chat_text.assign_bytes(ee_base::ustring::until_nul(text));
        }
        _ => unreachable!(),
    }
    true
}

fn apply_player(
    world: &mut crate::World,
    slot: u8,
    record: &Record<'_>,
    extra: Supplement<'_>,
) -> Result<Option<Work>, ()> {
    let Some((Some(sender), group)) = OrderRoute::SenderGroup.resolve(world, slot) else { return Ok(None) };
    let order = match record.message_type {
        Kind::PayTribute => {
            let amounts = super::tribute_amounts(record);
            let Some((to, _)) = OrderRoute::NamedGroup(crate::ids::PlayerId::new(record.u8(6))).resolve(world, slot)
            else {
                return Ok(None);
            };
            let order = crate::netmsg::execute::tribute_order(&amounts, false);
            PlayerOrder::Tribute { from: Some(sender), to, amounts, order }
        }
        Kind::SelectCustomPlayerForChat => PlayerOrder::ChatTarget { sender },
        Kind::SelectPlayerChatType => PlayerOrder::ChatType { sender },
        Kind::ChangeSelectedUnitCollisionSphere => {
            if group.is_none() {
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
