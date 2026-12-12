//! The background table's golden (`golden_bgtableobj.txt`): the first sequences the round-20 driver (`build/ui20`)
//! printed over UIBackgroundTable.cpp and `UIManager::CreateBackgrounds` at the round's base (a world file of
//! background records with failed reads, the manager's forms by id and texture depth; entries as world handles),
//! replayed op for op against the Rust list. The calls: 1 `Create`, 2 `CreateBackgrounds`, 3 `DeleteAll`, 4 the entry
//! at a, 5 the array's size.

use super::*;
use crate::obj::replay::{host_current, Replay};

static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

const GOLDEN: &str = include_str!("golden_bgtableobj.txt");

unsafe fn dispatch(_target: *const c_void, call: u32, a: isize, _b: isize, _f: *mut f32) -> isize {
    let h: EeUiHostFn = Some(host_current);
    match call {
        // SAFETY: the driver's file is a handle the replay's host answers for
        1 => unsafe { ee_ui_bgtable_create(0x77 as *mut c_void, h, |_| true) as isize },
        2 => {
            ee_ui_bgtable_create_backgrounds(0x88 as *mut c_void, h);
            0
        }
        3 => {
            ee_ui_bgtable_delete_all(h);
            0
        }
        4 => ee_ui_bgtable_at(a as u32) as isize,
        _ => ee_ui_bgtable_count() as isize,
    }
}

fn replay(golden: &str) -> usize {
    let r = Replay::new(golden, dispatch);
    r.run(|_, _| false);
    r.checked.get()
}

#[test]
fn model_owned_background_rows_leave_slots_without_allocating() {
    fn host(_: *mut c_void, op: Op, _: isize, _: isize, _: isize, _: isize, _: *mut f32) -> isize {
        assert_eq!(op, Op::BgtNew);
        42
    }

    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut rows = Tables { host: Host::new(core::ptr::null_mut(), Some(host)), creates_form: |id| id == 11 };
    let mut record = DbBackground::zeroed();
    rows.resize(2);
    record.form_id = 5;
    rows.set(0, Some(&record));
    record.form_id = 11;
    rows.set(1, Some(&record));
    let slots = core::mem::take(&mut *table());
    assert_eq!(slots, [0, 42]);
}

#[test]
fn golden_replays() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    assert!(replay(GOLDEN) > 1_000);
    assert_eq!(ee_ui_bgtable_count(), 0, "every sequence ends with DeleteAll");
}

#[test]
fn an_empty_entry_is_the_constructors() {
    let e = empty();
    assert_eq!((e.mID, e.mBackgroundID, e.mFormID, e.mDrawPriority), (-1, u32::MAX, u32::MAX, 1));
    assert_eq!((e.mOpacity, e.mTileWidthPercent, e.mTileHeightPercent), (1.0, 1.0, 1.0));
    assert!(!e.mVisible && e.mBackgroundType == BITMAP);
}
