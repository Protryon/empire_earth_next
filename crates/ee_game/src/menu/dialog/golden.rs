//! The message box against the real C++: a scratch driver (`build/sc13/dlg_driver.cpp`) ran the unmodified
//! `EEUIFError.cpp` (`Display*`, `Open` with its `Layout*`) over fake controls, a fake layout utility, the fonts and
//! window sizes it drew, printing every toolkit call and each control's state after. `golden_dialog.txt` is the host
//! log of 2,000 cases: per case the kind shown (alignment, flag) and the mode opened, each followed by the host calls
//! `op a b answer`. The tests play the logged calls onto a box of their own and compare what it then shows with
//! [`Display`] and with the rectangles iced draws. `golden_dialog_construct.txt` is the same for the constructor.

use super::*;
use crate::iced_ui::modal_dialog as iced;

// the numbers of the original's controls, in the order it added them to its form
const LABEL: u32 = 0;
const OK: u32 = 1;
const NO: u32 = 2;
const CANCEL: u32 = 3;
const EDIT: u32 = 4;

const GOLDEN: &str = include_str!("../golden_dialog.txt");
const CONSTRUCT: &str = include_str!("../golden_dialog_construct.txt");

/// The logs' numbers. Controls: 0 the message label, 1 OK/Yes, 2 No, 3 Cancel, 4 the edit box.
mod op {
    /// (button, string id << 2 | reply) the button's text and reply; shows it.
    pub const BUTTON: u32 = 0;
    /// (control, shown).
    pub const SHOW: u32 = 1;
    /// (alignment) the label's alignment and text.
    pub const MESSAGE: u32 = 2;
    /// (flag) the edit box masked.
    pub const PASSWORD: u32 = 5;
    /// (kind) the mode `Open` lays out.
    pub const MODE: u32 = 6;
    /// The switch to the box.
    pub const SWITCH: u32 = 7;
    /// (left | right << 16, top | bottom << 16) a layout, in 1024ths and 768ths of the window.
    pub const CALC: u32 = 8;
    /// (control) the layout onto the control.
    pub const PLACE: u32 = 9;
    /// (side) -> the layout's side, as a float's bits.
    pub const RECT: u32 = 11;
    /// (side, a float's bits) the layout's side.
    pub const SET_RECT: u32 = 12;
    /// (index, a float's bits) the constructor's next numbers.
    pub const FLOAT: u32 = 15;
    /// (alignment) the constructor's alignment of the label.
    pub const ALIGN: u32 = 18;
    /// The constructor's background: floats left, right, top, bottom, then its colour.
    pub const BACKGROUND: u32 = 23;
}

type Call = [u32; 4];

fn call(line: &str) -> Call {
    let numbers: Vec<u32> = line.trim().split(' ').map(|x| x.parse().unwrap()).collect();
    numbers.try_into().unwrap()
}

/// The log as (header, calls) blocks.
fn blocks() -> Vec<(&'static str, Vec<Call>)> {
    let mut out: Vec<(&'static str, Vec<Call>)> = Vec::new();
    for line in GOLDEN.lines() {
        if line.starts_with(' ') {
            out.last_mut().unwrap().1.push(call(line));
        } else {
            out.push((line, Vec::new()));
        }
    }
    out
}

fn display(kind: u32, flag: bool) -> Display {
    match kind {
        0 => Display::Message { show_ok: flag },
        1 => Display::Question,
        2 => Display::YesNoCancel,
        3 => Display::Prompt { masked: flag },
        4 => Display::Cancel,
        _ => panic!("kind {kind}"),
    }
}

fn reply(number: u32) -> Reply {
    match number {
        0 => Reply::None,
        1 => Reply::First,
        2 => Reply::Second,
        3 => Reply::EditText,
        _ => panic!("reply {number}"),
    }
}

/// What the original's `Display*` leaves on the box: every control's text and visibility as its calls set them.
#[test]
fn each_kind_shows_what_the_original_showed() {
    let mut kinds = [0u32; 5];
    for (header, calls) in &blocks() {
        let words: Vec<&str> = header.split(' ').collect();
        if words[0] != "case" {
            continue;
        }
        assert_eq!(words[2], "show");
        let (kind, alignment, flag): (u32, u32, _) = (words[3].parse().unwrap(), words[4].parse().unwrap(), words[5]);
        kinds[kind as usize] += 1;
        let display = display(kind, flag == "1");
        // each control is set in every kind but the edit box's mask, which only the prompt shows
        let mut buttons: [Option<(bool, Option<Button>)>; 3] = [None; 3];
        let (mut edit, mut masked, mut mode, mut switched, mut aligned) = (None, false, None, false, None);
        for &[op, a, b, _] in calls {
            match op {
                op::BUTTON => {
                    let button = Button { caption: b >> 2, reply: reply(b & 3) };
                    buttons[a as usize - 1] = Some((true, Some(button)));
                }
                op::SHOW if a == EDIT => edit = Some(b == 1),
                op::SHOW => {
                    let button = &mut buttons[a as usize - 1];
                    *button = Some((b == 1, button.and_then(|(_, button)| button)));
                }
                op::MESSAGE => aligned = Some(a),
                op::PASSWORD => masked = a == 1,
                op::MODE => mode = Some(a),
                op::SWITCH => switched = true,
                _ => {}
            }
        }
        let shown = buttons.map(|button| {
            let (visible, button) = button.expect("a control left as it was");
            visible.then(|| button.expect("a shown button without a text"))
        });
        assert_eq!(display.buttons(), shown, "{header}");
        assert_eq!(edit, Some(display.mode() == iced::DialogMode::Password), "{header}");
        assert_eq!(masked, display == Display::Prompt { masked: true }, "{header}");
        assert_eq!((aligned, mode, switched), (Some(alignment), Some(kind), true), "{header}");
    }
    assert_eq!(kinds.iter().sum::<u32>(), 2000);
    assert!(kinds.iter().all(|&k| k > 300), "{kinds:?}");
}

/// The original's layout (left, top, right, bottom as shares of the window) for each mode, against iced's.
#[test]
fn each_mode_is_laid_out_as_the_original() {
    let mut modes = [0u32; 7];
    let (mut centred, mut not_centred) = (0, 0);
    for (header, calls) in &blocks() {
        let Some(mode) = header.strip_prefix("open ") else { continue };
        let mode: usize = mode.parse().unwrap();
        modes[mode] += 1;
        let mut layout = None;
        let mut placed = Vec::new();
        for &[op, a, b, _] in calls {
            match op {
                op::CALC => {
                    let across = |v: u32| v as f32 / 1024.0;
                    let down = |v: u32| v as f32 / 768.0;
                    layout = Some([across(a & 0xffff), down(b & 0xffff), across(a >> 16), down(b >> 16)]);
                }
                op::PLACE => placed.push((a, layout.take().expect("a layout"))),
                _ => {}
            }
        }
        let expected: &[(u32, [f32; 4])] = match mode {
            0 => &[(OK, iced::RECT_BTN_CENTER), (LABEL, iced::RECT_LABEL)],
            1 => &[(OK, iced::RECT_BTN_Q_YES), (NO, iced::RECT_BTN_Q_NO), (LABEL, iced::RECT_LABEL)],
            2 => &[
                (OK, iced::RECT_BTN_YNC_YES),
                (NO, iced::RECT_BTN_YNC_NO),
                (CANCEL, iced::RECT_BTN_YNC_CANCEL),
                (LABEL, iced::RECT_LABEL),
            ],
            3 => &[(OK, iced::RECT_BTN_CENTER), (LABEL, iced::RECT_LABEL_PASSWORD), (EDIT, iced::RECT_EDIT)],
            4 => &[(CANCEL, iced::RECT_BTN_CENTER), (LABEL, iced::RECT_LABEL)],
            // (no kind's mode)
            _ => &[],
        };
        assert_eq!(placed, expected, "{header}");
        if mode == 0 {
            // a message's few lines are centred: the label's top moves down
            let top = calls.iter().find(|c| c[0] == op::RECT && c[1] == 1).unwrap()[3];
            let set = calls.iter().find(|c| c[0] == op::SET_RECT && c[1] == 1).unwrap()[2];
            if top == set {
                not_centred += 1;
            } else {
                centred += 1;
            }
        }
    }
    assert_eq!(modes.iter().sum::<u32>(), 2000);
    assert!(modes.iter().all(|&m| m > 20), "{modes:?}");
    assert!(centred > 50 && not_centred > 50, "{centred} {not_centred}");
}

/// The constructor's message alignment and gold-framed background.
#[test]
fn the_panel_is_the_originals() {
    let mut lines = CONSTRUCT.lines();
    assert_eq!(lines.next(), Some("construct"));
    let mut floats = [0.0f32; 9];
    let (mut centred, mut panels) = (0, 0);
    for [op, a, b, _] in lines.map(call) {
        match op {
            op::FLOAT => floats[a as usize] = f32::from_bits(b),
            op::ALIGN => {
                assert_eq!(a, 1);
                centred += 1;
            }
            op::BACKGROUND => {
                let [left, right, top, bottom, red, green, blue, ..] = floats;
                assert_eq!([left, top, right, bottom], iced::RECT_PANEL);
                assert_eq!(iced_core::Color::from_rgb(red, green, blue), iced::PARCHMENT_BG);
                panels += 1;
            }
            _ => {}
        }
    }
    assert_eq!((centred, panels), (1, 1));
}
