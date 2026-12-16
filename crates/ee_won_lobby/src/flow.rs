//! The lobby's game room flow and its start-up checks (StagingLogic.cpp's hosting, joining, leaving, ready and kick
//! flow; InitLogic.cpp's start-up checks): the decisions, over the state the C++ objects hold. The room messages
//! themselves are `staging`; the C++ keeps the game, the clients, the dialogs and their objects, the ops, the events,
//! the sounds and the drawing, and runs what these answer.

/// Where StagingLogic sends a room message: nowhere, handled by itself (the host), or handed to the network logic.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonStageRoute {
    Drop = 0,
    Local = 1,
    Net = 2,
    /// Handled locally and handed to the network logic too (the host's broadcast).
    LocalAndNet = 3,
}

/// `SendToCaptain`: the host handles its own, a joiner sends to the host.
pub(crate) fn send_to_captain(have_game: bool, i_am_captain: bool) -> EeWonStageRoute {
    match (have_game, i_am_captain) {
        (false, _) => EeWonStageRoute::Drop,
        (true, true) => EeWonStageRoute::Local,
        (true, false) => EeWonStageRoute::Net,
    }
}

/// `BroadcastToGame`: only the host, which handles it itself too.
pub fn broadcast(have_game: bool, i_am_captain: bool) -> EeWonStageRoute {
    if have_game && i_am_captain {
        EeWonStageRoute::LocalAndNet
    } else {
        EeWonStageRoute::Drop
    }
}

/// `SendToClient`: only the host.
pub(crate) fn send_to_client(have_game: bool, i_am_captain: bool) -> EeWonStageRoute {
    if have_game && i_am_captain {
        EeWonStageRoute::Net
    } else {
        EeWonStageRoute::Drop
    }
}

/// `HandlePlayerJoined` on a found client: a client without a player reads the announced one (0); one with a
/// player is announced again only by the host (1), and ignored elsewhere (2).
pub(crate) fn player_joined(has_player: bool, i_am_captain: bool) -> i32 {
    if !has_player {
        0
    } else if i_am_captain {
        1
    } else {
        2
    }
}

/// `HandlePlayerJoined`: a player who is not ready ends the remembered all-ready state.
pub(crate) fn joined_keeps_all_ready(last_all_ready: bool, ready: bool) -> bool {
    last_all_ready && ready
}

/// `SetGameInProgress`: only the host changes it, and only to another value.
pub(crate) fn sets_in_progress(have_game: bool, in_progress: bool, want: bool, i_am_captain: bool) -> bool {
    have_game && in_progress != want && i_am_captain
}

/// `ToggleReady`: the host tries to start the game (1); another player asks for the other ready flag (2, ready
/// in `want_ready`, when the game code allows readying: `CanReady` is asked only for ready); nothing without a
/// client or game (0).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EeWonToggleReady {
    pub action: i32,
    pub want_ready: bool,
    pub ask_can_ready: bool,
}

pub(crate) fn toggle_ready(
    have_client: bool,
    have_game: bool,
    i_am_captain: bool,
    i_am_ready: bool,
) -> EeWonToggleReady {
    if !have_client || !have_game {
        return EeWonToggleReady::default();
    }
    if i_am_captain {
        return EeWonToggleReady { action: 1, want_ready: false, ask_can_ready: false };
    }
    let want = !i_am_ready;
    EeWonToggleReady { action: 2, want_ready: want, ask_can_ready: want }
}

/// `HostGame`'s warning before the create-game dialog: -1 no game screen (stop), 0 none, 1 the firewall test is
/// not done, 2 behind a firewall. LAN games and players who turned confirmations off get none.
pub(crate) fn host_warning(
    game_type: i32,
    show_confirmations: bool,
    firewall_test_done: bool,
    behind_firewall: bool,
) -> i32 {
    if game_type == 0 {
        return -1;
    }
    if game_type == crate::staging::GAME_LAN || !show_confirmations {
        return 0;
    }
    if !firewall_test_done {
        1
    } else if behind_firewall {
        2
    } else {
        0
    }
}

/// `VerifyPingBeforeJoin`: join (0); ping the Internet game and wait for its reply (1); ask whether to join
/// without one (2).
pub(crate) fn verify_ping(
    game_type: i32,
    ping_replied: bool,
    have_config: bool,
    allow_join_without_ping: bool,
    show_confirmations: bool,
) -> i32 {
    if game_type != crate::staging::GAME_INTERNET || ping_replied {
        0
    } else if have_config && !allow_join_without_ping {
        1
    } else if show_confirmations {
        2
    } else {
        0
    }
}

/// `JoinGame`: a join status shown to the player (not 0, joinable, nor 1, still joining or cancelled).
pub(crate) fn join_status_shown(status: i16) -> bool {
    status != 0 && status != 1
}

/// `LeaveGame`'s confirmation: none (0), dissolve the hosted game (1), leave the game (2).
pub(crate) fn leave_confirm(confirm: bool, show_confirmations: bool, i_am_captain: bool) -> i32 {
    if !confirm || !show_confirmations {
        0
    } else if i_am_captain {
        1
    } else {
        2
    }
}

/// `HandleKicked`: the moderation event's kind (0 a ban, 1 a kick) and room flags (6 an Internet game, 10 the
/// others), and the message when it is us (0 none, 1 banned, 2 kicked).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EeWonKicked {
    pub kind: i32,
    pub flags: i32,
    pub message: i32,
}

pub(crate) fn kicked(ban: bool, game_type: i32, is_me: bool) -> EeWonKicked {
    EeWonKicked {
        kind: i32::from(!ban),
        flags: if game_type == crate::staging::GAME_INTERNET { 6 } else { 10 },
        message: match (is_me, ban) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => 2,
        },
    }
}

/// `HandleGameAction`: the action run on a listed game: 7 options, 1 join, 2 ping, 3 details (3 and 4), 5 hide
/// the details, 6 edit a direct-connect entry (direct-connect games only); 0 nothing.
#[cfg(test)]
pub(crate) fn game_action(action: i32, game_type: i32) -> i32 {
    match action {
        7 | 1 | 2 | 5 => action,
        3 | 4 => 3,
        6 if game_type == crate::staging::GAME_DIRECT => 6,
        _ => 0,
    }
}

/// `NotifyPingChange`: a joiner reports its ping to the host of the game it is in.
pub(crate) fn reports_ping(have_game: bool, i_am_captain: bool, same_game: bool) -> bool {
    have_game && !i_am_captain && same_game
}

/// `KickClient`: only the host kicks.
pub(crate) fn kicks(have_client: bool, have_game: bool, i_am_captain: bool) -> bool {
    have_client && have_game && i_am_captain
}

/// `HandleClientLeft`: a departed player of the current game is removed (and the host advertises again).
pub(crate) fn client_left(has_player: bool, have_game: bool) -> bool {
    has_player && have_game
}

// ---- InitLogic

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes() {
        assert_eq!(send_to_captain(false, true), EeWonStageRoute::Drop);
        assert_eq!(send_to_captain(true, true), EeWonStageRoute::Local);
        assert_eq!(send_to_captain(true, false), EeWonStageRoute::Net);
        assert_eq!(broadcast(true, true), EeWonStageRoute::LocalAndNet);
        assert_eq!(broadcast(true, false), EeWonStageRoute::Drop);
        assert_eq!(send_to_client(true, true), EeWonStageRoute::Net);
        assert_eq!(send_to_client(false, true), EeWonStageRoute::Drop);
    }

    #[test]
    fn the_room() {
        assert_eq!((player_joined(false, true), player_joined(true, true), player_joined(true, false)), (0, 1, 2));
        assert!(joined_keeps_all_ready(true, true) && !joined_keeps_all_ready(true, false));
        assert!(!joined_keeps_all_ready(false, true));
        assert!(sets_in_progress(true, false, true, true) && !sets_in_progress(true, true, true, true));
        assert!(!sets_in_progress(true, false, true, false) && !sets_in_progress(false, false, true, true));
        assert_eq!(toggle_ready(false, true, false, false), EeWonToggleReady::default());
        assert_eq!(toggle_ready(true, true, true, false).action, 1);
        assert_eq!(
            toggle_ready(true, true, false, false),
            EeWonToggleReady { action: 2, want_ready: true, ask_can_ready: true }
        );
        assert_eq!(
            toggle_ready(true, true, false, true),
            EeWonToggleReady { action: 2, want_ready: false, ask_can_ready: false }
        );
        assert_eq!(host_warning(0, true, false, false), -1);
        assert_eq!(host_warning(1, true, false, true), 0);
        assert_eq!(host_warning(3, false, false, true), 0);
        assert_eq!(host_warning(2, true, false, true), 1);
        assert_eq!(host_warning(3, true, true, true), 2);
        assert_eq!(host_warning(3, true, true, false), 0);
        assert_eq!(verify_ping(1, false, true, false, true), 0);
        assert_eq!(verify_ping(2, true, true, false, true), 0);
        assert_eq!(verify_ping(2, false, true, false, true), 1);
        assert_eq!(verify_ping(2, false, true, true, true), 2);
        assert_eq!(verify_ping(2, false, false, false, true), 2);
        assert_eq!(verify_ping(2, false, false, false, false), 0);
        assert!(!join_status_shown(0) && !join_status_shown(1) && join_status_shown(2) && join_status_shown(-1));
        assert_eq!(
            (leave_confirm(false, true, true), leave_confirm(true, true, true), leave_confirm(true, true, false)),
            (0, 1, 2)
        );
        assert_eq!(leave_confirm(true, false, true), 0);
        assert_eq!(kicked(true, 2, true), EeWonKicked { kind: 0, flags: 6, message: 1 });
        assert_eq!(kicked(false, 1, true), EeWonKicked { kind: 1, flags: 10, message: 2 });
        assert_eq!(kicked(false, 3, false).message, 0);
        assert_eq!((game_action(4, 1), game_action(6, 1), game_action(6, 3), game_action(8, 3)), (3, 0, 6, 0));
        assert!(
            reports_ping(true, false, true) && !reports_ping(true, true, true) && !reports_ping(true, false, false)
        );
        assert!(kicks(true, true, true) && !kicks(true, true, false));
        assert!(client_left(true, true) && !client_left(false, true));
    }
}
