//! The list box's golden (`golden_listobj.txt`): the first sequences the round-15 driver (`build/ui15`) printed over
//! the template's statements at the census commit (lle/UIListBox.h over the list record FFI and draw_ffi's list
//! functions), replayed op for op against the Rust list box: the constructor's parts and first scroll bar check,
//! the lines' insertions and deletions, the copies and draws, the key repeat, the mouse, the scroll bar's creation
//! and removal, and the virtuals re-entering (`do` lines). UI round 15 (the lines Rust's): the per-`T` copy op (194)
//! left the golden, the copy being this object's, and the four `ProcessDown`..`ProcessEnd` ops (195 with `a` 0..3)
//! became one op each (900..903). LLE/UI round 9 (the template's virtuals a kind's match in Rust): the ops of the
//! once-virtual members the C++ answered by calling the base back (192 ChangeSelectionIndex, 193 ClearSelection, 900
//! ProcessDown, 901 ProcessUp, 21 ButtonDown) left with their `do` lines, the base's lines kept in place; 22
//! (ButtonUp) is the base's FireTriggerEvent(kControlTriggerButtonUp), op 10.

use super::*;
use crate::obj::replay::Replay;
use crate::obj::write_buf;

const GOLDEN: &str = include_str!("golden_listobj.txt");

impl EeUiList {
    fn draw_polygons(&self) -> isize {
        // the focus rectangle's line (a GELine local of the original's DrawPolygons, made in its colour first)
        let line = self.op(Op::LineCreate, 1, 0);
        let mut c = color_buf(self.copied_focused_color.get());
        crate::geometry::line_set_color(line, [c[0], c[1], c[2]], || {
            self.host.op_f(Op::LineSetColor, line, 0, 0, 0, &mut c)
        });
        let mut result = self.op(Op::BaseDrawPolygons, 0, 0);
        let f = self.fields();
        if f.copied_scroll_bar_visible {
            result = self.op(Op::PartDrawPolygons, self.bar.get(), 0);
        }
        if f.copied_has_selection {
            result = self.op(Op::RhombusDraw, self.copied_selected, 0);
            if f.copied_has_focus {
                let r = crate::geometry::rhombus_rect(self.copied_selected, || {
                    self.host.get_rect(Op::RhombusRect, self.copied_selected)
                });
                for (s, e) in draw::list_focus_lines(&r) {
                    let mut p = [s.x, s.y, e.x, e.y];
                    crate::geometry::line_set_points(line, p, || {
                        self.host.op_f(Op::LineSetPoints, line, 0, 0, 0, &mut p)
                    });
                    result = self.op(Op::LineDraw, line, 0);
                }
            }
        }
        self.op(Op::LineDelete, line, 0);
        result
    }

    fn draw_scroll_bar_text(&self) -> isize {
        if self.fields().copied_scroll_bar_visible {
            self.op(Op::PartDrawText, self.bar.get(), 0)
        } else {
            0
        }
    }
}

unsafe fn dispatch(target: *const c_void, call: u32, a: isize, b: isize, f: *mut f32) -> isize {
    use EeUiListCall as C;
    // SAFETY: the replay owns the target and supplies four live floats for this call.
    let Some(list) = (unsafe { &*target.cast::<Option<ListRef>>() }).as_ref() else { return 0 };
    // The golden includes retired UIListBox forwarders. Replay their operations here
    // and map the remaining tags explicitly so an unknown number cannot produce an invalid enum.
    let call = match call {
        1 => return list.copy_data(),
        2 => return list.draw_polygons(),
        3 => {
            list.draw_scroll_bar_text();
            list.op(Op::DrawCountDecrement, 0, 0);
            return 0;
        }
        4 => return list.draw_scroll_bar_text(),
        7 => {
            list.update(|r| r.has_selection = false);
            return 0;
        }
        8 => {
            list.list(|l| l.cleared());
            return 0;
        }
        9 => {
            list.list(|l| l.deleted_line(a as u32));
            return 0;
        }
        10 => {
            list.list(|l| l.inserted(a as u32));
            return 0;
        }
        21 => {
            list.list(|l| l.down());
            return 0;
        }
        24 => {
            list.list(|l| l.up());
            return 0;
        }
        30 => return list.copied_selected,
        34 => return list.fields().has_selection as isize,
        35 => {
            list.update(|r| r.auto_select = a != 0);
            return 0;
        }
        39 => return list.fields().auto_select as isize,
        40 => return list.fields().copied_has_selection as isize,
        41 => {
            list.update(|r| r.copied_has_selection = a != 0);
            return 0;
        }
        42 => {
            list.update(|r| r.copied_has_focus = a != 0);
            return 0;
        }
        43 | 44 => {
            let color = if call == 43 { list.focused_color.get() } else { list.copied_focused_color.get() };
            // SAFETY: four live output floats.
            unsafe { write_buf(f, color_buf(color)) };
            return 0;
        }
        45 => {
            // SAFETY: four live input floats.
            let [r, g, b, _] = unsafe { read_buf(f) };
            list.copied_focused_color.set([r, g, b]);
            return 0;
        }
        46 => {
            // SAFETY: the golden records the rectangle's value using four output floats.
            unsafe { write_buf(f, crate::obj::rect_buf(list.copy_text.get())) };
            return 0;
        }
        47 => return list.fields().draw_line_count as isize,
        5 => C::ChangeSelectionIndex,
        6 => C::ChangeWidth,
        11 => C::CheckScrollBar,
        12 => C::SetLocation,
        13 => C::SetScrollBarBgOpacity,
        14 => C::SetScrollBarBgColor,
        15 => C::UpdateKeyboard,
        16 => C::ButtonDown,
        17 => C::MouseLButtonDown,
        18 => C::MouseLButtonUp,
        19 => C::MouseDoublePressed,
        20 => C::MouseMove,
        22 => C::ProcessEnd,
        23 => C::ProcessHome,
        25 => C::TabbedFrom,
        26 => C::MouseWheelTurned,
        27 => C::DisplayLine,
        28 => C::SetScrollValue,
        29 => C::SelectedBackground,
        31 => C::NumberLinesDisplayed,
        32 => C::ScrollBar,
        33 => C::ScrollBarCaptured,
        36 => C::SetFocusedRectColor,
        37 => C::LineHeight,
        38 => C::SelectionIndex,
        _ => panic!("unknown list replay operation {call}"),
    };
    // SAFETY: the list lives throughout this call and f points at four live floats.
    unsafe { ee_ui_list_call(list, call, a, b, f) }
}

/// Replays a list box golden: `new LINE_HEIGHT AUTO_SELECT BORDER VARIANT` makes the box (and runs the C++
/// constructor's `CheckScrollBar`).
fn replay(golden: &str) -> usize {
    let r = Replay::new(golden, dispatch);
    let slot: *mut Option<ListRef> = Box::into_raw(Box::new(None));
    r.target.set(slot as *const c_void);
    r.run(|r, w| match w[0] {
        "new" => {
            let (o, h) = r.host();
            let line_height: u32 = w[1].parse().unwrap();
            let auto = w[2] == "1";
            let border: u32 = w[3].parse().unwrap();
            let l = std::sync::Arc::new(EeUiList::new(Host::new(o, h), line_height, auto, border));
            let mut f = [0.0f32; 4];
            // SAFETY: made above
            unsafe { ee_ui_list_call(&l, EeUiListCall::CheckScrollBar, 0, 0, f.as_mut_ptr()) };
            unsafe { *slot = Some(l) };
            true
        }
        "free" => {
            if let Some(l) = unsafe { (*slot).take() } {
                ee_ui_list_free(&l);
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
fn the_golden_replays() {
    let n = replay(GOLDEN);
    // (LLE/UI round 9: the once-virtual members' ops and their `do` lines left the golden, ~600 lines)
    assert!(n > 2_500, "only {n} lines checked");
}

#[test]
#[should_panic(expected = "golden line")]
fn a_changed_line_count_fails() {
    // the first box given one line fewer before its constructor's scroll bar check
    let changed = GOLDEN.replacen("set 191 0 9 ", "set 191 0 8 ", 1);
    assert_ne!(changed, GOLDEN);
    replay(&changed);
}

#[test]
#[should_panic(expected = "golden line")]
fn a_changed_border_fails() {
    // the first box made with another border thickness
    let changed = GOLDEN.replacen("new 16 1 2 0", "new 16 1 1 0", 1);
    assert_ne!(changed, GOLDEN);
    replay(&changed);
}

#[test]
fn the_sort_order_folds_case() {
    // SAFETY: NUL-terminated literals
    unsafe {
        assert!(ee_ui_text_less_no_case(c"apple".as_ptr(), c"Banana".as_ptr()));
        assert!(!ee_ui_text_less_no_case(c"banana".as_ptr(), c"Apple".as_ptr()));
    }
}

// ---- the lines (UI round 15): boxed numbers through a fake line type

unsafe extern "C" fn make() -> *mut c_void {
    Box::into_raw(Box::new(0u32)) as *mut c_void
}
unsafe extern "C" fn clone(l: *const c_void) -> *mut c_void {
    // SAFETY: a boxed number
    Box::into_raw(Box::new(unsafe { *(l as *const u32) })) as *mut c_void
}
unsafe extern "C" fn free(l: *mut c_void) {
    // SAFETY: made by make or clone
    drop(unsafe { Box::from_raw(l as *mut u32) });
}
unsafe extern "C" fn assign(to: *mut c_void, from: *const c_void) {
    // SAFETY: boxed numbers
    unsafe { *(to as *mut u32) = *(from as *const u32) };
}
unsafe extern "C" fn text(_: *const c_void) -> *const c_char {
    core::ptr::null()
}
unsafe extern "C" fn from_text(_: *const c_char) -> *mut c_void {
    core::ptr::null_mut()
}
unsafe extern "C" fn less(_: *mut c_void, a: *const c_void, b: *const c_void) -> bool {
    // SAFETY: boxed numbers
    unsafe { *(a as *const u32) < *(b as *const u32) }
}
unsafe extern "C" fn eq(a: *const c_void, b: *const c_void) -> bool {
    // SAFETY: boxed numbers
    unsafe { *(a as *const u32) == *(b as *const u32) }
}

/// A host answering every op 0 but the line count (the virtual `GetNumLines`), read from the object.
unsafe fn host(o: *mut c_void, op: Op, _: isize, _: isize, _: isize, _: isize, _: *mut f32) -> isize {
    if op == Op::ListNumLines && !o.is_null() {
        // SAFETY: the test's list (set below)
        return unsafe { (*(o as *const EeUiList)).line_count() as isize };
    }
    0
}

fn numbers(o: &EeUiList) -> Vec<u32> {
    // SAFETY: boxed numbers
    (0..o.line_count()).map(|i| unsafe { *(o.line(i) as *const u32) }).collect()
}

#[test]
fn the_lines_are_owned_inserted_found_and_freed() {
    let ops = EeUiLineOps { make, clone, free, assign, text, from_text, wide: false };
    let data = [5u32, 1, 9];
    let mut o = EeUiList::new(Host::new(core::ptr::null_mut(), Some(host)), 16, true, 2);
    // SAFETY: three numbers
    unsafe { o.set_lines(ops, data.as_ptr() as *const c_void, 3, 4) };
    let o = Box::new(o);
    assert_eq!(numbers(&o), [5, 1, 9]);
    let shown = o.copy.borrow().len();
    let n = 7u32;
    // SAFETY: a number; the halving search over [1, 9] from index 1 puts 7 before 9
    unsafe { o.insert(&n as *const u32 as *const c_void, 1, core::ptr::null_mut(), Some(less)) };
    assert_eq!(numbers(&o), [5, 1, 7, 9]);
    // SAFETY: a number; no predicate: at the index
    unsafe { o.insert(&n as *const u32 as *const c_void, 0, core::ptr::null_mut(), None) };
    assert_eq!(numbers(&o), [7, 5, 1, 7, 9]);
    o.delete_line(1);
    assert_eq!(numbers(&o), [7, 1, 7, 9]);
    let nine = 9u32;
    // SAFETY: numbers
    assert_eq!(unsafe { o.find(&nine as *const u32 as *const c_void, eq) }, Some(3), "the object's own lines");
    o.copy_lines(shown + 2, 1, 3);
    assert_eq!(o.copy.borrow().len(), shown + 2);
    let copy = o.copy.borrow();
    // SAFETY: each copied entry is a boxed u32.
    assert_eq!(unsafe { (*(copy[0] as *const u32), *(copy[1] as *const u32)) }, (1, 7));
    drop(copy);
    assert!(o.line(99).is_null());
    o.delete_all();
    assert_eq!(o.line_count(), 0);
    ee_ui_list_free(&o);
}
