//! The scenario editor unit tab's control kinds over the generic shells (`shells.rs`; once `EESEUnit.cpp`'s helper
//! classes): the unit class list (sorted inserts by name, epoch or family), the cargo list (sorted by name), the
//! six unit type buttons (the palette mode), and the remove cargo
//! button. The world (ghosts, the selection, the unit classes) are the host's.

use core::cell::{Cell, RefCell};
use core::ffi::CStr;
use core::sync::atomic::{AtomicI32, Ordering};

use crate::screens::shells::*;
use crate::screens::shells_tech::{
    EE_SCREENS_SH_FORM_CONTROL, EE_SCREENS_SH_KIND_OP, EE_SCREENS_SH_LIST_CURRENT, EE_SCREENS_SH_LIST_DELETE_ALL,
    EE_SCREENS_SH_LIST_LINE_COUNT,
};

/// `EEUIFSELBUnitList` (a string list box).
pub const EE_SCREENS_SK_UNIT_CLASS_LIST: u32 = 0x50;
/// `EEUIFSELBCargoList` (a string list box).
pub const EE_SCREENS_SK_CARGO_LIST: u32 = 0x51;
/// `EEUIFSEBUnitType` (a radio button).
pub const EE_SCREENS_SK_UNIT_TYPE_BUTTON: u32 = 0x52;
/// `EEUIFSEBRemoveCargo` (a button).
pub const EE_SCREENS_SK_REMOVE_CARGO: u32 = 0x54;

/// The unit class list's `SetSortMode(a)`.
pub const EE_SCREENS_SKOP_UL_SORT: u32 = 0x50;
/// The unit class list's `mUnitTypes.clear()` and `DeleteAllEntries()`.
pub const EE_SCREENS_SKOP_UL_CLEAR: u32 = 0x51;
/// The unit class list's `AddUnitType(a)`.
pub const EE_SCREENS_SKOP_UL_ADD: u32 = 0x52;
/// The unit class list's `mUnitTypes[a]`.
pub const EE_SCREENS_SKOP_UL_TYPE_AT: u32 = 0x53;
/// The cargo list's `mCargo.clear()` and `DeleteAllEntries()`.
pub const EE_SCREENS_SKOP_CARGO_CLEAR: u32 = 0x54;
/// The cargo list's `AddCargo((EEUnit*)a)`.
pub const EE_SCREENS_SKOP_CARGO_ADD: u32 = 0x55;
/// The cargo list's `RemoveSelected()`.
pub const EE_SCREENS_SKOP_CARGO_REMOVE: u32 = 0x56;
/// The unit class `a`'s field: `b` 0 `mNameStringID`, 1 `mEpoch`, 2 `mFamily`.
pub const EE_SCREENS_SH_UNIT_CLASS: u32 = 0x70;
/// A list box's `InsertLine(UWideString(a bytes), b, UILBNoSort)`.
pub const EE_SCREENS_SH_LIST_INSERT_BYTES: u32 = 0x71;
/// A list box's line `a` (`GetData(a)`) copied into the buffer `b` (4500 bytes, NUL-ended).
pub const EE_SCREENS_SH_LIST_LINE: u32 = 0x72;
/// The unit tab's `SelectUnitType(the form's mouse location)`.
pub const EE_SCREENS_SH_UNIT_SELECT_TYPE: u32 = 0x73;
/// `UIControl::sEnterKey->GetValue()`.
pub const EE_SCREENS_SH_ENTER_KEY: u32 = 0x74;
/// The unit `a`'s class name string id << 32 | its unit id.
pub const EE_SCREENS_SH_UNIT_NAME_AND_ID: u32 = 0x75;
/// `EESEARust(kSEADeleteUnit, NULL, a)`, run and released.
pub const EE_SCREENS_SH_DELETE_UNIT: u32 = 0x76;
/// `SetAlwaysDirty(a != 0)`.
pub const EE_SCREENS_SH_ALWAYS_DIRTY: u32 = 0x7c;

/// `kUnitSortAlpha`, `kUnitSortEpoch`, `kUnitSortFamily` (editor_ids.rs).
const SORT_ALPHA: i32 = 0;
const SORT_EPOCH: i32 = 1;
const SORT_FAMILY: i32 = 2;
/// The cargo list's id.
const CARGO_LIST: i64 = 0x3f2;

/// `sUnitTypeMode`: the unit palette the six type buttons select (`kUnitPalette*`).
static UNIT_TYPE_MODE: AtomicI32 = AtomicI32::new(0);

/// `sUnitTypeMode` (the unit tab's host).
pub fn ee_screens_shell_unit_type_mode() -> i32 {
    UNIT_TYPE_MODE.load(Ordering::Relaxed)
}

pub(crate) fn make(kind: u32, args: &[i64]) -> Option<Box<dyn Kind>> {
    Some(match kind {
        EE_SCREENS_SK_UNIT_CLASS_LIST => {
            Box::new(UnitClassList { types: RefCell::new(Vec::new()), mode: Cell::new(SORT_ALPHA) })
        }
        EE_SCREENS_SK_CARGO_LIST => Box::new(CargoList { cargo: RefCell::new(Vec::new()) }),
        EE_SCREENS_SK_UNIT_TYPE_BUTTON => Box::new(UnitTypeButton),
        EE_SCREENS_SK_REMOVE_CARGO => Box::new(RemoveCargo),
        _ => {
            return crate::screens::shells_seditor::make(kind, args)
                .or_else(|| crate::screens::shells_paint::make(kind, args))
        }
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

/// `EEUIFSELBUnitList`: the unit tab's unit classes (each line's class in `mUnitTypes`).
struct UnitClassList {
    types: RefCell<Vec<i32>>,
    /// `mSortMode` (the comparator follows it).
    mode: Cell<i32>,
}

impl UnitClassList {
    fn name(c: &Ctx, class: i32) -> Vec<u8> {
        string(c.call(EE_SCREENS_SH_UNIT_CLASS, i64::from(class), 0))
    }
    /// `mCompare(l, r)`: by name, or by epoch (family) then name.
    fn less(&self, c: &Ctx, l: i32, r: i32) -> bool {
        let field = match self.mode.get() {
            SORT_EPOCH => 1,
            SORT_FAMILY => 2,
            _ => 0,
        };
        if field != 0 {
            let (a, b) = (
                c.call(EE_SCREENS_SH_UNIT_CLASS, i64::from(l), field),
                c.call(EE_SCREENS_SH_UNIT_CLASS, i64::from(r), field),
            );
            if a > b {
                return false;
            }
            if a < b {
                return true;
            }
        }
        Self::name(c, l) < Self::name(c, r)
    }
    /// `AddUnitType`: inserted before the first line it sorts before.
    fn add(&self, c: &Ctx, class: i32) {
        let types = self.types.borrow().clone();
        let at = types.iter().position(|&t| self.less(c, class, t)).unwrap_or(types.len());
        let mut text = Vec::new();
        if self.mode.get() != SORT_ALPHA {
            let field = if self.mode.get() == SORT_FAMILY { 2 } else { 1 };
            let mut v = c.call(EE_SCREENS_SH_UNIT_CLASS, i64::from(class), field) as i32;
            if field == 1 {
                v = v.wrapping_add(1);
            }
            text.extend_from_slice(format!("{v}: ").as_bytes());
        }
        text.extend_from_slice(&Self::name(c, class));
        let text = nul(text);
        c.call(EE_SCREENS_SH_LIST_INSERT_BYTES, text.as_ptr() as i64, at as i64);
        self.types.borrow_mut().insert(at, class);
    }
}

impl Kind for UnitClassList {
    fn name(&self) -> &'static CStr {
        c"EEUIFSELBUnitList"
    }
    fn overrides(&self) -> u64 {
        1 << EE_SCREENS_SV_UPDATE_KEYBOARD | 1 << EE_SCREENS_SV_BUTTON_UP
    }
    fn virt(&self, c: &Ctx, v: u32, a: i64, b: i64, f: &mut [f32; 4]) -> i64 {
        match v {
            EE_SCREENS_SV_BUTTON_UP => {
                c.call(EE_SCREENS_SH_UNIT_SELECT_TYPE, 0, 0);
                c.call(EE_SCREENS_SH_FIRE, 0x3f0, 0);
                0
            }
            EE_SCREENS_SV_UPDATE_KEYBOARD => {
                let r = c.base(v, a, b, f);
                if c.call(EE_SCREENS_SH_ENTER_KEY, 0, 0) != 0 {
                    c.call(EE_SCREENS_SH_UNIT_SELECT_TYPE, 0, 0);
                }
                r
            }
            _ => c.base(v, a, b, f),
        }
    }
    fn op(&self, c: &Ctx, op: u32, a: i64, _b: i64, _f: &mut [f32; 4]) -> i64 {
        match op {
            EE_SCREENS_SKOP_UL_SORT => self.mode.set(a as i32),
            EE_SCREENS_SKOP_UL_CLEAR => {
                self.types.borrow_mut().clear();
                c.call(EE_SCREENS_SH_LIST_DELETE_ALL, 0, 0);
            }
            EE_SCREENS_SKOP_UL_ADD => self.add(c, a as i32),
            EE_SCREENS_SKOP_UL_TYPE_AT => return i64::from(self.types.borrow().get(a as usize).copied().unwrap_or(-1)),
            _ => {}
        }
        0
    }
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

/// `EEUIFSEBUnitType`: the six palette buttons (ids 0x406 .. 0x40b: land, air, naval, structures, heroes,
/// resources = `kUnitPalette*` 0 .. 5).
struct UnitTypeButton;

impl Kind for UnitTypeButton {
    fn name(&self) -> &'static CStr {
        c"EEUIFSEBUnitType"
    }
    fn overrides(&self) -> u64 {
        1 << EE_SCREENS_SV_CHECK
    }
    fn virt(&self, c: &Ctx, v: u32, a: i64, b: i64, f: &mut [f32; 4]) -> i64 {
        if v == EE_SCREENS_SV_CHECK {
            let id = c.call(EE_SCREENS_SH_ID, 0, 0);
            if (0x406..=0x40b).contains(&id) {
                UNIT_TYPE_MODE.store((id - 0x406) as i32, Ordering::Relaxed);
            }
        }
        c.base(v, a, b, f)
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

#[cfg(test)]
mod tests {
    use super::*;

    type Call = (u32, i64, i64, [f32; 4]);

    struct Rec {
        calls: RefCell<Vec<Call>>,
        answer: fn(u32, i64, i64) -> i64,
    }

    impl ShellHost for Rec {
        fn call(&self, _ctl: Cpp, op: u32, a: i64, b: i64, f: &mut [f32; 4]) -> i64 {
            self.calls.borrow_mut().push((op, a, b, *f));
            (self.answer)(op, a, b)
        }
    }

    #[test]
    fn the_unit_class_list_inserts_in_order() {
        // class k's name is "s<k>" (the test strings), its epoch 9 - k
        let h = Rec {
            calls: RefCell::new(Vec::new()),
            answer: |op, a, b| {
                if op == EE_SCREENS_SH_UNIT_CLASS {
                    if b == 0 {
                        a
                    } else {
                        9 - a
                    }
                } else {
                    0
                }
            },
        };
        let c = Ctx { ctl: core::ptr::null_mut(), host: &h };
        let l = UnitClassList { types: RefCell::new(Vec::new()), mode: Cell::new(SORT_ALPHA) };
        for k in [5, 2, 7] {
            l.add(&c, k);
        }
        assert_eq!(*l.types.borrow(), vec![2, 5, 7]);
        l.mode.set(SORT_EPOCH);
        l.add(&c, 8);
        // epoch 1 sorts before every listed class (epochs 7, 4, 2)
        assert_eq!(*l.types.borrow(), vec![8, 2, 5, 7]);
    }
}
