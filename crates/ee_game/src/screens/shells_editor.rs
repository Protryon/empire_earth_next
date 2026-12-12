//! Scenario editor shell control for the maximum player combo.

use core::ffi::CStr;

use crate::screens::shells::*;

/// `EESECBMaxPlayer` (a combo box).
pub const EE_SCREENS_SK_MAX_PLAYER: u32 = 0x24;
/// The player tab's `FillTechLists()`.
pub const EE_SCREENS_SH_FILL_TECH_LISTS: u32 = 0x27;
/// The player tab's `SetPlayerCount(a)`.
pub const EE_SCREENS_SH_SET_PLAYER_COUNT: u32 = 0x28;
/// A combo box's list's `GetCurrentSelection` (the value it leaves).
pub const EE_SCREENS_SH_LIST_OF_COMBO_SELECTION: u32 = 0x29;
/// A new `GEBitmap` of texture `a` on the screen (`b` 0: `gScreenIndex`, 1: the form's manager's) -> the bitmap.
pub const EE_SCREENS_SH_NEW_BITMAP: u32 = 0x2d;
/// The bitmap `a`'s texture coordinates (left, top, right, bottom in `f`).
pub const EE_SCREENS_SH_BITMAP_COORDS: u32 = 0x2e;
/// The bitmap `a`'s `SetXYScale(f[0], f[1])`.
pub const EE_SCREENS_SH_BITMAP_SCALE: u32 = 0x2f;
/// The bitmap `a`'s `Dereference()`.
pub const EE_SCREENS_SH_BITMAP_RELEASE: u32 = 0x30;
/// The texture `a`'s width and height (`f[0]`, `f[1]`, as floats).
pub const EE_SCREENS_SH_TEXTURE_SIZE: u32 = 0x31;
/// A button's `SetNormalBitmap(a)`.
pub const EE_SCREENS_SH_SET_NORMAL: u32 = 0x32;
/// A button's `SetPressedBitmap(a)`.
pub const EE_SCREENS_SH_SET_PRESSED: u32 = 0x33;
/// A button's `SetBitmapDrawOffset(f[0], f[1])`.
pub const EE_SCREENS_SH_BITMAP_OFFSET: u32 = 0x34;
/// The editor's tab selection: `a` 0 posted (`PostSelectEditorTab` with a UI thread, else `SelectTab`), 1 direct
/// (`SelectTab`); `b` the flag << 32 | the tab.
pub const EE_SCREENS_SH_SELECT_TAB: u32 = 0x35;

pub(crate) fn make(kind: u32, args: &[i64]) -> Option<Box<dyn Kind>> {
    Some(match kind {
        EE_SCREENS_SK_MAX_PLAYER => Box::new(MaxPlayer),
        _ => return crate::screens::shells_tech::make(kind, args),
    })
}

/// `EESECBMaxPlayer`: the max players combo box; a choice sets the player count (the line + 2) first.
struct MaxPlayer;

impl Kind for MaxPlayer {
    fn name(&self) -> &'static CStr {
        c"EESECBMaxPlayer"
    }
    fn overrides(&self) -> u64 {
        1 << EE_SCREENS_SV_CHANGE_SELECTION
    }
    fn virt(&self, c: &Ctx, v: u32, a: i64, b: i64, f: &mut [f32; 4]) -> i64 {
        if v == EE_SCREENS_SV_CHANGE_SELECTION {
            let line = c.call(EE_SCREENS_SH_LIST_OF_COMBO_SELECTION, 0, 0) as u32;
            c.call(EE_SCREENS_SH_SET_PLAYER_COUNT, i64::from(line.wrapping_add(2)), 0);
        }
        c.base(v, a, b, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::RefCell;

    struct Rec {
        id: i64,
        answers: Vec<(u32, i64)>,
        calls: RefCell<Vec<(u32, i64, i64)>>,
    }

    impl ShellHost for Rec {
        fn call(&self, _ctl: Cpp, op: u32, a: i64, b: i64, f: &mut [f32; 4]) -> i64 {
            if op == EE_SCREENS_SH_ID {
                return self.id;
            }
            if op == EE_SCREENS_SH_TEXTURE_SIZE {
                f[0] = 256.0;
                f[1] = 128.0;
            }
            self.calls.borrow_mut().push((op, a, b));
            self.answers.iter().find(|x| x.0 == op).map_or(0, |x| x.1)
        }
    }

    fn rec(id: i64, answers: &[(u32, i64)]) -> Rec {
        Rec { id, answers: answers.to_vec(), calls: RefCell::new(Vec::new()) }
    }

    #[test]
    fn the_max_players_combo_sets_the_count_first() {
        let h = rec(1, &[(EE_SCREENS_SH_LIST_OF_COMBO_SELECTION, 4)]);
        let c = Ctx { ctl: core::ptr::null_mut(), host: &h };
        MaxPlayer.virt(&c, EE_SCREENS_SV_CHANGE_SELECTION, 0, 0, &mut [0.0; 4]);
        assert_eq!(
            *h.calls.borrow(),
            vec![
                (EE_SCREENS_SH_LIST_OF_COMBO_SELECTION, 0, 0),
                (EE_SCREENS_SH_SET_PLAYER_COUNT, 6, 0),
                (EE_SCREENS_SH_BASE + EE_SCREENS_SV_CHANGE_SELECTION, 0, 0)
            ]
        );
    }
}
