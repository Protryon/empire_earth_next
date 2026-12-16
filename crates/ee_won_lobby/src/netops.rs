//! The lobby hosts' ops on the network objects, answered on their Rust objects in the game (R6 WONLobby round 28):
//! what LanLogicHost.cpp's cases did on an op, a socket op, a queue socket or a `ByteBuffer` (each the C++ shim of a
//! Rust object: ee_won_net cppnet.rs) is made here, so the C++ cases are gone. Answered only while the C++ classes'
//! table is bound (the game, from WONAPICore's creation on); a driver's scripted host answers them otherwise.

use std::ffi::c_void;
use std::ptr::null_mut;

use ee_won_net::cppcore::EeWonCoreSocketOp;
use ee_won_net::cppnet as net;
use ee_won_net::ipobj::EeWonIpAddr;

use crate::lobbyhost::EeWonLobbyOp as Op;

/// `LanMessageOf(buffer, bytes, length)`: the buffer, or a new one of the bytes (held until the scope's end), or none.
struct Message {
    buffer: *mut c_void,
    own: bool,
}
impl Message {
    fn of(buffer: *mut c_void, bytes: isize, length: isize) -> Message {
        if !buffer.is_null() {
            return Message { buffer, own: false };
        }
        if bytes == 0 {
            return Message { buffer: null_mut(), own: false };
        }
        // SAFETY: the host's contract: the bytes live for the call
        let b = unsafe { std::slice::from_raw_parts(bytes as *const u8, length as usize) };
        Message { buffer: net::new_bytes(b), own: true }
    }
}
impl Drop for Message {
    fn drop(&mut self) {
        if self.own {
            net::ref_release(self.buffer);
        }
    }
}

/// Appends a buffer's bytes to a take op's sink (`ee_won_lobby_sink`).
fn sink(to: *mut c_void, buffer: *mut c_void) {
    if let Some(bytes) = net::buffer_bytes(buffer) {
        if !to.is_null() && !bytes.is_empty() {
            // SAFETY: a take op's sink is the caller's `Vec<u8>`
            unsafe { (*(to as *mut Vec<u8>)).extend_from_slice(bytes) };
        }
    }
}

/// An address's subnet as the LAN logic compares it: the third and fourth bytes of its six-byte form (the fourth
/// times 256).
fn subnet(addr: &EeWonIpAddr) -> isize {
    let six = addr.six();
    (six[2] as u32 | (six[3] as u32) << 8) as isize
}

/// A new object with one reference for the caller.
fn held(o: *mut c_void) -> isize {
    net::ref_add(o);
    o as isize
}

/// The op's answer, or none for an op the host keeps (or an unbound table).
pub(crate) fn lobby_op(op: Op, a: *mut c_void, b: *mut c_void, c: isize, d: isize) -> Option<isize> {
    if !net::bound() {
        return None;
    }
    let r = match op {
        Op::RefHold => {
            net::ref_add(a);
            0
        }
        Op::RefRelease | Op::ClientRelease => {
            net::ref_release(a);
            0
        }
        Op::ClientHold => {
            net::ref_add(a);
            a as isize
        }
        Op::LanOpSocket => net::socketop_socket(a) as isize,
        // the LAN socket's client and time, the queue sockets' repeat ops, the new sockets, ops and timers and the
        // peer authentication's socket and permits (WONLobbyPrv.cpp's cases on the classes, Rust-made since R6 WON
        // round 53: ee_won_net netmade.rs)
        Op::LanSocketClient => net::lan_socket(a).map_or(0, |l| l.client() as isize),
        Op::LanSocketSetClient => {
            if let Some(l) = net::lan_socket(a) {
                l.set_client(b)
            }
            0
        }
        Op::LanSocketLastTime => net::lan_socket(a).map_or(0, |l| l.last_message_time() as i32 as isize),
        Op::LanSocketStamp => {
            if let Some(l) = net::lan_socket(a) {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
                l.set_last_message_time(now.map_or(0, |d| d.as_secs() as i64))
            }
            0
        }
        Op::LanPeerSubnet => subnet(&net::socket_dest_addr(a)),
        Op::LanLocalSubnet => subnet(&ee_won_net::ipobj::local_addr()),
        Op::LanBindLobbyPort => {
            let port = crate::lobbyprv::ee_won_lobbyprv_get(crate::lobbyprv::EeWonLobbyPrvField::LobbyPort) as u16;
            net::socket_bind_local(a, port) as isize
        }
        Op::LanTimerAlloc => held(net::new_op()),
        Op::GetCertNew => net::new_get_cert(a) as isize,
        Op::LanNewQueueSocket => {
            // SAFETY: the bound table (net::bound above)
            held(unsafe { ee_won_net::netmade::ee_won_netmade_queue_socket(1, false) })
        }
        Op::LanNewRecvMsg => held(net::new_socket_op(EeWonCoreSocketOp::RecvMsg, a, null_mut(), None, 0)),
        Op::LanArmAcceptOp => {
            net::queue_set_repeat_op(a, EeWonCoreSocketOp::Accept, 0);
            0
        }
        Op::LanArmRecvOp => {
            net::queue_set_repeat_op(a, EeWonCoreSocketOp::RecvMsg, 0);
            0
        }
        Op::LanArmDiscoveryOp => {
            net::queue_set_repeat_op(a, EeWonCoreSocketOp::RecvFrom, 1024);
            0
        }
        Op::PeerAuthSocket => net::hostop_socket(a) as isize,
        Op::PeerAuthPermits => {
            (net::hostop_num(a, ee_won_net::peerop::EE_WON_PEEROP_CLIENT_PERMITS, c as u32 as i64) != 0) as isize
        }
        Op::LanSocketClose => {
            net::queue_close(a, c as _);
            0
        }
        Op::LanSocketSend => {
            let m = Message::of(a, c, d);
            net::queue_op(b, net::new_socket_op(EeWonCoreSocketOp::SendMsg, null_mut(), m.buffer, None, 0), -1);
            0
        }
        Op::LanSendTo => {
            let m = Message::of(null_mut(), c, d);
            // SAFETY: the host's contract: `b` is a live address
            let to = unsafe { (b as *const EeWonIpAddr).as_ref() };
            net::queue_op(a, net::new_socket_op(EeWonCoreSocketOp::SendTo, null_mut(), m.buffer, to, 0), -1);
            0
        }
        Op::LanRecvOk => net::op_succeeded(a) as isize,
        // R6 WONLobby round 29: lobbyops.rs's
        Op::OpStatusOf => net::op_status(a) as isize,
        Op::OpSucceededOf => net::op_succeeded(a) as isize,
        Op::SocketListen => net::socket_listen(a, c as i32) as isize,
        Op::LanRecvMsgTake => {
            let m = net::socketop_message(a);
            sink(b, m);
            m as isize
        }
        Op::LanDiscoveryTake => {
            sink(b, net::socketop_received(a));
            0
        }
        Op::LanAcceptedSocket => match net::op_succeeded(a) {
            true => net::socketop_accepted(a) as isize,
            false => 0,
        },
        Op::LanOpOnSocket => (net::socketop_socket(a) == b && net::op_succeeded(a)) as isize,
        Op::LanRecvFromAddr => {
            if !b.is_null() {
                // SAFETY: the host's contract: `b` is a live address
                unsafe { *(b as *mut EeWonIpAddr) = net::socketop_address(a) };
            }
            0
        }
        Op::LanSocketKill => {
            net::socket_kill(a);
            0
        }
        Op::LanTimerKill => {
            net::op_kill(a, true);
            0
        }
        Op::LanRunTimer => {
            net::op_run_as_timer(a, c as u32);
            0
        }
        _ => return None,
    };
    Some(r)
}

/// The saved game transfer's host ops on the network objects (EELobbyGameHost.cpp's), or none for the host's.
pub(crate) fn xfer_op(op: crate::eexfer::EeWonEeXferOp, a: isize) -> Option<isize> {
    use crate::eexfer::EeWonEeXferOp as X;
    if !net::bound() {
        return None;
    }
    let a = a as *mut c_void;
    let r = match op {
        X::Succeeded => net::op_succeeded(a) as isize,
        X::OpSocket => net::socketop_socket(a) as isize,
        X::AcceptedSocket => net::socketop_accepted(a) as isize,
        X::AddRef => {
            net::ref_add(a);
            0
        }
        X::Release => {
            net::ref_release(a);
            0
        }
        X::Kill => {
            net::socket_kill(a);
            0
        }
        X::Listen => net::socket_listen(a, 1000) as isize,
        _ => return None,
    };
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without the C++ classes' table (cargo, the drivers' stand-ins) every op is the host's.
    #[test]
    fn unbound_ops_are_the_hosts() {
        if net::bound() {
            return;
        }
        for op in [Op::RefHold, Op::LanSocketSend, Op::LanRecvOk, Op::LanRunTimer, Op::LanRecvFromAddr] {
            assert_eq!(lobby_op(op, 0x52 as *mut c_void, null_mut(), 0, 0), None);
        }
        use crate::eexfer::EeWonEeXferOp as X;
        for op in [X::Succeeded, X::OpSocket, X::AddRef, X::Kill, X::Listen] {
            assert_eq!(xfer_op(op, 0x52), None);
        }
    }

    /// The sink appends a buffer's bytes; none, an empty one or no sink appends nothing.
    #[test]
    fn a_message_without_bytes_or_buffer_is_none() {
        let m = Message::of(null_mut(), 0, 5);
        assert!(m.buffer.is_null() && !m.own);
        let mut v: Vec<u8> = vec![1];
        sink(&mut v as *mut Vec<u8> as *mut c_void, null_mut());
        assert_eq!(v, [1]);
    }
}
