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
    LobbyWindow,
    /// `((WindowManager*)a)->MessageLoop()`.
    #[cfg(test)]
    MessageLoop,
    /// `((WindowManager*)a)->ExitMessageLoop()`.
    ExitMessageLoop = 8,
    /// `LobbyBroadcastLobbyEvent(a, true)`.
    BroadcastLobbyEvent,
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
                let manager = on(Op::LobbyWindow);
                if manager != 0 {
                    op(Op::ExitMessageLoop, manager);
                }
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
        _ => game_window_op(o).or_else(|| crate::gameprv::run_op(o, a)),
    }
}

/// The live lobby dispatch loop, driven by the game pump.
fn game_window_op(o: Op) -> Option<isize> {
    if !ee_won_core::game::is_game() {
        return None;
    }
    Some(match o {
        Op::LobbyWindow => ee_won_gui::gamewin::ee_won_wm_default() as isize,
        Op::ExitMessageLoop => {
            exit();
            0
        }
        _ => return None,
    })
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

// The lobby owns its run and its continuation. The remaining toolkit queue handles timers,
// posted network events and dialogs. It has no loop or completion callback of its own.
struct Run {
    queue: ee_won_gui::wmobj::Dispatch,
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

/// A toolkit modal covers the lobby and needs its own input and frame, unless an iced
/// dialog owns the prompt at the top of the stack.
pub fn modal_open() -> bool {
    ee_won_gui::gamewin::modal_open()
}

pub(crate) fn begin(ended: Box<dyn FnOnce(i32) + Send>) -> Result<(), Box<dyn FnOnce(i32) + Send>> {
    use ee_won_gui::gamewin::{ee_won_wm_default, made};
    if driving() {
        return Err(ended);
    }
    let wm = made::wm_obj(ee_won_wm_default() as isize);
    let Some(queue) = wm.and_then(|wm| wm.begin_dispatch()) else { return Err(ended) };
    *active() = Some(Run { queue, ended });
    Ok(())
}

pub(crate) fn exit() {
    if let Some(run) = active().as_ref() {
        run.queue.exit();
    }
}

/// Dispatch one pass of the game's pump. The screen stack has already handled its own input.
pub fn dispatch(
    event: Option<(&ee_base::plat_ui::event::PlatInputEvent, &ee_base::plat_ui::event::PlatTextData)>,
    covered: bool,
) {
    use ee_won_gui::gamewin::{ee_won_wm_default, made};
    let event = event.map(|(input, text)| ee_won_gui::platwm::EeWonPlatEvent::of_input(input, text));
    made::dispatch(ee_won_wm_default() as isize, event, covered);
    finish_pass();
}

fn finish_pass() {
    let (run, result) = {
        let mut slot = active();
        let Some(result) = slot.as_ref().and_then(|r| r.queue.result()) else { return };
        (slot.take().unwrap(), result)
    };
    // Release the old manager and the lock first. The continuation may begin another run.
    drop(run.queue);
    (run.ended)(result);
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
        // no lobby window (MessageLoop's -1): the run over at once, as LobbyRun after its loop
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
        let wm = ee_won_gui::wmobj::WmRef::new(std::ptr::null_mut(), None);
        wm.add_window(1);
        let (tx, rx) = std::sync::mpsc::channel();
        *active() =
            Some(Run { queue: wm.begin_dispatch().unwrap(), ended: Box::new(move |result| tx.send(result).unwrap()) });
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
        wm.release_all();
    }

    #[test]
    fn the_lobby_releases_the_queue_before_running_its_continuation() {
        let _turn = crate::lobbyprv::tests::LOBBY.lock().unwrap_or_else(|e| e.into_inner());
        let wm = ee_won_gui::wmobj::WmRef::new(std::ptr::null_mut(), None);
        wm.add_window(1);
        let queue = wm.begin_dispatch().unwrap();
        let next = wm.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        *active() = Some(Run {
            queue,
            ended: Box::new(move |result| {
                assert!(!driving());
                assert!(next.begin_dispatch().is_some());
                tx.send(result).unwrap();
            }),
        });
        finish_pass();
        assert!(driving());
        assert!(rx.try_recv().is_err());
        exit();
        assert!(driving());
        finish_pass();
        assert!(!driving());
        assert_eq!(rx.try_recv(), Ok(0));
        wm.release_all();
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
