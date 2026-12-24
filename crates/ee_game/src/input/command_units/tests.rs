use super::*;
use crate::hud::hud_ctl::replay::{cases, editor_cases, f, flag, hex_f, Case, Replay};

fn digest(r: &EeScreensCommandUnitsFields) -> String {
    let base = digest_base(r);
    if r.editor {
        format!("{base} 1")
    } else {
        base
    }
}

fn digest_base(r: &EeScreensCommandUnitsFields) -> String {
    format!(
        "{} {} {} {} {} {} {} {} {} {}",
        f(r.down_location.x),
        f(r.down_location.y),
        f(r.position.x),
        f(r.position.y),
        f(r.position.z),
        f(r.facing),
        f(r.drawn_facing),
        flag(r.can_face),
        flag(r.has_facing),
        flag(r.drawn_has_facing)
    )
}

/// The record from a digest (after a call that re-entered the control: its nested `MouseMove` is not replayed).
fn load(s: &str) -> EeScreensCommandUnitsFields {
    let v: Vec<&str> = s.split(' ').collect();
    EeScreensCommandUnitsFields {
        down_location: EeScreensPoint { x: hex_f(v[0]), y: hex_f(v[1]) },
        position: EeScreensPoint3 { x: hex_f(v[2]), y: hex_f(v[3]), z: hex_f(v[4]) },
        facing: hex_f(v[5]),
        drawn_facing: hex_f(v[6]),
        can_face: v[7] == "1",
        has_facing: v[8] == "1",
        drawn_has_facing: v[9] == "1",
        // (the editor's golden: its flag after the original's ten)
        editor: v.get(10) == Some(&"1"),
    }
}

#[test]
fn replays_the_golden() {
    let all = cases(3);
    assert!(all.len() > 50, "{} command cases", all.len());
    assert!(replay(&all, false) > 300);
}

#[test]
fn replays_the_editors_golden() {
    let all = editor_cases(4);
    assert!(all.len() > 50, "{} editor command cases", all.len());
    assert!(replay(&all, true) > 300);
}

/// The cases replayed (`editor`: the scenario editor's control) -> the calls.
fn replay(all: &[Case], editor: bool) -> usize {
    let mut calls = 0;
    for (n, case) in all.iter().enumerate() {
        let rec = Rec::new(EeScreensCommandUnitsFields { editor, ..Default::default() });
        init(&rec);
        assert_eq!(rec.get(digest), case.init.record, "case {n} init");
        for (i, call) in case.calls.iter().enumerate() {
            let ctx = format!("case {n} call {i} {:?}", call.what);
            let mut h = Replay::new(call, ctx.clone());
            let at = || (hex_f(&call.what[1]), hex_f(&call.what[2]));
            let result = match call.what[0].as_str() {
                "S" => {
                    let (x, y) = at();
                    start(&rec, &mut h, x, y);
                    0
                }
                "M" => {
                    let (x, y) = at();
                    mouse_move(&rec, &mut h, x, y)
                }
                "R" => mouse_r_up(&rec, &mut h),
                "C" => copy_data(&rec, &mut h),
                _ => draw(&rec, &mut h),
            };
            h.done();
            assert_eq!(result, call.result, "{ctx}");
            if call.what[0] == "S" {
                rec.set(|fields| *fields = load(&call.record));
            }
            assert_eq!(rec.get(digest), call.record, "{ctx}");
            calls += 1;
        }
    }
    calls
}

/// The categories that take a facing: a lone citizen does, a lone building does not.
#[test]
fn a_citizen_takes_a_facing_a_building_not() {
    for (category, can) in [(6, true), (2, false), (0x15, true), (0x22, false)] {
        struct World(i64);
        impl HudHost for World {
            fn op(&mut self, op: u32, _a: i64, _b: i64, _f: &mut [f32]) -> i64 {
                match op {
                    EE_SCREENS_CU_GROUP_COUNT => 1,
                    EE_SCREENS_CU_POINT_AT => 1,
                    EE_SCREENS_CU_CATEGORY => self.0,
                    _ => 0,
                }
            }
        }
        let rec = Rec::new(EeScreensCommandUnitsFields::default());
        start(&rec, &mut World(category), 10.4, 20.5);
        assert_eq!(rec.get(|fields| fields.can_face), can, "category {category}");
        assert_eq!(rec.get(|fields| (fields.down_location.x, fields.down_location.y)), (10.0, 20.0));
    }
}
