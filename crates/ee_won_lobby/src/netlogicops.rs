//! The Internet logics' host cases whose statements are Rust (R6 WON round 32): an op AccountLogic's, InitLogic's
//! and RoutingLogic's Rust objects (logics.rs, routelogic.rs) send to their C++ hosts (AccountLogic.cpp,
//! InitLogic.cpp, RoutingLogic.cpp) that was a run of C++ statements, with or without decisions between them, is
//! answered here in the game; each C++ statement is a one-statement case of the same host, sent through the same
//! dispatch. Reached only in the game (the logics while the network core is bound, RoutingLogic in its model mode):
//! the drivers' scripted hosts never reach it, so the logics' goldens see the ops as before. won_lobbyops_test runs
//! the deleted cases (as they were, tests/won/won_netlogic_orig.h) against these over one stand-in world.
//!
//! The objects a moved case held in a `SmartPtr` local are held references here (the new ops answer them with a
//! reference added; `Release` gives it back where the local died).

use crate::logics::EeWonLogicOp as Op;
use crate::resource::EeWonLobbyRes as Res;

use crate::lobbyconf::{self};

/// The calls out: the op through the same dispatch the moved op came by.
pub(crate) type Out<'a> = &'a dyn Fn(Op, isize, isize, isize, isize) -> isize;

/// [`logic_op`] in the game only: while the network core is bound (the game binds it with the lobby's WONAPICore,
/// before any logic exists; the drivers' scripted hosts never do).
pub(crate) fn game_logic_op(op: Op, a: isize, b: isize, c: isize, d: isize, out: Out) -> Option<isize> {
    if !ee_won_net::cppnet::bound() {
        return None;
    }
    // the compositions' calls out reach the private state's ops here too
    let out = |o: Op, a: isize, b: isize, c: isize, d: isize| prv_op(o, a, b, c).unwrap_or_else(|| out(o, a, b, c, d));
    prv_op(op, a, b, c).or_else(|| logic_op(op, a, b, c, d, &out))
}

/// The ping logic's reads and writes of a lobby game's members in the game (R6 WON lobby/net round 44; the
/// LobbyLogicHost.cpp cases `GM(a)->GetIsHost()` .. `SetPingReplied(true)`), while the network core is bound.
pub(crate) fn game_model_op(op: Op, a: isize, b: isize) -> Option<isize> {
    use crate::modelobj::{get, set, EeWonModelField as F};
    if !ee_won_net::cppnet::bound() {
        return None;
    }
    let flag = |f: F| (get(a, f) != 0) as isize;
    Some(match op {
        Op::GameIsHost => flag(F::GameIsHost),
        Op::GameInProgress => flag(F::GameInProgress),
        // `(long)MGet(GameType)`
        Op::GameType => get(a, F::GameType) as i32 as isize,
        Op::GameSetPing => {
            set(a, F::GamePing, b as u16 as isize);
            0
        }
        Op::GameSetPingReplied => {
            set(a, F::GamePingReplied, 1);
            0
        }
        Op::ConnectionSpeed => crate::persistobj::game_connection_speed(),
        // `GM(a)->IsPinging()`, `IsQueryingDetails()` (PingLogicHost's cases until R6 WON round 55)
        Op::GameIsPinging => crate::modelobj::call(a, crate::modelobj::EeWonModelCall::GamePinging, 0, 0, 0),
        Op::GameQueryingDetails => crate::modelobj::call(a, crate::modelobj::EeWonModelCall::GameQuerying, 0, 0, 0),
        _ => return None,
    })
}

/// [`prv_op`] in the game only (as [`game_logic_op`]).
pub(crate) fn game_prv_op(op: Op, a: isize, b: isize, c: isize) -> Option<isize> {
    if !ee_won_net::cppnet::bound() {
        return None;
    }
    prv_op(op, a, b, c)
}

/// The ops whose C++ cases were one call answered in Rust (R6 WON round 39; those cases are gone): InitLogic's on the
/// lobby's private state (LobbySetVersionStatus, LobbyResetFirewallTest, LobbySetBehindFirewall, LobbySetTOUTimes and
/// LobbyGetTOUTimes, the first four gone too: lobbyprv.rs), and the Account, Init and Ping hosts' references and op
/// reads over the network objects (cppnet.rs: the classes' table the game binds).
pub(crate) fn prv_op(op: Op, a: isize, _b: isize, _c: isize) -> Option<isize> {
    use ee_won_net::cppnet;

    let p = a as *mut std::ffi::c_void;
    match op {
        Op::AddRef => cppnet::ref_add(p),
        Op::Release => cppnet::ref_release(p),
        Op::OpStatus => return Some(cppnet::op_status(p) as isize),
        Op::OpKilled => return Some(cppnet::op_killed(p) as isize),
        // a ping op's members and their game (PingLogic.cpp's `Rec(a)`, `ee_won_pingop_call(Rec(a), Field, 5)`;
        // R6 WON round 40)
        Op::OpRecord | Op::OpGame => {
            // SAFETY: `a` is null or a live op (its `RefCount*`)
            let rec = unsafe { ee_won_net::udpops::ee_won_udp_body_of(p, ee_won_net::udpops::EE_WON_UDP_BODY_PING) };
            if op == Op::OpRecord {
                return Some(rec as isize);
            }
            // SAFETY: null or the op's live members
            let game =
                unsafe { crate::logics::ee_won_pingop_call(rec as *const _, crate::logics::EeWonPingOpCall::Field, 5) };
            return Some(game as isize);
        }
        _ => return None,
    }
    Some(0)
}

/// The op answered here (`None`: the host's).
pub(crate) fn logic_op(op: Op, _a: isize, _b: isize, _c: isize, _d: isize, out: Out) -> Option<isize> {
    let _on = |op: Op, x: isize| out(op, x, 0, 0, 0);
    let _res = |op: Op, x: Res, y: Res| out(op, x as isize, y as isize, 0, 0);
    let r = match op {
        // ---- the config's reads (lobbyconf.rs; the C++ cases until R6 WON lobby/net round 40)
        Op::NoPingInProgress => lobbyconf::current().is_some_and(|c| c.no_ping_in_progress) as isize,
        Op::PingCeiling => lobbyconf::current().map_or(5000, |c| c.ping_ceiling as isize),
        _ => return None,
    };
    Some(r)
}
