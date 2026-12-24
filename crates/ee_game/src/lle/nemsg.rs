//! A network message (`NEMessage` and the game's `EEMessage`; were NEMessage.cpp and Network Engine.cpp, both gone) and
//! the calls the engine's server, client, message manager and queues make on one. An engine message's fields are in
//! netrecord.rs, a game message's in gamecpp's mrecord.rs.
//!
//! A message is a value. A clone is the same message held once more, and the last holder frees it. Whoever writes to
//! one that others hold gets a copy of its own: what a queue, a kept tick or a running body holds never changes.

use std::sync::Arc;

use super::netrecord::EngineMessage;
use crate::gamecpp::mrecord::{self, GameMessage};
use ee_net::net::message_io::MessageIo;
use ee_sim::ids::NetSlot;
use ee_sim::message_ids::{EngineMessageKind, MessageKind};
use ee_sim::netmsg::schema::MsgClass;
use ee_sim::netmsg::{engine, records};

#[derive(Clone)]
pub struct NetMessage(Arc<Body>);

#[derive(Clone)]
enum Body {
    Engine(EngineMessage),
    Game(GameMessage),
}

impl From<EngineMessage> for NetMessage {
    fn from(message: EngineMessage) -> Self {
        Self(Arc::new(Body::Engine(message)))
    }
}

impl From<GameMessage> for NetMessage {
    fn from(message: GameMessage) -> Self {
        Self(Arc::new(Body::Game(message)))
    }
}

impl std::fmt::Debug for NetMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NetMessage({:#x} {})", message_type(self).byte(), label(self))
    }
}

impl NetMessage {
    pub(super) fn engine(&self) -> &EngineMessage {
        match &*self.0 {
            Body::Engine(message) => message,
            Body::Game(_) => panic!("{self:?} is no engine message"),
        }
    }

    pub(super) fn engine_mut(&mut self) -> &mut EngineMessage {
        match Arc::make_mut(&mut self.0) {
            Body::Engine(message) => message,
            Body::Game(_) => panic!("a game message is no engine message"),
        }
    }

    pub(crate) fn game(&self) -> &GameMessage {
        match &*self.0 {
            Body::Game(message) => message,
            Body::Engine(_) => panic!("{self:?} is no game message"),
        }
    }

    pub(crate) fn game_mut(&mut self) -> &mut GameMessage {
        match Arc::make_mut(&mut self.0) {
            Body::Game(message) => message,
            Body::Engine(_) => panic!("an engine message is no game message"),
        }
    }

    fn header(&self) -> &MessageHeader {
        match &*self.0 {
            Body::Engine(message) => &message.header,
            Body::Game(message) => &message.header,
        }
    }

    fn header_mut(&mut self) -> &mut MessageHeader {
        match Arc::make_mut(&mut self.0) {
            Body::Engine(message) => &mut message.header,
            Body::Game(message) => &mut message.header,
        }
    }
}

/// What the tests ask of a message's holders.
#[cfg(test)]
impl NetMessage {
    pub(crate) fn holders(&self) -> usize {
        Arc::strong_count(&self.0)
    }

    pub(crate) fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Whether it is still held, asked after its own holder is gone.
    pub(crate) fn watch(&self) -> impl Fn() -> bool {
        let watched = Arc::downgrade(&self.0);
        move || watched.strong_count() != 0
    }
}

/// Construct an engine message from the caller's fixed fields.
pub fn make_fixed(kind: EngineMessageKind, values: &[u32]) -> NetMessage {
    let v: Vec<_> = values.iter().copied().map(i64::from).collect();
    super::netrecord::new_filled(kind, &v, &[])
}

/// Slot addressing for both kinds of message. Reserved comes first on the wire.
#[derive(Clone)]
pub(crate) struct MessageHeader {
    pub(crate) for_specific_slot: u8,
    pub(crate) originating_slot: u8,
    pub(crate) reserved: u8,
}

impl MessageHeader {
    pub(crate) fn new() -> Self {
        Self { for_specific_slot: NetSlot::to_wire(None), originating_slot: NetSlot::to_wire(None), reserved: 0 }
    }

    /// What a received message's header says beside its type.
    pub(crate) fn import([reserved, _, for_specific_slot, originating_slot]: [u8; 4]) -> Self {
        Self { for_specific_slot, originating_slot, reserved }
    }

    pub(crate) fn wire(&self, kind: MessageKind) -> [u8; 4] {
        [self.reserved, kind.byte(), self.for_specific_slot, self.originating_slot]
    }
}

/// `GetType()`.
pub fn message_type(m: &NetMessage) -> MessageKind {
    match &*m.0 {
        Body::Engine(message) => message.kind.into(),
        Body::Game(message) => message.kind.into(),
    }
}

/// The machine that runs the message, none when all do (`GetForSpecificSlot()`).
pub fn for_specific_slot(m: &NetMessage) -> Option<NetSlot> {
    NetSlot::from_wire(m.header().for_specific_slot)
}

/// The machine that sent the message (`GetOriginatingSlot()`).
pub fn originating_slot(m: &NetMessage) -> Option<NetSlot> {
    NetSlot::from_wire(m.header().originating_slot)
}

/// `SetOriginatingSlot(slot)`.
pub fn set_originating_slot(m: &mut NetMessage, slot: Option<NetSlot>) {
    m.header_mut().originating_slot = NetSlot::to_wire(slot);
}

/// `SetForSpecificSlot(slot)`: `None` for every machine.
pub(crate) fn set_for_specific_slot(m: &mut NetMessage, slot: Option<NetSlot>) {
    m.header_mut().for_specific_slot = NetSlot::to_wire(slot);
}

/// The message came over the connection of `client`: what it says itself of its sender and of who runs it is not read.
pub(crate) fn set_from_client(m: &mut NetMessage, client: NetSlot) {
    let runs = ee_sim::netmsg::session::client_destination(message_type(m));
    let header = m.header_mut();
    header.originating_slot = client.raw();
    header.for_specific_slot = NetSlot::to_wire(runs);
}

/// `EEGameMessageCast(m) != NULL`: a game type's message (an `EEMRecord`).
pub fn is_game(m: &NetMessage) -> bool {
    matches!(&*m.0, Body::Game(_))
}

/// Whether a message may be sent: a game message only while the local player plays or when its type allows it,
/// any other message always.
pub fn is_available_to_send(m: &NetMessage, session: &ee_sim::world::game_hooks::SharedWorld) -> bool {
    !is_game(m) || !session.local_player_out.load(std::sync::atomic::Ordering::Acquire) || mrecord::can_send_when_out(m)
}

/// `GetCanSendWhilePaused()`: the type's flag.
pub fn can_send_while_paused(m: &NetMessage) -> bool {
    match message_type(m) {
        MessageKind::Engine(kind) => engine::info(kind).while_paused,
        MessageKind::Game(kind) => records::info(kind).sending.while_paused,
    }
}

/// `GetCountsTowardsPlayerInputThrottle()`: an engine type's flag; every game message counts.
pub fn counts_towards_throttle(m: &NetMessage) -> bool {
    match message_type(m) {
        MessageKind::Engine(kind) => engine::info(kind).throttled,
        MessageKind::Game(_) => true,
    }
}

/// `GetSendToAllAndWaitMessageID(out)`.
pub fn s2aw_id(m: &NetMessage) -> Option<u32> {
    if is_game(m) {
        mrecord::wait_id(m)
    } else {
        super::netrecord::s2aw_id(m)
    }
}

/// `SetSendToAllAndWaitMessageID(id)`.
pub fn set_s2aw_id(m: &mut NetMessage, id: u32) {
    if is_game(m) {
        mrecord::set_wait_id(m, id)
    } else {
        super::netrecord::set_s2aw_id(m, id)
    }
}

/// `IsResponse(other)`.
pub fn is_response(m: &NetMessage, other: &NetMessage) -> bool {
    if is_game(m) {
        mrecord::is_response(m, other)
    } else {
        super::netrecord::is_response(m, other)
    }
}

/// `ExportSize()`.
pub fn export_size(m: &NetMessage) -> u32 {
    if is_game(m) {
        mrecord::export_size(m)
    } else {
        super::netrecord::export_size(m)
    }
}

fn with_outgoing<R>(m: &NetMessage, run: impl FnOnce(&MsgClass, &ee_sim::netmsg::ffi::Outgoing<'_>) -> R) -> R {
    if is_game(m) {
        mrecord::with_outgoing(m, run)
    } else {
        super::netrecord::with_outgoing(m, true, run)
    }
}

/// `GetMessageLabel()`: the type's label.
pub fn label(m: &NetMessage) -> &'static str {
    match message_type(m) {
        MessageKind::Engine(kind) => engine::info(kind).label,
        MessageKind::Game(kind) => records::info(kind).label,
    }
}

/// `Execute()`: an engine record has no body; a game record runs its type's
/// ([`crate::gamecpp::mrecord::execute`], unframed).
pub fn execute(
    owner: &'static crate::sim_world::WorldCell,
    m: &NetMessage,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    if is_game(m) {
        mrecord::execute(owner, m, mrecord::Framing::Raw, shared, sim_world);
    }
}

/// The type of a received message, `None` when the byte names none that [`convert_memory`] can build.
pub(super) fn received_kind(byte: u8) -> Option<MessageKind> {
    MessageKind::from_byte(byte).filter(|kind| kind.game().is_none_or(|kind| kind.is_received()))
}

/// Select the factory from the type byte within the received packet. None: the type names no message, or the bytes are
/// not one.
pub fn convert_memory(data: &[u8], recording: Option<&ee_sim::app::capture::Recording>) -> Option<NetMessage> {
    // The type byte is the sender's: a type that names no message is dropped, not a fault in this process.
    match received_kind(*data.get(1)?)? {
        MessageKind::Engine(kind) => super::netrecord::build(kind, data, recording),
        MessageKind::Game(kind) => {
            let message = mrecord::new_record_from(kind, data)?;
            if let Some(recording) = recording {
                crate::gamecpp::msg_capture::record_import(recording, &message, data, false);
            }
            Some(message)
        }
    }
}

/// `NEMRecord::Value(i)` of an engine message.
pub(crate) fn value(m: &NetMessage, i: u32) -> usize {
    super::netrecord::value(m, i)
}

/// `AddPlayerInput(input)`: whether it had room.
pub(crate) fn add_input(m: &mut NetMessage, input: &NetMessage) -> bool {
    super::netrecord::add_player_input(m, input)
}

/// The client's and the server's messages; their clocks, events and threads are the engine's own.
pub(crate) fn message_io(recording: Arc<ee_sim::app::capture::Recording>) -> MessageIo<NetMessage> {
    MessageIo {
        export: export_msg_bytes,
        export_size,
        import: Box::new(move |data| convert_memory(data, Some(&recording))),
        make_fixed,
        wait_id: s2aw_id,
        player_input: super::netrecord::player_input,
    }
}

/// The response of a kind (tick, pause, unpause) to the server's message `sent`, from the server's slot: the tick's
/// carries the server's physics counts.
pub(crate) fn new_response(
    server: crate::gamecpp::session_objs::SessionId,
    kind: EngineMessageKind,
    sent: &NetMessage,
) -> NetMessage {
    // the sent message's first member: the tick's tick, the pause's or unpause's unique ID
    let sent = value(sent, 0) as u32;
    let mut response = if kind == EngineMessageKind::CommunicationsTick {
        let comms = crate::gamecpp::session_objs::handles(server);
        let values = [comms.cts_processed(), sent, comms.average_physics_update() as u16 as u32];
        make_fixed(EngineMessageKind::CommunicationsTickResponse, &values)
    } else {
        let answer = if kind == EngineMessageKind::UnpauseGame {
            EngineMessageKind::UnpauseGameResponse
        } else {
            EngineMessageKind::PauseGameResponse
        };
        make_fixed(answer, &[sent])
    };
    set_originating_slot(&mut response, Some(NetSlot::Host));
    response
}

/// Rust callers keep the encoded vector and never transfer it to the send queue.
pub fn export_msg_bytes(msg: &NetMessage) -> Vec<u8> {
    with_outgoing(msg, |class, m| {
        let mut bytes = vec![0; ee_sim::netmsg::ffi::export_size(class, m) as usize];
        let used = ee_sim::netmsg::ffi::export(class, m, &mut bytes);
        bytes.truncate(used as usize);
        bytes
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_net::net::message_io::QueueAdapter;
    use ee_net::net::qhost::QHost;

    fn queue() -> QueueAdapter<NetMessage> {
        QueueAdapter { io: message_io(Default::default()) }
    }

    /// What the message says of its sender and of who runs it does not count, alone or inside the answer to a tick.
    #[test]
    fn a_client_s_message_names_neither_its_sender_nor_who_runs_it() {
        use ee_sim::message_ids::GameMessageKind as Game;
        let every = NetSlot::to_wire(None);
        let host = NetSlot::to_wire(Some(NetSlot::Host));
        let kinds: [(MessageKind, u8); 6] = [
            (Game::PathTo.into(), every),
            (Game::InGameChat.into(), every),
            (EngineMessageKind::ClientRequestPause.into(), every),
            (Game::CivUpgradesRequested.into(), host),
            (Game::LoadMainScreenResponse.into(), host),
            (Game::LoadOrSaveGameResponse.into(), host),
        ];
        for (kind, runs) in kinds {
            for named in [0xfe, 0xff, 0, 1, 5].map(NetSlot::from_wire) {
                // (the engine's own request to pause, and the game's messages)
                let mut m = match kind {
                    MessageKind::Engine(kind) => (queue().io.make_fixed)(kind, &[]),
                    MessageKind::Game(kind) => mrecord::new_record(kind, &[]),
                };
                set_originating_slot(&mut m, named);
                set_for_specific_slot(&mut m, named);
                set_from_client(&mut m, NetSlot::Client(2));
                let slots = [originating_slot(&m), for_specific_slot(&m)].map(NetSlot::to_wire);
                assert_eq!(slots, [2, runs], "{kind:?}");
            }
        }
    }

    #[test]
    fn import_queue_keeps_only_its_session_recording_until_drop() {
        let session = Arc::new(ee_sim::world::game_hooks::SharedWorld::default());
        let recording = Arc::downgrade(&session.recording);
        let retired = Arc::downgrade(&session);
        let io = message_io(session.recording.clone());
        drop(session);
        assert!(retired.upgrade().is_none());
        assert!(recording.upgrade().is_some());
        assert!((io.import)(&[]).is_none());
        drop(io);
        assert!(recording.upgrade().is_none());
    }

    #[test]
    fn an_exported_message_imports_as_a_new_one() {
        let q = queue();
        let original = (q.io.make_fixed)(EngineMessageKind::AddPlayerResponse, &[]);
        let wire = (q.io.export)(&original);
        assert_eq!(wire, [0, 0x21, 0xff, 0xff]);
        assert_eq!(q.msg_export_size(&original), wire.len() as u32);
        assert!(q.msg_from_bytes(&[]).is_none());
        let copy = q.msg_from_bytes(&wire).expect("a message");
        assert!(!copy.is_same(&original));
        assert_eq!((q.io.export)(&copy), wire);
    }

    /// The server keeps a tick to send it again, and gives its inputs to the physics' queue at the same time.
    #[test]
    fn who_writes_to_a_held_message_gets_its_own() {
        let mut first = make_fixed(EngineMessageKind::ClientRequestPause, &[]);
        let held = first.clone();
        assert!(held.is_same(&first));
        let sender = NetSlot::from_wire(3);
        set_originating_slot(&mut first, sender);
        assert_eq!((originating_slot(&first), originating_slot(&held)), (sender, None));
        let still_held = held.watch();
        drop(held);
        assert!(!still_held());
    }
}
