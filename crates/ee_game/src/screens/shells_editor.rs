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
/// The bitmap `a`'s `Dereference()`.
pub const EE_SCREENS_SH_BITMAP_RELEASE: u32 = 0x30;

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
        answers: Vec<(u32, i64)>,
        calls: RefCell<Vec<(u32, i64, i64)>>,
    }

    impl ShellHost for Rec {
        fn call(&self, _ctl: Cpp, op: u32, a: i64, b: i64, _f: &mut [f32; 4]) -> i64 {
            self.calls.borrow_mut().push((op, a, b));
            self.answers.iter().find(|x| x.0 == op).map_or(0, |x| x.1)
        }
    }

    fn rec(answers: &[(u32, i64)]) -> Rec {
        Rec { answers: answers.to_vec(), calls: RefCell::new(Vec::new()) }
    }

    #[test]
    fn the_max_players_combo_sets_the_count_first() {
        let h = rec(&[(EE_SCREENS_SH_LIST_OF_COMBO_SELECTION, 4)]);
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
