//! A network message (`NEMessage` and the game's `EEMessage`; were NEMessage.cpp and Network Engine.cpp, both gone) and
//! the calls the engine's server, client, message manager and queues make on one. An engine message's fields are in
//! netrecord.rs, a game message's in gamecpp's mrecord.rs.
//!
//! A message is a value. A clone is the same message held once more, and the last holder frees it. Whoever writes to
//! one that others hold gets a copy of its own: what a queue, a kept tick or a running body holds never changes.

use std::sync::Arc;

use super::netrecord::EngineMessage;
use crate::gamecpp::mrecord::GameMessage;
use ee_net::msgid::NEMessageID;
use ee_net::net::ffi::MessageIo;
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_sim::ids::NetSlot;
use ee_sim::netmsg::ffi::{ee_netmsg_message_kind, EE_NETMSG_KIND_ENGINE, EE_NETMSG_KIND_GAME};
use ee_sim::netmsg::ne_records::{ee_netmsg_ne_type, EE_NETMSG_NE_PAUSED, EE_NETMSG_NE_THROTTLE};
use ee_sim::netmsg::records::{ee_netmsg_record_flags, EE_NETMSG_RECORD_PAUSED};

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
        write!(f, "NetMessage({:#x} {})", message_type(self), label(self))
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
pub fn make_fixed(message_type: u8, values: &[u32]) -> NetMessage {
    let v: Vec<_> = values.iter().copied().map(i64::from).collect();
    super::netrecord::new_filled(message_type, &v, &[])
}

/// Slot addressing for both kinds of message. Reserved comes first on the wire.
#[derive(Clone)]
pub(crate) struct MessageHeader {
    pub(crate) message_type: u8,
    pub(crate) for_specific_slot: u8,
    pub(crate) originating_slot: u8,
    pub(crate) reserved: u8,
}

impl MessageHeader {
    pub(crate) fn new(message_type: u8) -> Self {
        Self { message_type, for_specific_slot: 0xff, originating_slot: 0xff, reserved: 0 }
    }

    pub(crate) fn import(&mut self, bytes: [u8; 4]) {
        [self.reserved, self.message_type, self.for_specific_slot, self.originating_slot] = bytes;
    }

    pub(crate) fn wire(&self) -> [u8; 4] {
        [self.reserved, self.message_type, self.for_specific_slot, self.originating_slot]
    }
}

/// `GetType()`.
pub fn message_type(m: &NetMessage) -> u8 {
    m.header().message_type
}

/// The machine that runs the message, none when all do (`GetForSpecificSlot()`).
pub fn for_specific_slot(m: &NetMessage) -> Option<NetSlot> {
    NetSlot::from_wire(m.header().for_specific_slot)
}

/// The machine that sent the message (`GetOriginatingSlot()`).
pub fn originating_slot(m: &NetMessage) -> Option<NetSlot> {
    NetSlot::from_wire(m.header().originating_slot)
}

fn kind(m: &NetMessage) -> u8 {
    ee_netmsg_message_kind(message_type(m))
}

/// `SetOriginatingSlot(slot)`.
pub fn set_originating_slot(m: &mut NetMessage, slot: Option<NetSlot>) {
    m.header_mut().originating_slot = NetSlot::to_wire(slot);
}

/// `SetOriginatingSlot(slot)` (`originating`) or `SetForSpecificSlot(slot)`, for the network engine: with its number.
pub(crate) fn set_slot(m: &mut NetMessage, originating: bool, slot: u8) {
    if originating {
        m.header_mut().originating_slot = slot;
    } else {
        m.header_mut().for_specific_slot = slot;
    }
}

/// The message came over the connection `slot`: what it says itself of its sender and of who runs it is not read.
pub(crate) fn set_from_client(m: &mut NetMessage, slot: u8) {
    let header = m.header_mut();
    header.originating_slot = slot;
    header.for_specific_slot = NetSlot::to_wire(ee_sim::netmsg::session::client_destination(header.message_type));
}

/// `EEGameMessageCast(m) != NULL`: a game type's message (an `EEMRecord`).
pub fn is_game(m: &NetMessage) -> bool {
    kind(m) == EE_NETMSG_KIND_GAME
}

/// Whether a message may be sent: a game message only while the local player plays or when its type allows it,
/// any other message always.
pub fn is_available_to_send(m: &NetMessage, session: &ee_sim::world::game_hooks::SharedWorld) -> bool {
    if kind(m) != EE_NETMSG_KIND_GAME {
        return true;
    }
    !session.local_player_out.load(std::sync::atomic::Ordering::Acquire)
        || crate::gamecpp::mrecord::can_send_when_out(m)
}

/// `GetCanSendWhilePaused()`: the type's flag (`NEMRecord`'s, `EEMRecord`'s), else `NEMessage`'s false.
pub fn can_send_while_paused(m: &NetMessage) -> bool {
    let t = message_type(m);
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => ee_netmsg_ne_type(t).flags & EE_NETMSG_NE_PAUSED != 0,
        EE_NETMSG_KIND_GAME => ee_netmsg_record_flags(t) & EE_NETMSG_RECORD_PAUSED != 0,
        _ => false,
    }
}

/// `GetCountsTowardsPlayerInputThrottle()`: `NEMRecord`'s flag, else `NEMessage`'s true.
pub fn counts_towards_throttle(m: &NetMessage) -> bool {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => ee_netmsg_ne_type(message_type(m)).flags & EE_NETMSG_NE_THROTTLE != 0,
        _ => true,
    }
}

/// `GetSendToAllAndWaitMessageID(out)`.
pub fn s2aw_id(m: &NetMessage) -> Option<u32> {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::s2aw_id(m),
        EE_NETMSG_KIND_GAME => crate::gamecpp::mrecord::wait_id(m),
        _ => None,
    }
}

/// `SetSendToAllAndWaitMessageID(id)`.
pub fn set_s2aw_id(m: &mut NetMessage, id: u32) {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::set_s2aw_id(m, id),
        EE_NETMSG_KIND_GAME => crate::gamecpp::mrecord::set_wait_id(m, id),
        _ => {}
    }
}

/// `IsResponse(other)`.
pub fn is_response(m: &NetMessage, other: &NetMessage) -> bool {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::is_response(m, other),
        EE_NETMSG_KIND_GAME => crate::gamecpp::mrecord::is_response(m, other),
        _ => false,
    }
}

/// `ExportSize()`.
pub fn export_size(m: &NetMessage) -> u32 {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::export_size(m),
        _ => crate::gamecpp::mrecord::export_size(m),
    }
}

fn with_outgoing<R>(m: &NetMessage, run: impl FnOnce(u32, &ee_sim::netmsg::ffi::Outgoing<'_>) -> R) -> R {
    if kind(m) == EE_NETMSG_KIND_ENGINE {
        super::netrecord::with_outgoing(m, true, run)
    } else {
        crate::gamecpp::mrecord::with_outgoing(m, run)
    }
}

/// `GetMessageLabel()`: the type's label (an engine record's or a game record's).
pub fn label(m: &NetMessage) -> &'static str {
    let t = message_type(m);
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => ee_netmsg_ne_type(t).label,
        _ => ee_sim::netmsg::records::ee_netmsg_record_label(t),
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
    if kind(m) == EE_NETMSG_KIND_ENGINE {
        return;
    }
    crate::gamecpp::mrecord::execute(owner, m, crate::gamecpp::mrecord::Framing::Raw, shared, sim_world)
}

/// Whether a type names a message that [`convert_memory`] can build.
pub(super) fn is_defined(kind: u8) -> bool {
    use ee_sim::netmsg::{
        ffi::ee_netmsg_class_of_type, ne_records::ee_netmsg_ne_type, records::ee_netmsg_record_class,
    };
    match kind {
        0x20..=0x3a => ee_netmsg_ne_type(kind).class_id != u32::MAX,
        0x41..=0xfd => {
            crate::gamecpp::msg_objs::builds_record(ee_netmsg_record_class(kind), ee_netmsg_class_of_type(kind))
        }
        _ => false,
    }
}

/// Select the factory from the type byte within the received packet. None: the type names no message, or the bytes are
/// not one.
pub(super) fn convert_memory(data: &[u8], recording: Option<&ee_sim::app::capture::Recording>) -> Option<NetMessage> {
    match data.get(1) {
        Some(0x20..=0x3a) => super::netrecord::build(data, recording),
        Some(0x41..=0xfd) => {
            let message = crate::gamecpp::msg_objs::ee_gamecpp_msg_build(data)?;
            if let Some(recording) = recording {
                crate::gamecpp::msg_capture::record_import(recording, &message, data, false);
            }
            Some(message)
        }
        _ => None,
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
pub(crate) fn new_response(server: crate::gamecpp::session_objs::SessionId, kind: u8, sent: &NetMessage) -> NetMessage {
    // the sent message's first member: the tick's tick, the pause's or unpause's unique ID
    let sent = value(sent, 0) as u32;
    let mut response = if kind == NEMessageID::kNetMessageCommunicationsTick as u8 {
        let comms = crate::gamecpp::session_objs::handles(server);
        let values = [
            comms.get(EeNetCommsField::CtsProcessed),
            sent,
            comms.get(EeNetCommsField::AveragePhysicsUpdateTime) as u16 as u32,
        ];
        make_fixed(NEMessageID::kNetMessageCommunicationsTickResponse as u8, &values)
    } else {
        let t = if kind == NEMessageID::kNetMessageUnPauseGame as u8 {
            NEMessageID::kNetMessageUnPauseGameResponse
        } else {
            NEMessageID::kNetMessagePauseGameResponse
        };
        make_fixed(t as u8, &[sent])
    };
    set_originating_slot(&mut response, Some(NetSlot::HOST));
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
    use ee_net::net::ffi::QueueAdapter;
    use ee_net::net::qhost::QHost;

    fn queue() -> QueueAdapter<NetMessage> {
        QueueAdapter { io: message_io(Default::default()) }
    }

    /// What the message says of its sender and of who runs it does not count, alone or inside the answer to a tick.
    #[test]
    fn a_client_s_message_names_neither_its_sender_nor_who_runs_it() {
        for (message_type, runs) in [(0x4d, 0xff), (0x7d, 0xff), (0x39, 0xff), (0x7e, 0xfe), (0x98, 0xfe), (0x9a, 0xfe)]
        {
            for named in [0xfe, 0xff, 0, 1, 5] {
                // (the engine's own request to pause, and the game's messages)
                let mut m = match message_type {
                    0x39 => (queue().io.make_fixed)(message_type, &[]),
                    _ => crate::gamecpp::mrecord::new_record(message_type, &[]),
                };
                set_slot(&mut m, true, named);
                set_slot(&mut m, false, named);
                set_from_client(&mut m, 2);
                let slots = [originating_slot(&m), for_specific_slot(&m)].map(NetSlot::to_wire);
                assert_eq!(slots, [2, runs], "{message_type:#x}");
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
        let original = (q.io.make_fixed)(0x21, &[]);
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
        let mut first = make_fixed(0x39, &[]);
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
