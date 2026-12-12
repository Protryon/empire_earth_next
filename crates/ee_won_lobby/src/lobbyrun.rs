//! Running the lobby (LobbyRunState.cpp, R6 WON round 32): LobbyStart, LobbyRun's modal message loop and exit
//! status, LobbyExit, LobbySuspend and LobbyResume in Rust over one-statement C++ ops (`RunHost` in
//! LobbyRunState.cpp), in the original's order. `gLobbyData` and its objects stay the C++ lobby's; its run state
//! (`mLobbyStatus`, `mRunMode`, `mSuspended`) is lobbyprv.rs's since R6 WON lobby/net round 40.
//!
//! Reach: the LAN game opens, runs, suspends (the game starts), resumes and exits the lobby; LobbyRun's failure
//! dialog branch (a lobby whose init failed) runs only in the unit tests.

/// The host: `(op, a) -> result`.
pub type EeWonRunHostFn = Option<fn(op: EeWonRunOp, a: isize) -> isize>;

/// The host's ops: each one C++ statement.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonRunOp {
    /// `gLobbyInitFailed && gLobbyFailureDialog.get() != NULL`.
    #[cfg(test)]
    InitFailedWithDialog = 1,
    /// `gLobbyFailureDialog->GetRootWindow()`.
    #[cfg(test)]
    FailureWindow,
    /// `((Window*)a)->PlatformIsVisible()`.
    #[cfg(test)]
    WindowVisible,
    /// `((Window*)a)->RunDialog(gLobbyFailureDialog.get())`.
    #[cfg(test)]
    WindowRunFailureDialog,
    /// `gLobbyData.get() != NULL`.
    HasData = 5,
    /// `GetLobbyWindow()`.
    #[cfg(test)]
    LobbyWindow,
    /// `((WindowManager*)a)->MessageLoop()`.
    #[cfg(test)]
    MessageLoop,
    /// `((WindowManager*)a)->ExitMessageLoop()`.
    #[cfg(test)]
    ExitMessageLoop = 8,
    /// `LobbyBroadcastLobbyEvent(a, true)`.
    BroadcastLobbyEvent = 9,
    /// `LOBBY_SOUND(LobbyGlobal_LobbyMusic_Sound)->Stop()`.
    MusicStop,
    /// `LOBBY_SOUND(LobbyGlobal_SierraLogon_Sound)->Stop()`.
    LogonSoundStop,
    /// `LobbyGetNumPingsToDo()`.
    PingsToDo,
    /// `LobbyKillPings(1)`.
    KillPings,
    /// `LobbyNetSuspend()`.
    NetSuspend,
    /// `LobbyGetLobbyMusic()`.
    MusicOn,
    /// `LOBBY_SOUND(LobbyGlobal_LobbyMusic_Sound)->Resume()`.
    MusicResume,
    /// `LobbyNetResume()`.
    NetResume,
    /// `gLobbyData->mInitLogic->Init()`.
    InitLogicInit,
}

/// The calls in.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonRunCall {
    /// `LobbyRun()`: the status.
    #[cfg(test)]
    Run = 1,
    /// `LobbyExit(a)`.
    Exit = 2,
    /// `LobbySuspend()`.
    Suspend,
    /// `LobbyResume()`.
    Resume,
    /// `LobbyStart()`.
    Start,
}

use crate::lobbyprv::{ee_won_lobbyprv_get as get, ee_won_lobbyprv_set as set, EeWonLobbyPrvField as F};
use EeWonRunOp as Op;

/// The lobby events the functions broadcast (WONLobbyEvents.h's ids).
const EVENT_LOBBY_EXIT: isize = 100013;
const EVENT_PINGS_KILLED: isize = 100059;

fn call(call: EeWonRunCall, a: isize, op: &dyn Fn(Op, isize) -> isize) -> isize {
    // the lobby music and the logon sound are soundobj.rs's in the game (R6 WON GUI round 41)
    let on = |o: Op| {
        use crate::resource::EeWonLobbyRes as R;
        use ee_won_core::sound::SoundCall as SC;
        let (row, call) = match o {
            Op::MusicStop => (R::LobbyGlobal_LobbyMusic_Sound, SC::Stop),
            Op::MusicResume => (R::LobbyGlobal_LobbyMusic_Sound, SC::Resume),
            Op::LogonSoundStop => (R::LobbyGlobal_SierraLogon_Sound, SC::Stop),
            _ => return op(o, 0),
        };
        if !ee_won_core::game::is_game() {
            return op(o, 0);
        }
        crate::eesound::res_sound(row, call, 0)
    };
    match call {
        #[cfg(test)]
        EeWonRunCall::Run => {
            if on(Op::InitFailedWithDialog) != 0 {
                let window = on(Op::FailureWindow);
                if window != 0 && op(Op::WindowVisible, window) != 0 {
                    op(Op::WindowRunFailureDialog, window);
                }
                return 0;
            }
            if on(Op::HasData) == 0 {
                return 0;
            }
            set(F::LobbyStatus, 0);
            set(F::RunMode, 1);
            set(F::Suspended, 0);
            let manager = on(Op::LobbyWindow);
            if manager == 0 {
                return 0;
            }
            op(Op::MessageLoop, manager);
            if on(Op::HasData) == 0 {
                return 0;
            }
            get(F::LobbyStatus) as i32 as isize
        }
        EeWonRunCall::Exit => {
            if on(Op::HasData) == 0 {
                return 0;
            }
            set(F::LobbyStatus, a as i32 as i64);
            let mode = get(F::RunMode);
            op(Op::BroadcastLobbyEvent, EVENT_LOBBY_EXIT);
            if mode != 0 {
                #[cfg(test)]
                if !ee_won_core::game::is_game() {
                    let manager = on(Op::LobbyWindow);
                    if manager != 0 {
                        op(Op::ExitMessageLoop, manager);
                    }
                    return 0;
                }
                exit();
            }
            0
        }
        EeWonRunCall::Suspend => {
            if on(Op::HasData) == 0 {
                return 0;
            }
            set(F::Suspended, 1);
            on(Op::MusicStop);
            on(Op::LogonSoundStop);
            if on(Op::PingsToDo) as i32 > 0 {
                on(Op::KillPings);
                op(Op::BroadcastLobbyEvent, EVENT_PINGS_KILLED);
            }
            on(Op::NetSuspend);
            0
        }
        EeWonRunCall::Resume => {
            if on(Op::HasData) == 0 {
                return 0;
            }
            set(F::Suspended, 0);
            if on(Op::MusicOn) != 0 {
                on(Op::MusicResume);
            }
            on(Op::NetResume);
            0
        }
        EeWonRunCall::Start => {
            if on(Op::HasData) == 0 {
                return 0;
            }
            set(F::Suspended, 0);
            on(Op::InitLogicInit);
            0
        }
    }
}

/// The ops answered in the game over the lobby's ping logic (LobbyServiceSupport.cpp's forwards until R6 WON lobby and
/// network round 41; `None`: the host's).
fn game_run_op(o: Op, a: isize) -> Option<isize> {
    use crate::lobbyprv::{logic_call, Logic};
    use crate::logics::EeWonLogicCall as LC;
    match o {
        Op::PingsToDo => logic_call(Logic::Ping, LC::PingNumToDo, 0, 0, 0).map(|r| r as i32 as isize),
        Op::KillPings => logic_call(Logic::Ping, LC::PingKill, 0, 0, 0).map(|_| 0),
        _ => crate::gameprv::run_op(o, a),
    }
}

/// One of the lobby's run functions over the host `host`.
pub(crate) fn ee_won_lobbyrun_call(host: EeWonRunHostFn, run: EeWonRunCall, a: isize) -> isize {
    let op = |o: Op, a: isize| match (game_run_op(o, a), host) {
        (Some(r), _) => r,
        (None, Some(f)) => f(o, a),
        (None, None) => 0,
    };
    call(run, a, &op)
}

// Exit takes effect after the current callback. The continuation can start a new run.
struct Run {
    exiting: bool,
    ended: Box<dyn FnOnce(i32) + Send>,
}

static ACTIVE: std::sync::Mutex<Option<Run>> = std::sync::Mutex::new(None);

fn active() -> std::sync::MutexGuard<'static, Option<Run>> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the game pump should route input through the lobby, including the launch dialog.
pub fn driving() -> bool {
    active().is_some()
}

pub(crate) fn begin(ended: Box<dyn FnOnce(i32) + Send>) -> Result<(), Box<dyn FnOnce(i32) + Send>> {
    let mut slot = active();
    if slot.is_some() {
        return Err(ended);
    }
    *slot = Some(Run { exiting: false, ended });
    Ok(())
}

pub(crate) fn running() -> bool {
    active().as_ref().is_some_and(|run| !run.exiting)
}

pub(crate) fn exit() {
    if let Some(run) = active().as_mut() {
        run.exiting = true;
    }
}

/// Observe input before iced handles it, including input consumed by a prompt.
pub fn observe_input(event: &ee_base::plat_ui::event::PlatInputEvent, modifiers: u32) {
    use crate::lobbyqueue::{observe_input, Interaction};
    use ee_base::plat_ui::event::*;
    match event.event_type {
        PLAT_EVENT_QUIT | PLAT_EVENT_CLOSE => exit(),
        PLAT_EVENT_KEY_DOWN | PLAT_EVENT_KEY_UP => observe_input(Interaction::Key(modifiers)),
        PLAT_EVENT_FOCUS_LOST => observe_input(Interaction::FocusLost),
        PLAT_EVENT_MOUSE_MOVE
        | PLAT_EVENT_MOUSE_DOWN
        | PLAT_EVENT_MOUSE_UP
        | PLAT_EVENT_MOUSE_WHEEL
        | PLAT_EVENT_TEXT
        | PLAT_EVENT_TEXT_EDITING => observe_input(Interaction::PointerOrText),
        _ => {}
    }
}

/// The game pump calls this after routing platform events to the active screen.
pub fn dispatch() {
    crate::lobbyqueue::pump();
    finish_pass();
}

fn finish_pass() {
    let run = {
        let mut slot = active();
        if !slot.as_ref().is_some_and(|run| run.exiting) {
            return;
        }
        slot.take().unwrap()
    };
    (run.ended)(0);
}

/// Startup failed before a lobby singleton or resource-backed controls were available.
/// Closing this prompt exits the same dispatch queue as a normal lobby run.
fn show_startup_error(details: String) {
    use crate::lanview::{ask_prompt, LobbyDialog, LobbyDialogKind};
    let dialog = LobbyDialog { kind: LobbyDialogKind::StartupError, title: "Lobby Error".into(), details };
    ask_prompt(dialog, |_| exit());
}

/// Begin a driven lobby run. Initialization errors return zero after dismissal.
pub fn begin_game_run(then: Box<dyn FnOnce(isize) + Send>) {
    if let Some(details) = crate::gameprv::init_error() {
        let ended = Box::new(move |_| {
            crate::lanview::cancel_input_dialogs();
            then(0);
        });
        match begin(ended) {
            Ok(()) => show_startup_error(details),
            Err(ended) => ended(0),
        }
        return;
    }
    if game_run_op(Op::HasData, 0).unwrap_or(0) == 0 {
        return then(0);
    }
    set(F::LobbyStatus, 0);
    set(F::RunMode, 1);
    set(F::Suspended, 0);
    let ended = Box::new(move |_| {
        crate::lanview::cancel_input_dialogs();
        let has_data = game_run_op(Op::HasData, 0).unwrap_or(0) != 0;
        then(if has_data { get(F::LobbyStatus) as i32 as isize } else { 0 });
    });
    if let Err(ended) = begin(ended) {
        // A nested run would replace the existing continuation.
        ended(-1);
    }
}

/// One of the lobby's run functions in the game (`LobbyRun()` ...).
pub fn game_run(run: EeWonRunCall) -> isize {
    ee_won_lobbyrun_call(None, run, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn startup_error_keeps_the_run_alive_until_dismissed() {
        use crate::lanview::{active_dialog, end_dialog, LobbyDialogKind};
        let _turn = crate::lobbyprv::tests::LOBBY.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(begin(Box::new(move |result| tx.send(result).unwrap())).is_ok());
        show_startup_error("Could not load the lobby".into());
        finish_pass();
        assert!(driving());
        let dialog = active_dialog().unwrap();
        assert_eq!(dialog.kind, LobbyDialogKind::StartupError);
        assert_eq!(dialog.title, "Lobby Error");
        assert_eq!(dialog.details, "Could not load the lobby");
        end_dialog(true);
        assert!(active_dialog().is_none());
        finish_pass();
        assert_eq!(rx.try_recv(), Ok(0));
        assert!(!driving());
    }

    #[test]
    fn the_lobby_releases_the_run_before_starting_the_launch_wait() {
        let _turn = crate::lobbyprv::tests::LOBBY.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(begin(Box::new(move |_| {
            assert!(!driving());
            assert!(begin(Box::new(move |result| tx.send(result).unwrap())).is_ok());
        }))
        .is_ok());
        assert!(begin(Box::new(|_| panic!())).is_err());
        finish_pass();
        assert!(running());
        exit();
        assert!(driving());
        assert!(!running());
        finish_pass();
        assert!(running());
        assert!(rx.try_recv().is_err());
        let mut close = ee_base::plat_ui::event::PlatInputEvent::zeroed();
        close.event_type = ee_base::plat_ui::event::PLAT_EVENT_CLOSE;
        observe_input(&close, 0);
        finish_pass();
        assert!(!driving());
        assert_eq!(rx.try_recv(), Ok(0));
    }

    fn run(c: EeWonRunCall, a: isize, answer: &dyn Fn(Op) -> isize) -> (isize, Vec<String>) {
        let log = RefCell::new(Vec::new());
        let op = |o: Op, a: isize| {
            log.borrow_mut().push(format!("{o:?} {a}"));
            answer(o)
        };
        // the run state is lobbyprv.rs's process-wide state: wait out its tests that make a lobby
        let _turn = crate::lobbyprv::tests::LOBBY.lock().unwrap_or_else(|e| e.into_inner());
        // without a lobby, whatever ran before (a lobby another test left, its run mode set by the run loop test,
        // adds the exit's window ops)
        crate::lobbyprv::tests::no_lobby();
        let r = call(c, a, &op);
        (r, log.into_inner())
    }

    #[test]
    fn the_run_loop_and_its_status() {
        // (the run state is lobbyprv.rs's: without a lobby there its reads answer 0)
        let (_, log) = run(EeWonRunCall::Run, 0, &|o| match o {
            Op::HasData => 1,
            Op::LobbyWindow => 0x40,
            _ => 0,
        });
        assert_eq!(log[1..], ["HasData 0", "LobbyWindow 0", "MessageLoop 64", "HasData 0"]);
        // the failed init's dialog, run only when its window shows
        let (r, log) = run(EeWonRunCall::Run, 0, &|o| {
            matches!(o, Op::InitFailedWithDialog | Op::FailureWindow | Op::WindowVisible) as isize
        });
        assert_eq!((r, log.last().unwrap().as_str()), (0, "WindowRunFailureDialog 1"));
        let (_, log) = run(EeWonRunCall::Run, 0, &|o| (o == Op::InitFailedWithDialog) as isize);
        assert_eq!(log, ["InitFailedWithDialog 0", "FailureWindow 0"]);
        let (r, log) = run(EeWonRunCall::Run, 0, &|_| 0);
        assert_eq!((r, log.len()), (0, 2));
    }

    #[test]
    fn exit_suspend_resume_start() {
        let (_, log) = run(EeWonRunCall::Exit, 3, &|o| (o == Op::HasData) as isize);
        assert_eq!(log[1..], ["BroadcastLobbyEvent 100013"]);
        let (_, log) = run(EeWonRunCall::Suspend, 0, &|o| match o {
            Op::HasData => 1,
            Op::PingsToDo => 2,
            _ => 0,
        });
        assert_eq!(log[4..], ["KillPings 0", "BroadcastLobbyEvent 100059", "NetSuspend 0"]);
        let (_, log) = run(EeWonRunCall::Resume, 0, &|o| matches!(o, Op::HasData | Op::MusicOn) as isize);
        assert_eq!(log[1..], ["MusicOn 0", "MusicResume 0", "NetResume 0"]);
        let (_, log) = run(EeWonRunCall::Start, 0, &|o| (o == Op::HasData) as isize);
        assert_eq!(log[1..], ["InitLogicInit 0"]);
        assert_eq!(run(EeWonRunCall::Start, 0, &|_| 0).1, ["HasData 0"]);
    }
}
