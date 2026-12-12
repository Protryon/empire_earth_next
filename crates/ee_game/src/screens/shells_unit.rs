//! The unit tab's cargo list and its Remove button.
use core::cell::RefCell;
use core::ffi::CStr;

use crate::screens::shells::*;
pub const EE_SCREENS_SH_LIST_CURRENT: u32 = 0x50;
pub const EE_SCREENS_SH_LIST_DELETE_ALL: u32 = 0x52;
pub const EE_SCREENS_SH_LIST_LINE_COUNT: u32 = 0x54;
pub const EE_SCREENS_SH_FORM_CONTROL: u32 = 0x58;
pub const EE_SCREENS_SH_KIND_OP: u32 = 0x59;

/// `EEUIFSELBCargoList` (a string list box).
pub const EE_SCREENS_SK_CARGO_LIST: u32 = 0x51;
/// `EEUIFSEBRemoveCargo` (a button).
pub const EE_SCREENS_SK_REMOVE_CARGO: u32 = 0x54;

/// The cargo list's `mCargo.clear()` and `DeleteAllEntries()`.
pub const EE_SCREENS_SKOP_CARGO_CLEAR: u32 = 0x54;
/// The cargo list's `AddCargo((EEUnit*)a)`.
pub const EE_SCREENS_SKOP_CARGO_ADD: u32 = 0x55;
/// The cargo list's `RemoveSelected()`.
pub const EE_SCREENS_SKOP_CARGO_REMOVE: u32 = 0x56;
/// A list box's `InsertLine(UWideString(a bytes), b, UILBNoSort)`.
pub const EE_SCREENS_SH_LIST_INSERT_BYTES: u32 = 0x71;
/// A list box's line `a` (`GetData(a)`) copied into the buffer `b` (4500 bytes, NUL-ended).
pub const EE_SCREENS_SH_LIST_LINE: u32 = 0x72;
/// The unit `a`'s class name string id << 32 | its unit id.
pub const EE_SCREENS_SH_UNIT_NAME_AND_ID: u32 = 0x75;
/// `EESEARust(kSEADeleteUnit, NULL, a)`, run and released.
pub const EE_SCREENS_SH_DELETE_UNIT: u32 = 0x76;
/// `SetAlwaysDirty(a != 0)`.
pub const EE_SCREENS_SH_ALWAYS_DIRTY: u32 = 0x7c;

/// The cargo list's id.
const CARGO_LIST: i64 = 0x3f2;

pub(crate) fn make(kind: u32, args: &[i64]) -> Option<Box<dyn Kind>> {
    Some(match kind {
        EE_SCREENS_SK_CARGO_LIST => Box::new(CargoList { cargo: RefCell::new(Vec::new()) }),
        EE_SCREENS_SK_REMOVE_CARGO => Box::new(RemoveCargo),
        _ => return crate::screens::shells_paint::make(kind, args),
    })
}

/// A resource string's bytes.
fn string(id: i64) -> Vec<u8> {
    #[cfg(not(test))]
    {
        crate::screens::hud_direct::resource_string(id).map(|s| s.to_vec()).unwrap_or_default()
    }
    #[cfg(test)]
    {
        format!("s{id}").into_bytes()
    }
}

fn nul(mut v: Vec<u8>) -> Vec<u8> {
    v.push(0);
    v
}

/// `EEUIFSELBCargoList`: the cargo of the selected units, by name (the units by id).
struct CargoList {
    cargo: RefCell<Vec<i64>>,
}

impl Kind for CargoList {
    fn name(&self) -> &'static CStr {
        c"EEUIFSELBCargoList"
    }
    fn op(&self, c: &Ctx, op: u32, a: i64, _b: i64, _f: &mut [f32; 4]) -> i64 {
        match op {
            EE_SCREENS_SKOP_CARGO_CLEAR => {
                self.cargo.borrow_mut().clear();
                c.call(EE_SCREENS_SH_LIST_DELETE_ALL, 0, 0);
            }
            EE_SCREENS_SKOP_CARGO_ADD => {
                let w = c.call(EE_SCREENS_SH_UNIT_NAME_AND_ID, a, 0);
                let name = string(w >> 32);
                let id = i64::from(w as i32);
                let n = self.cargo.borrow().len();
                let mut at = 0usize;
                if c.call(EE_SCREENS_SH_LIST_LINE_COUNT, 0, 0) != 0 {
                    let mut buf = vec![0u8; 4500];
                    while at < n {
                        c.call(EE_SCREENS_SH_LIST_LINE, at as i64, buf.as_mut_ptr() as i64);
                        let line = &buf[..buf.iter().position(|&x| x == 0).unwrap_or(buf.len())];
                        if name.as_slice() < line {
                            break;
                        }
                        at += 1;
                    }
                }
                self.cargo.borrow_mut().insert(at, id);
                let text = nul(name);
                c.call(EE_SCREENS_SH_LIST_INSERT_BYTES, text.as_ptr() as i64, at as i64);
            }
            EE_SCREENS_SKOP_CARGO_REMOVE if c.call(EE_SCREENS_SH_LIST_LINE_COUNT, 0, 0) > 0 => {
                let s = c.call(EE_SCREENS_SH_LIST_CURRENT, 0, 0);
                if s >= 0 {
                    let id = self.cargo.borrow().get(s as usize).copied();
                    if let Some(id) = id {
                        c.call(EE_SCREENS_SH_DELETE_UNIT, id, 0);
                    }
                }
            }
            _ => {}
        }
        0
    }
}

/// `EEUIFSEBRemoveCargo`: deletes the cargo list's selected unit.
struct RemoveCargo;

impl Kind for RemoveCargo {
    fn name(&self) -> &'static CStr {
        c"EEUIFSEBRemoveCargo"
    }
    fn overrides(&self) -> u64 {
        1 << EE_SCREENS_SV_BUTTON_UP
    }
    fn virt(&self, c: &Ctx, v: u32, a: i64, b: i64, f: &mut [f32; 4]) -> i64 {
        if v == EE_SCREENS_SV_BUTTON_UP {
            let list = c.call(EE_SCREENS_SH_FORM_CONTROL, CARGO_LIST, 0);
            c.call(EE_SCREENS_SH_KIND_OP, list, i64::from(EE_SCREENS_SKOP_CARGO_REMOVE) << 32);
        }
        c.base(v, a, b, f)
    }
}
