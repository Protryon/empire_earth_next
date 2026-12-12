//! The file lists' golden (`golden_filelistobj.txt`): the first sequences the round-21 driver (`build/ui21`) printed
//! over UIFileListBox.cpp and UIFileComboBox.cpp at the round's base (a world of directories and file names, the
//! selection, its line and the file lookups), replayed op for op against the Rust object. Calls are
//! `EeUiFileListCall`'s, `AddExtension`'s argument an index into the driver's extensions; `new 0` a list box, `new 1`
//! a combo box.

use core::ffi::c_void;

use super::*;
use crate::obj::replay::{host_current, Replay};

const GOLDEN: &str = include_str!("golden_filelistobj.txt");
const EXTENSIONS: [&core::ffi::CStr; 6] = [c".bmp", c".sav", c".scn", c".SCN", c".ab", c".bmpx"];

unsafe fn dispatch(target: *const c_void, call: u32, a: isize, _b: isize, _f: *mut f32) -> isize {
    use EeUiFileListCall::*;
    let call = match call {
        1 => AddExtension,
        2 => CreateEntries,
        3 => DeleteSelected,
        4 => SetSearchPaths,
        5 => FilePath,
        6 => Release,
        _ => panic!("unexpected file list call {call}"),
    };
    // SAFETY: the test's live object and NUL-terminated extension strings.
    unsafe {
        let l = &*(target as *const Option<FileListRef>);
        let a = if call == EeUiFileListCall::AddExtension { EXTENSIONS[a as usize].as_ptr() as isize } else { a };
        l.as_ref().map_or(0, |l| ee_ui_file_list_call(l, call, a))
    }
}

fn replay(golden: &str) -> usize {
    let r = Replay::new(golden, dispatch);
    let slot: *mut Option<FileListRef> = Box::into_raw(Box::new(None));
    r.target.set(slot as *const c_void);
    r.run(|_, w| match w[0] {
        "new" => {
            let mut list = EeUiFileList::new(Host::new(core::ptr::null_mut(), Some(host_current)));
            list.full_names = w[1] == "1";
            // SAFETY: the test's slot
            unsafe { *slot = Some(Arc::new(list)) };
            true
        }
        "free" => {
            // SAFETY: made by the new line
            if let Some(l) = unsafe { (*slot).take() } {
                ee_ui_file_list_free(&l);
            }
            true
        }
        _ => false,
    });
    // SAFETY: made above
    drop(unsafe { Box::from_raw(slot) });
    r.checked.get()
}

#[test]
fn golden_replays() {
    assert!(replay(GOLDEN) > 500);
}

#[test]
#[should_panic(expected = "golden line")]
fn a_file_never_found_fails() {
    // every lookup answered "not found": the deletes the original made are missing
    let g: Vec<String> = GOLDEN.lines().map(|l| l.replace("= 0 00000001 ", "= 3 00000000 ")).collect();
    replay(&g.join("\n"));
}

#[test]
fn an_extension_matches_only_whole() {
    let l = EeUiFileList::new(Host::new(core::ptr::null_mut(), None));
    // SAFETY: NUL-terminated bytes
    unsafe { l.call(EeUiFileListCall::AddExtension, c".sav".as_ptr() as isize) };
    assert_eq!(l.state.lock().unwrap_or_else(|e| e.into_inner()).extensions.as_slice(), &[b".sav".to_vec()]);
    // SAFETY: as above (no host: no call out)
    assert_eq!(unsafe { l.call(EeUiFileListCall::FilePath, 0) }, 0);
}
