//! What arrives from another machine: the lockstep's messages, the TCP plug-in's datagrams, the LAN discovery, and a
//! recorded session (messages from a file).

use ee_net::lobby::discovery::wire::Message;
use ee_net::net::qhost::{Delivery, FileAccess, Msg, QHost, ThreadBody, Wait};
use ee_net::net::recplay::RecPlay;
use ee_net::net::NetError;
use ee_net_tcp::cipher::Cipher;
use ee_net_tcp::host::{Adapter, Event, Host, Sock, SocketError, SocketResult};
use ee_net_tcp::{Connection, Server, Tcp};
use ee_sim::netmsg::bodies::{AcceptedCommand, AcceptedSelection, AcceptedUnload};
use ee_sim::netmsg::classes::CLASSES;
use ee_sim::netmsg::engine::{EE_NETMSG_ENGINE_BASE, ENGINE_CLASSES};
use ee_sim::netmsg::ffi::{self, Imported, Incoming, Member, Outgoing};
use ee_sim::netmsg::records::EE_NETMSG_RECORD_BYTES;
use ee_sim::netmsg::schema::{Kind, MsgClass};
use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::{Arc, Mutex};

/// The class ids and layouts of all messages, the game's then the engine's.
pub fn classes() -> impl Iterator<Item = (u32, &'static MsgClass)> {
    let game = CLASSES.iter().enumerate().map(|(i, c)| (i as u32, c));
    game.chain(ENGINE_CLASSES.iter().enumerate().map(|(i, c)| (EE_NETMSG_ENGINE_BASE + i as u32, c)))
}

/// An import's members as the export takes them; None for a class whose import reads fewer than it writes, and for
/// nested inputs (the packet factory makes those).
fn outgoing<'a>(class: &MsgClass, imported: &Imported<'a>, data: &'a [u8]) -> Option<Outgoing<'a>> {
    if class.import_fields != class.fields.len() {
        return None;
    }
    let mut members = Vec::new();
    for (field, member) in class.fields.iter().zip(&imported.members) {
        members.push(match (field.kind, *member) {
            (_, Incoming::Fixed(bytes)) => Member::Fixed(bytes),
            // the wire's length counts a two-byte terminator
            (_, Incoming::Str { offset, len }) => Member::Str(&data[offset + 4..][..len.checked_sub(2)?]),
            (Kind::Records8(size) | Kind::Records32(size), Incoming::Records { offset, count }) => {
                Member::Records { size, bytes: &data[offset..][..count * size as usize] }
            }
            (_, Incoming::Blob { bytes, .. }) => Member::Blob(bytes),
            _ => return None,
        });
    }
    Some(Outgoing { header: imported.header, members })
}

/// Any received message by its type byte: the spans lie in the packet, and what was read exports to the same message.
pub fn netmsg(data: &[u8]) {
    let Some(&kind) = data.get(1) else { return };
    let id = ffi::ee_netmsg_class_of_type(kind);
    if id == u32::MAX {
        return;
    }
    let Ok(imported) = ffi::try_import(id, data) else { return };
    let class = classes().find(|c| c.0 == id).expect("a listed class").1;
    let Some(message) = outgoing(class, &imported, data) else { return };
    let mut out = vec![0; ffi::export_size(id, &message) as usize];
    let written = ffi::export(id, &message, &mut out) as usize;
    assert_eq!(written, out.len(), "{}: the export's size", class.name);
    let again = ffi::try_import(id, out.as_slice()).expect("an exported message reads back");
    let back = outgoing(class, &again, &out).expect("the same members");
    assert_eq!(format!("{message:?}"), format!("{back:?}"), "{}: a second trip", class.name);
}

/// The game's own factory over a received packet: message objects in the record tables, nested inputs included.
pub fn packet_factory(data: &[u8]) {
    // the two factories `ee_game::lle::nemsg::convert_memory` picks from, by the same type byte
    let message = match data.get(1) {
        Some(0x20..=0x3a) => ee_game::lle::netrecord::build(data, None),
        Some(0x41..=0xfd) => ee_game::gamecpp::msg_objs::ee_gamecpp_msg_build(data),
        _ => 0,
    };
    if message != 0 {
        let bytes = ee_game::lle::nemsg::export_msg_bytes(message);
        assert_eq!(bytes.len(), ee_game::lle::nemsg::export_size(message) as usize, "the export's size");
        ee_game::lle::nemsg::release(message);
    }
}

/// The box selection's packed unit list: any buffer unpacks, and a packed list unpacks to the ids packed.
pub fn unit_lists(data: &[u8]) {
    let Some((&size, rest)) = data.split_first() else { return };
    let mut buffer = [0u8; 256];
    let n = rest.len().min(buffer.len());
    buffer[..n].copy_from_slice(&rest[..n]);
    let mut ids = [0i32; 256];
    ffi::ee_netmsg_decompress_units(&buffer, size, &mut ids);

    let owner = u32::from(size % 16);
    let units: Vec<u32> = rest
        .as_chunks::<3>()
        .0
        .iter()
        .take(ee_sim::netmsg::units::MAX_IDS)
        .map(|c| owner << 24 | u32::from_le_bytes([c[0], c[1], c[2], 0]))
        .collect();
    let mut packed = [0u8; 256];
    let used = ffi::ee_netmsg_compress_units(&units, owner, &mut packed);
    let count = ffi::ee_netmsg_decompress_units(&packed, used, &mut ids);
    let mut want: Vec<i32> = units.iter().map(|&u| u as i32).collect();
    let mut got = ids[..count.min(ids.len())].to_vec();
    want.sort_unstable();
    got.sort_unstable();
    assert_eq!(got, want, "a packed unit list");
}

/// A queued command's members, read again when it runs: `[slot][type][the 64 bytes of its record][list]`.
pub fn commands(data: &[u8]) {
    let Some((&[slot, kind, ref record @ ..], list)) = data.split_first_chunk::<{ 2 + EE_NETMSG_RECORD_BYTES }>()
    else {
        return;
    };
    let record: &[u8; EE_NETMSG_RECORD_BYTES] = record;
    let _ = AcceptedCommand::decode(slot, kind, &mut { *record });
    let _ = AcceptedUnload::decode(kind, &mut { *record });
    for executing in [false, true] {
        let _ = AcceptedSelection::decode(slot, kind, &mut { *record }, list, executing);
    }
}

/// Datagrams to feed the plug-in: `[sender][length, u16 little-endian][bytes]`, repeated.
struct Wire(Mutex<VecDeque<(Vec<u8>, SocketAddrV4)>>);

impl Wire {
    fn new(mut data: &[u8]) -> Self {
        let mut packets = VecDeque::new();
        while let Some((&[sender, low, high], rest)) = data.split_first_chunk() {
            let length = usize::from(u16::from_le_bytes([low, high])).min(rest.len());
            let (packet, tail) = rest.split_at(length);
            let port = if sender == 0 { 0 } else { 33334 };
            packets.push_back((packet.to_vec(), SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, sender), port)));
            data = tail;
        }
        Wire(Mutex::new(packets))
    }
}

impl Host for Wire {
    fn startup(&self) -> SocketResult {
        Ok(())
    }
    fn cleanup(&self) -> SocketResult {
        Ok(())
    }
    fn open(&self) -> SocketResult<Sock> {
        Ok(1)
    }
    fn close(&self, _: Sock) -> SocketResult {
        Ok(())
    }
    fn bind(&self, _: Sock, _: SocketAddrV4) -> SocketResult {
        Ok(())
    }
    fn connect(&self, _: Sock, _: SocketAddrV4) -> SocketResult {
        Ok(())
    }
    fn local_address(&self, _: Sock) -> SocketResult<SocketAddrV4> {
        Ok(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 33334))
    }
    fn set_non_blocking(&self, _: Sock, _: bool) -> SocketResult {
        Ok(())
    }
    fn set_broadcast(&self, _: Sock, _: bool) -> SocketResult {
        Ok(())
    }
    fn send_to(&self, _: Sock, data: &[u8], _: SocketAddrV4) -> SocketResult<usize> {
        Ok(data.len())
    }
    fn recv_from(&self, _: Sock, data: &mut [u8]) -> SocketResult<(usize, SocketAddrV4)> {
        let (packet, from) = self.0.lock().unwrap().pop_front().ok_or(SocketError::WouldBlock)?;
        let n = packet.len().min(data.len());
        data[..n].copy_from_slice(&packet[..n]);
        Ok((n, from))
    }
    fn select_event(&self, _: Sock, _: &Event) -> SocketResult {
        Ok(())
    }
    fn host_name(&self) -> Option<Vec<u8>> {
        Some(b"host".to_vec())
    }
    fn resolve_ipv4(&self, _: &[u8]) -> Vec<Ipv4Addr> {
        vec![Ipv4Addr::LOCALHOST]
    }
    fn reverse_lookup(&self, _: Ipv4Addr) -> Option<Vec<u8>> {
        None
    }
    fn parse_ipv4(&self, text: &[u8]) -> Option<Ipv4Addr> {
        ee_net_tcp::host::parse_ipv4(text)
    }
    fn adapters(&self, _: u32) -> Vec<Adapter> {
        Vec::new()
    }
    fn sleep_ms(&self, _: u32) {}
    fn time_ms(&self) -> u32 {
        0
    }
    fn port_offset(&self) -> i32 {
        0
    }
    fn collect_datagrams(&self, socket: Sock, _: u32, on_datagram: &mut dyn FnMut(&mut [u8], SocketAddrV4)) {
        let mut buffer = [0u8; 0x200];
        while let Ok((n, from)) = self.recv_from(socket, &mut buffer) {
            if n > 0 {
                on_datagram(&mut buffer[..n], from);
            }
        }
    }
}

/// Datagrams from any sender through the plug-in's three readers: a host's, a client's and the game search.
pub fn tcp_datagrams(data: &[u8]) {
    let host = SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 1), 33334);
    let mut server = Server::new(b"game", b"10.0.0.9", false, true);
    server.datagram = Some(1);
    let mut buffer = [0u8; 0x200];

    let tcp = Tcp::new(Wire::new(data));
    while !tcp.host.0.lock().unwrap().is_empty() {
        if let Ok((received, index)) = tcp.receive_from(&server, &mut buffer) {
            assert!(received <= buffer.len());
            assert!(received == 0 || server.client(index).is_some());
        }
    }
    let tcp = Tcp::new(Wire::new(data));
    let connection = Connection { socket: 1, address: host };
    while !tcp.host.0.lock().unwrap().is_empty() {
        let _ = tcp.receive(&connection, &mut buffer);
    }
    let tcp = Tcp::new(Wire::new(data));
    let _ = tcp.query_games(b"game");
    for i in 0..tcp.detected_game_count() {
        assert!(tcp.detected_game(i).is_some());
    }

    // the datagrams' cipher is its own inverse
    if let Some((&key, text)) = data.split_first() {
        let mut cipher = Cipher::new();
        cipher.fill_key_buffer();
        let mut twice = text.to_vec();
        cipher.apply(&mut twice, key);
        cipher.apply(&mut twice, key);
        assert_eq!(twice, text, "the cipher applied twice");
    }
}

/// A LAN discovery datagram: what decodes encodes to the same message, or no longer fits one datagram.
pub fn discovery(data: &[u8]) {
    let Ok(message) = Message::decode(data) else { return };
    if let Ok(bytes) = message.encode() {
        assert_eq!(Message::decode(&bytes).as_ref(), Ok(&message), "a second trip");
    }
}

/// The engine around the recorder's playback, over a file's bytes. Every message is 2; nothing keeps them.
struct Engine(Mutex<VecDeque<u8>>);

impl QHost for Engine {
    type Event = ();
    type Thread = ();
    type File = ();
    fn time(&self) -> u32 {
        // never behind a recording's times: no delays
        u32::MAX / 2
    }
    fn verify(&self, unit: u32, line: u32) {
        // the game's `error_verify` ends the process here
        panic!("verify {unit}:{line} (the game ends the process)");
    }
    fn fpu_start(&self) {}
    fn fpu_check(&self) {}
    fn event_new(&self) {}
    fn event_free(&self, (): &()) {}
    fn event_set(&self, (): &()) {}
    fn event_clear(&self, (): &()) {}
    fn event_wait(&self, (): &(), _: u32) -> Wait {
        Wait::Set
    }
    fn thread_new(&self, _: u32, _: ThreadBody) -> Option<()> {
        None
    }
    fn thread_name(&self, (): &(), _: &str) {}
    fn thread_free(&self, (): ()) {}
    fn msg_reference(&self, _: Msg) {}
    fn msg_dereference(&self, _: Msg) {}
    fn msg_export_size(&self, _: Msg) -> u32 {
        0
    }
    fn msg_export(&self, _: Msg, _: &mut [u8]) -> u32 {
        0
    }
    fn msg_from_bytes(&self, data: Option<&[u8]>) -> Msg {
        data.map_or(0, |d| usize::from(d.len() > 3) * 2)
    }
    fn deliver(&self, _: Delivery, _: Msg) {}
    fn send(&self, _: Msg) -> Result<(), NetError> {
        Ok(())
    }
    fn file_create(&self, (): ()) -> ee_base::fs::Result<()> {
        Ok(())
    }
    fn file_delete(&self, (): ()) -> ee_base::fs::Result<()> {
        Ok(())
    }
    fn file_open(&self, (): (), _: FileAccess) -> ee_base::fs::Result<()> {
        Ok(())
    }
    fn file_close(&self, (): ()) {}
    fn file_write(&self, (): (), _: &[u8]) -> ee_base::fs::Result<()> {
        Ok(())
    }
    fn file_write_u32(&self, (): (), _: u32) -> ee_base::fs::Result<()> {
        Ok(())
    }
    fn file_read_u32(&self, (): ()) -> ee_base::fs::Result<u32> {
        let mut bytes = [0; 4];
        if self.file_read((), &mut bytes)? < bytes.len() {
            return Err(ee_base::fs::Error::EndOfFile);
        }
        Ok(u32::from_le_bytes(bytes))
    }
    fn file_read(&self, (): (), out: &mut [u8]) -> ee_base::fs::Result<usize> {
        let mut file = self.0.lock().unwrap();
        let read = out.len().min(file.len());
        for (byte, value) in out.iter_mut().zip(file.drain(..read)) {
            *byte = value;
        }
        Ok(read)
    }
}

/// A recorded session's file: a start time, then `[time][size][message]` until its end.
pub fn recording(data: &[u8]) {
    let recorder = Arc::new(RecPlay::new(Engine(Mutex::new(data.iter().copied().collect()))));
    recorder.playback_mode_file(());
    recorder.playback_thread();
}
