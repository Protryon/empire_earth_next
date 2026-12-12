//! The effect screen's remaining controls. The maker stores them in the shared effect
//! table in constructor order. Each group starts hidden and is freed in destructor order.

use crate::screens::editor_effects::{
    EE_SCREENS_SEET_A_COMBO, EE_SCREENS_SEET_A_ECOMBO, EE_SCREENS_SEET_A_LABEL, EE_SCREENS_SEET_A_LIST,
    EE_SCREENS_SEET_A_RADIO, EE_SCREENS_SEET_A_SCEN,
};
use crate::screens::editor_object::{EE_SCREENS_SEPL_COMBO_PLAIN, EE_SCREENS_SEPL_COMBO_SCENARIO};
use crate::screens::editor_players::{
    display, EeScreensSeplCtl, Maker, SeplHost, EE_SCREENS_SEPL_FG, EE_SCREENS_SEPL_LABEL, EE_SCREENS_SEPL_LIST_COMBO,
    EE_SCREENS_SEPL_OP_DELETE, EE_SCREENS_SEPL_RADIO, EE_SCREENS_SEPL_UNIT_LIST,
};

/// The control slot i0, i1 (array, index) of the controls p0: its handle into p2's first word, or (i2 = 1) set to
/// the handle p2.
pub const EE_SCREENS_SEET_OP_SLOT: u32 = 94;

/// The maker's combo box kinds of the two screens (`EeScreensSeplCtl::extra[0]` of an `EE_SCREENS_SEPL_LIST_COMBO`):
/// `EESETSEComboBox` refreshes the effect on selection.
pub const EE_SCREENS_SEPL_COMBO_EFFECT: i32 = 6;
/// The maker's list kind (`EeScreensSeplCtl::extra[0]` of an `EE_SCREENS_SEPL_UNIT_LIST`): a `UILBString` with the
/// constructor's flag set and a border of 2 (the effect controls' two lists).
pub const EE_SCREENS_SEPL_LIST_EFFECT: i32 = 4;

/// `kSETriggerScreenTrigger`, `kSETriggerScreenCondition`, `kSETriggerScreenEffect` (a scenario combo box's
/// screen and mode).
const SCREEN_EFFECT: i32 = 2;

/// The effect screen's group on the trigger form.
const GROUP_EFFECT: u32 = 13;

/// The text boxes' and labels' opacity.
const BG: f32 = 0.4;

/// Each control reserves any following unused form slots before allocating its successor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlSlot {
    pub a: u32,
    pub k: u32,
    pub c: EeScreensSeplCtl,
    pub skip: u32,
}

fn slot(a: u32, k: u32, c: EeScreensSeplCtl) -> ControlSlot {
    ControlSlot { a, k, c, skip: 0 }
}

fn label(id: u32, group: u32) -> EeScreensSeplCtl {
    EeScreensSeplCtl::new(EE_SCREENS_SEPL_LABEL, id, 0.0, 0.0, 150.0, 20.0)
        .bg(BG)
        .flags(EE_SCREENS_SEPL_FG)
        .group(group)
}

/// A combo box of the kind `kind`, `w` wide (no lines, a border of 2, its list always dirty).
fn combo(kind: i32, id: u32, w: f32, group: u32) -> EeScreensSeplCtl {
    EeScreensSeplCtl::new(EE_SCREENS_SEPL_LIST_COMBO, id, 0.0, 0.0, w, 20.0)
        .bg(1.0)
        .bg2(BG)
        .flags(EE_SCREENS_SEPL_FG)
        .extra([kind, 0, 2, 1])
        .group(group)
}

/// A scenario combo box of the screen `screen` listing the mode `mode`.
fn scenario(id: u32, screen: i32, mode: u32, group: u32) -> EeScreensSeplCtl {
    let mut c = combo(EE_SCREENS_SEPL_COMBO_SCENARIO, id, 290.0, group);
    c.number = screen;
    c.string = mode;
    c
}

fn radio(id: u32, w: f32, group: u32) -> EeScreensSeplCtl {
    EeScreensSeplCtl::new(EE_SCREENS_SEPL_RADIO, id, 0.0, 0.0, w, 20.0).bg(BG).group(group)
}

/// `EESETSEffectControls`' constructor as a table, in its order: 13 labels, 4 combo boxes, 2 effect
/// combo boxes, 4 scenario combo boxes (modes 0, 3, 3, 4), 6 radio buttons (an index skipped after each pair), 4 reserved slider indices, 2
/// lists (group 13).
pub fn effect_controls() -> Vec<ControlSlot> {
    let g = GROUP_EFFECT;
    let mut t = Vec::new();
    t.extend((0..13).map(|k| slot(EE_SCREENS_SEET_A_LABEL, k, label(0x96a + k, g))));
    t.last_mut().unwrap().skip = 2; // Model-owned checkboxes at 189 and 190.
    t.extend((0..4).map(|k| slot(EE_SCREENS_SEET_A_COMBO, k, combo(EE_SCREENS_SEPL_COMBO_PLAIN, 0x997 + k, 290.0, g))));
    t.extend(
        (0..2).map(|k| slot(EE_SCREENS_SEET_A_ECOMBO, k, combo(EE_SCREENS_SEPL_COMBO_EFFECT, 0x99b + k, 290.0, g))),
    );
    let modes = [0u32, 3, 3, 4];
    t.extend((0..4).map(|k| slot(EE_SCREENS_SEET_A_SCEN, k, scenario(0x99d + k, SCREEN_EFFECT, modes[k as usize], g))));
    t.last_mut().unwrap().skip = 6; // Keep form indices 201..206 reserved for the original edit boxes.
    t.extend(
        (0..6).map(|k| ControlSlot { skip: k & 1, ..slot(EE_SCREENS_SEET_A_RADIO, k, radio(0x988 + k, 125.0, g)) }),
    );
    t.last_mut().unwrap().skip += crate::screens::editor_tscreen::sliders::COUNT as u32;
    t.last_mut().unwrap().skip += 3; // Player pickers formerly occupied indices 220..222.
    t.extend((0..2).map(|k| {
        let c = EeScreensSeplCtl::new(EE_SCREENS_SEPL_UNIT_LIST, 0x9bf + k, 0.0, 0.0, 150.0, 150.0)
            .bg(BG)
            .flags(EE_SCREENS_SEPL_FG)
            .extra([EE_SCREENS_SEPL_LIST_EFFECT, 0, 0, 0])
            .group(g);
        slot(EE_SCREENS_SEET_A_LIST, k, c)
    }));
    t
}

/// `EESETSEffectControls`' destructor's order: (array, count).
pub const EFFECT_DELETE_ORDER: [(u32, u32); 6] = [
    (EE_SCREENS_SEET_A_LABEL, 13),
    (EE_SCREENS_SEET_A_COMBO, 4),
    (EE_SCREENS_SEET_A_ECOMBO, 2),
    (EE_SCREENS_SEET_A_SCEN, 4),
    (EE_SCREENS_SEET_A_RADIO, 6),
    (EE_SCREENS_SEET_A_LIST, 2),
];

fn slot_get<H: SeplHost + ?Sized>(h: &mut H, controls: usize, a: u32, k: u32) -> usize {
    let mut out = 0usize;
    let (mut i, mut f) = ([a as i32, k as i32, 0, 0], [0.0f32; 4]);
    h.op(EE_SCREENS_SEET_OP_SLOT, [controls, 0, &mut out as *mut usize as usize], &mut i, &mut f);
    out
}

fn slot_set<H: SeplHost + ?Sized>(h: &mut H, controls: usize, a: u32, k: u32, control: usize) {
    let (mut i, mut f) = ([a as i32, k as i32, 1, 0], [0.0f32; 4]);
    h.op(EE_SCREENS_SEET_OP_SLOT, [controls, 0, control], &mut i, &mut f);
}

/// The table's controls made on `form` from the control index `*index` (advanced) through the maker's host `s`,
/// each stored into its member of `controls` through the types' host `h`, then hidden.
pub(crate) fn make_controls<S: SeplHost + ?Sized, H: SeplHost + ?Sized>(
    s: &mut S,
    h: &mut H,
    controls: usize,
    form: usize,
    index: &mut u32,
    table: &[ControlSlot],
) {
    for t in table {
        let control = {
            let mut m = Maker { h: &mut *s, form, index: *index };
            let control = m.make(t.c);
            *index = m.index;
            control
        };
        slot_set(h, controls, t.a, t.k, control);
        display(s, control, false);
        *index += t.skip;
    }
}

/// The controls deleted in the destructor's order `order`.
pub(crate) fn delete_controls<S: SeplHost + ?Sized, H: SeplHost + ?Sized>(
    s: &mut S,
    h: &mut H,
    controls: usize,
    order: &[(u32, u32)],
) {
    for &(a, n) in order {
        for k in 0..n {
            let control = slot_get(h, controls, a, k);
            let (mut i, mut f) = ([0i32; 4], [0.0f32; 4]);
            s.op(EE_SCREENS_SEPL_OP_DELETE, [control, 0, 0], &mut i, &mut f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_table_skips_an_index_after_each_radio_pair() {
        let t = effect_controls();
        assert_eq!(t.len(), 13 + 4 + 2 + 4 + 6 + 2);
        let skips: Vec<u32> = t.iter().filter(|s| s.skip == 1).map(|s| s.c.id).collect();
        assert_eq!(skips, vec![0x989, 0x98b]);
        assert_eq!(t.iter().find(|s| s.c.id == 0x98d).unwrap().skip, 8);
        let scen: Vec<u32> = t.iter().filter(|s| s.a == EE_SCREENS_SEET_A_SCEN).map(|s| s.c.string).collect();
        assert_eq!(scen, vec![0, 3, 3, 4]);
        assert!(!t.iter().any(|s| (0x9a6..=0x9a9).contains(&s.c.id)));
        assert_eq!(t.iter().find(|s| s.c.id == 0x9a0).unwrap().skip, 6);
        let n: u32 = EFFECT_DELETE_ORDER.iter().map(|o| o.1).sum();
        assert_eq!(n as usize, t.len());
    }

    /// A host recording the ops: the maker answers handles 1, 2, ...
    #[derive(Default)]
    struct Rec {
        ops: Vec<(u32, [usize; 3], [i32; 4])>,
        next: usize,
    }

    impl SeplHost for Rec {
        fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], _f: &mut [f32; 4]) -> i32 {
            if op == crate::screens::editor_players::EE_SCREENS_SEPL_OP_MAKE {
                self.next += 1;
                // SAFETY: the maker passes its out handle in p0
                unsafe { *(p[0] as *mut usize) = self.next };
                let c = unsafe { &*(p[1] as *const EeScreensSeplCtl) };
                self.ops.push((op, [0, 0, 0], [c.index as i32, c.id as i32, 0, 0]));
                return 0;
            }
            self.ops.push((op, p, *i));
            0
        }
    }

    #[test]
    fn make_stores_hides_and_advances_the_index() {
        let (mut s, mut h) = (Rec::default(), Rec::default());
        let mut index = 40;
        make_controls(&mut s, &mut h, 77, 5, &mut index, &effect_controls());
        assert_eq!(index, 40 + 49);
        // each control stored into its slot, then hidden
        assert_eq!(h.ops[0], (EE_SCREENS_SEET_OP_SLOT, [77, 0, 1], [EE_SCREENS_SEET_A_LABEL as i32, 0, 1, 0]));
        assert_eq!(s.ops[1].0, crate::screens::editor_players::EE_SCREENS_SEPL_OP_SET_DISPLAY);
        // the radios' indexes after the 31 controls before them: 31, 32, (skip) 34, 35, (skip) 37, 38
        let radios: Vec<i32> = s
            .ops
            .iter()
            .filter(|o| o.1 == [0, 0, 0] && (0x988..0x98e).contains(&o.2[1]))
            .map(|o| o.2[0] - 40)
            .collect();
        assert_eq!(radios, vec![31, 32, 34, 35, 37, 38]);
        let lists: Vec<_> = s.ops.iter().filter(|o| (0x9bf..=0x9c0).contains(&o.2[1])).map(|o| o.2[0] - 40).collect();
        assert_eq!(lists, vec![47, 48]);
    }
}
