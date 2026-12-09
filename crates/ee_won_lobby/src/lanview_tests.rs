//! The dialogs an external view reads and presses through their lobby objects (lanview): a scripted host stands in
//! for the dialog's controls (its list of two rows) and records what the lobby's own code does with a press.

use super::*;
use crate::lobbydlg::{slot_name, EeWonLobbyDlgCall as DC, EeWonLobbyDlgKind as DK, EeWonLobbyDlgOp as DO};
use std::cell::RefCell;
use std::ffi::{c_void, CStr};

/// One op the scripted dialog host saw: (op, a, b, c) and the NUL-terminated text it took, if any.
type Seen = (DO, isize, isize, isize, String);

thread_local! {
    /// the ops the scripted dialog host saw
    static SEEN: RefCell<Vec<Seen>> = const { RefCell::new(Vec::new()) };
    /// the list's selected row (ListSetSel's)
    static SELECTED: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

const LIST: isize = 0x10;
const ROWS: [isize; 2] = [0x900, 0x901];
const ROW_TEXT: [&CStr; 2] = [c"alpha", c"beta"];

fn text_at(p: isize) -> String {
    if p == 0 {
        return String::new();
    }
    // SAFETY: the dialog's NUL-terminated path (a live local of the op's caller)
    unsafe { CStr::from_ptr(p as *const std::ffi::c_char) }.to_string_lossy().into_owned()
}

/// The dialog's controls (its list at `LIST`), its list's two rows (the first ready, the second searching), its
/// selection (the row `ListSetSel` chose), and the lobby's answers: a refused load, a yes to delete.
fn view_host(_d: *mut c_void, op: DO, a: isize, b: isize, c: isize) -> isize {
    let taken = match op {
        DO::LoadSavedGame | DO::FileDelete => text_at(a),
        _ => String::new(),
    };
    SEEN.with(|s| s.borrow_mut().push((op, a, b, c, taken)));
    match op {
        DO::Find => {
            // SAFETY: a slot of the dialog's table
            let name = slot_name(unsafe { &*(b as *const crate::lobbydlg::EeWonLobbyDlgSlot) });
            if name.ends_with("List") {
                LIST
            } else {
                0x20 + name.len() as isize
            }
        }
        DO::ListNumItems => ROWS.len() as isize,
        DO::ListGetItem => ROWS.get(b as usize).copied().unwrap_or(0),
        DO::ListSetSel => {
            SELECTED.with(|s| s.set(ROWS.get(b as usize).copied().unwrap_or(0)));
            0
        }
        DO::ListGetSel => SELECTED.with(std::cell::Cell::get),
        DO::ItemText => ROWS.iter().position(|&r| r == a).map_or(0, |i| ROW_TEXT[i].as_ptr() as isize),
        DO::ConnectItemSlot => a - ROWS[0],
        DO::ConnectItemNotReady => (a != ROWS[0]) as isize,
        DO::FileAskDelete => 100_001,
        _ => 0,
    }
}

fn seen() -> Vec<Seen> {
    SEEN.with(|s| s.borrow_mut().drain(..).collect())
}

fn dialog(kind: DK) -> crate::lobbydlg::LobbyDlgRef {
    let d = crate::lobbydlg::LobbyDlgRef::new(std::ptr::null_mut(), kind, Some(view_host));
    d.call(DC::Init, 0x77, 0, 0);
    d
}

#[test]
fn the_connect_dialogs_rows_and_its_one_button_reach_the_lobby() {
    assert!(connect_rows().is_empty());
    assert!(!cancel_connect(), "no connect dialog runs");
    let d = dialog(DK::Connect);
    {
        let _shown = push_dialog_of(LobbyDialogKind::Connect { host: true }, d.id());
        assert_eq!(
            connect_rows(),
            vec![
                ConnectRow { slot: 0, name: "alpha".into(), state: ConnectRowState::Ready },
                ConnectRow { slot: 1, name: "beta".into(), state: ConnectRowState::Searching },
            ]
        );
        // Abort Launch / Leave Game: the dialog's Cancel (no window manager here: nothing more to see)
        assert!(cancel_connect());
        // another dialog over it: no connect dialog's button
        let _other = push_dialog(LobbyDialogKind::YesNo, 0, 0);
        assert!(!cancel_connect());
        assert!(connect_rows().is_empty());
    }
    assert!(connect_rows().is_empty());
    d.free();
}

#[test]
fn the_file_dialogs_load_and_delete_run_the_lobbys_own_code_on_the_chosen_entry() {
    let d = dialog(DK::File);
    d.call(DC::FileListFiles, c"saves".as_ptr() as isize, c".ees".as_ptr() as isize, 0);
    assert_eq!(saved_games(), (Vec::new(), None), "no file dialog runs");
    let _shown = push_dialog_of(LobbyDialogKind::SavedGames, d.id());
    let _ = seen();
    assert_eq!(saved_games(), (vec!["alpha".into(), "beta".into()], None));

    // a stale entry (another name at that index) or a missing one is refused, nothing pressed
    assert!(!load_saved_game(1, "alpha"));
    assert!(!delete_saved_game(5, "beta"));
    assert!(!seen().iter().any(|x| matches!(x.0, DO::LoadSavedGame | DO::FileAskDelete)));

    // Load: the row selected as a click does, then the lobby's loader with the file's path (refused here: the
    // dialog stays)
    assert!(load_saved_game(1, "beta"));
    let log = seen();
    assert!(log.iter().any(|x| x.0 == DO::ListSetSel && x.1 == LIST && x.2 == 1 && x.3 == 1));
    let load = log.iter().find(|x| x.0 == DO::LoadSavedGame).expect("the lobby's loader");
    assert_eq!(load.4, "saves\\beta.ees");
    assert!(!log.iter().any(|x| x.0 == DO::EndDialog), "a refused load keeps the dialog");
    assert_eq!(saved_games().1, Some(1), "the lobby's selection");

    // Delete: the lobby asks (its Yes / No box: yes here), deletes the file and removes its row
    assert!(delete_saved_game(0, "alpha"));
    let log = seen();
    let ask = log.iter().position(|x| x.0 == DO::FileAskDelete).expect("the lobby's question");
    let delete = log.iter().position(|x| x.0 == DO::FileDelete).expect("the file deleted");
    assert!(ask < delete);
    assert_eq!(log[delete].4, "saves\\alpha.ees");
    assert!(log.iter().any(|x| x.0 == DO::ListRemove && x.1 == LIST && x.2 == ROWS[0]));
    d.free();
}

#[test]
fn submit_direct_connect_requires_its_dialog_and_takes_both_inputs() {
    let _ = take_last_submitted_dialog_text();
    assert!(!submit_direct_connect("loopback", "127.0.0.1"));
    {
        let _g = push_dialog_with_input(
            LobbyDialogKind::DirectConnect,
            0,
            0,
            DialogInputTarget { logic: 0, slot: 0, member: 0 },
        );
        assert!(!submit_lan_name("wrong-dialog"));
        assert!(submit_direct_connect("loopback", "127.0.0.1:33350"));
        assert_eq!(
            take_last_submitted_dialog_text(),
            Some((LobbyDialogKind::DirectConnect, "loopback\n127.0.0.1:33350".into()))
        );
    }
    assert!(!submit_direct_connect("loopback", "127.0.0.1"));
}
