use super::*;
use std::cell::RefCell;
// recorded by tests/won/won_eedlg_test.cpp (round 5: EELobbyConnectDialog)
const GOLDEN_EEDLG: &str = include_str!("golden_eedlg.txt");

struct Replay {
    lines: Vec<&'static str>,
    at: usize,
    dlg: LobbyDlgRef,
    failed: Option<String>,
    // round 6: the connect dialog's game is a real one (the direct path); its ops are the "gop" lines
    game: crate::eegame::EeGameRef,
}

thread_local! {
    static REPLAY: RefCell<Option<Replay>> = const { RefCell::new(None) };
}

fn fail(msg: String) {
    REPLAY.with(|r| {
        let mut r = r.borrow_mut();
        let r = r.as_mut().unwrap();
        if r.failed.is_none() {
            r.failed = Some(msg);
        }
    });
}

fn next_line() -> Option<&'static str> {
    REPLAY.with(|r| {
        let mut r = r.borrow_mut();
        let r = r.as_mut().unwrap();
        let l = r.lines.get(r.at).copied();
        r.at += 1;
        l
    })
}

fn peek_line() -> Option<&'static str> {
    REPLAY.with(|r| {
        let r = r.borrow();
        let r = r.as_ref().unwrap();
        r.lines.get(r.at).copied()
    })
}

fn replay_game_ops(op: crate::eegame::EeWonEeGameOp, a: isize, b: isize, c: isize, d: isize) -> isize {
    expect(format!("gop {} {a} {b} {c} {d}", op as u32))
}

fn replay_host(_dialog: *mut c_void, op: EeWonLobbyDlgOp, a: isize, b: isize, c: isize) -> isize {
    if op == EeWonLobbyDlgOp::GameRust {
        // a field read, not recorded
        return REPLAY.with(|r| r.borrow().as_ref().unwrap().game.id());
    }
    let made =
        if matches!(op, EeWonLobbyDlgOp::FindFirst | EeWonLobbyDlgOp::LoadSavedGame | EeWonLobbyDlgOp::FileDelete) {
            // round 6: a string argument recorded as its text
            // SAFETY: the op's NUL-terminated string
            let text = unsafe { CStr::from_ptr(a as *const c_char) }.to_string_lossy().into_owned();
            format!("op {} str:{} {} {}", op as u32, text, b, c)
        } else if op == EeWonLobbyDlgOp::Find {
            find_trace(a, b, c)
        } else {
            format!("op {} {} {} {}", op as u32, a, b, c)
        };
    expect(made)
}

/// The next recorded op must be `made`: its answer, after the re-entry recorded behind it.
fn expect(made: String) -> isize {
    let Some(line) = next_line() else {
        fail(format!("op past the end: {made}"));
        return 0;
    };
    let (head, answer) = line.split_once(" = ").unwrap_or((line, "0"));
    if head != made {
        fail(format!("expected '{line}', the Rust made '{made}'"));
        return 0;
    }
    // round 6: an entry's text answered as its text (a NUL-terminated copy the replay keeps)
    let answer: isize = match answer.strip_prefix("text:") {
        Some(text) => std::ffi::CString::new(text).unwrap().into_raw() as isize,
        None => answer.parse().unwrap(),
    };
    if let Some(next) = peek_line() {
        if let Some(rest) = next.strip_prefix("reenter ") {
            next_line();
            let dlg = REPLAY.with(|r| r.borrow().as_ref().unwrap().dlg.clone());
            let n: Vec<isize> = rest.split(' ').map(|x| x.parse().unwrap()).collect();
            if n.len() == 3 {
                // round 5: a call (the connect dialog's modal loop and EndDialog re-enter it)
                let r = dlg.call(call_of(n[0] as u32), n[1], n[2], 0);
                let back = next_line().unwrap_or("-");
                if back != format!("back {r}") {
                    fail(format!("{next}: expected '{back}', the re-entry returned {r}"));
                }
                return answer;
            }
            let comp = n[0];
            dlg.call(EeWonLobbyDlgCall::Event, 0xE1, EeWonLobbyDlgEvent::InputTextChanged as isize, comp);
        }
    }
    answer
}

fn call_of(n: u32) -> EeWonLobbyDlgCall {
    use EeWonLobbyDlgCall as C;
    match n {
        1 => C::Init,
        2 => C::Event,
        4 => C::Slot,
        15 => C::Field,
        27 => C::ConnectRun,
        28 => C::ConnectEnd,
        29 => C::ConnectSetConnected,
        30 => C::FileListFiles,
        _ => panic!("unexpected recorded dialog call {n}"),
    }
}
fn kind_of(n: u32) -> EeWonLobbyDlgKind {
    match n {
        15 => EeWonLobbyDlgKind::Connect,
        16 => EeWonLobbyDlgKind::File,
        _ => panic!("unexpected recorded dialog kind {n}"),
    }
}
fn replay(golden: &'static str) -> Result<usize, String> {
    let _l = crate::eegame::testgame::lock();
    let lines: Vec<&str> = golden.lines().filter(|l| !l.is_empty()).collect();
    let mut starts: Vec<usize> =
        lines.iter().enumerate().filter(|(_, l)| l.starts_with("seq ")).map(|(i, _)| i).collect();
    starts.push(lines.len());
    for w in starts.windows(2) {
        let head: Vec<&str> = lines[w[0]].split(' ').collect();
        let kind = kind_of(head[3].parse().unwrap());
        // the C++ dialog's address as the golden's driver gave it (the ops on the dialog itself name it)
        let game = crate::eegame::testgame::new(replay_game_ops);
        let dlg = LobbyDlgRef::new(0xD1A as *mut c_void, kind, Some(replay_host));
        REPLAY.with(|r| {
            *r.borrow_mut() = Some(Replay {
                lines: lines[w[0] + 1..w[1]].to_vec(),
                at: 0,
                dlg: dlg.clone(),
                failed: None,
                game: game.clone(),
            })
        });
        let mut game_freed = false;
        while let Some(line) = next_line() {
            let t: Vec<&str> = line.split(' ').collect();
            match t[0] {
                "call" if line.contains(" str:") => {
                    // round 6: ListFiles' directory and extension recorded as their texts
                    let parts: Vec<&str> = line.split(" str:").collect();
                    let call: u32 = parts[0]["call ".len()..].parse().unwrap();
                    let (ext, c) = parts[2].rsplit_once(' ').unwrap();
                    let dir = std::ffi::CString::new(parts[1]).unwrap();
                    let ext = std::ffi::CString::new(ext).unwrap();
                    let r = dlg.call(call_of(call), dir.as_ptr() as isize, ext.as_ptr() as isize, c.parse().unwrap());
                    let ret = next_line().unwrap_or("-");
                    if ret != format!("ret {r}") {
                        fail(format!("{line}: expected '{ret}', the Rust returned {r}"));
                    }
                }
                "call" => {
                    let n: Vec<isize> = t[1..].iter().map(|x| x.parse().unwrap()).collect();
                    let r = dlg.call(call_of(n[0] as u32), n[1], n[2], n[3]);
                    let ret = next_line().unwrap_or("-");
                    if ret != format!("ret {r}") {
                        fail(format!("{line}: expected '{ret}', the Rust returned {r}"));
                    }
                }
                "free" => dlg.free(),
                "gset" | "gslot" => {
                    let n: Vec<isize> = t[1..].iter().map(|x| x.parse().unwrap()).collect();
                    if t[0] == "gset" {
                        crate::eegame::testgame::setup(&game, &[(n[0], n[1])], &[]);
                    } else {
                        crate::eegame::testgame::setup(&game, &[], &[(n[0], n[1], n[2])]);
                    }
                }
                "gfree" => {
                    game_freed = true;
                    game.free()
                }
                _ => fail(format!("unexpected line '{line}'")),
            }
            let failed = REPLAY.with(|r| r.borrow().as_ref().unwrap().failed.clone());
            if let Some(f) = failed {
                return Err(format!("{}: {f}", lines[w[0]]));
            }
        }
        if !game_freed {
            // the other goldens make no game: it has no ops to free
            game.free()
        }
    }
    Ok(starts.len() - 1)
}
#[test]
fn golden_replay_connect() {
    let n = replay(GOLDEN_EEDLG).unwrap();
    assert!(n >= 60, "{n} sequences");
    // round 6: the file dialog's sequences too
    assert!(GOLDEN_EEDLG.lines().any(|l| l.starts_with("seq ") && l.ends_with(" kind 16")));
}
#[test]
fn golden_replay_connect_fails_on_a_changed_op() {
    // the first refresh of a changed line recorded as an insert
    let refresh = format!("op {} ", EeWonLobbyDlgOp::ListRefresh as u32);
    let insert = format!("op {} ", EeWonLobbyDlgOp::ConnectInsert as u32);
    let changed = GOLDEN_EEDLG.replacen(&refresh, &insert, 1);
    assert_ne!(changed, GOLDEN_EEDLG);
    assert!(replay(Box::leak(changed.into_boxed_str())).is_err());
}
