//! The form object's tests: its golden (the census commit's UIForm over random call sequences, `build/ui16`), the
//! first 25 sequences replayed, and a changed answer that must fail.

use super::*;
use crate::obj::replay::Replay;

const GOLDEN: &str = include_str!("golden_formobj.txt");

/// The driver's music file names (`SetMusicFileName` and the record's), NUL-terminated (the last one's accent is the
/// driver source's UTF-8 read as Windows-1252 and written back as UTF-8: two non-ASCII characters).
const MUSIC: [&[u8]; 4] = [b"\0", b"none\0", b"music/menu.mp3\0", "musique/th\u{c3}\u{a8}me.mp3\0".as_bytes()];

fn fnv(bytes: &[u8]) -> isize {
    let mut h: u32 = 2166136261;
    for &b in bytes.iter().take_while(|&&b| b != 0) {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    h as isize
}

/// Only operations in the surviving trace are legal here. Referencing the
/// variants by name makes an accidental deletion a build error.
fn replay_call(id: u32) -> Option<EeUiFormCall> {
    use EeUiFormCall::*;
    #[rustfmt::skip]
    let calls = [
        Activate, Deactivate, Close, Open, CopyData, DrawPolygons, DrawText, DrawBackground, RelayoutForm, SetHelpTextPopupLocation,
        UpdateKeyboard, UpdateMouse, SetRectangle, AddClipRectangle, AddControl, AddDatabaseControl,
        ReserveControlIndex, AddDrawControl, AddEvent, AddHotKey, AddHotKeyEvents, AddHotKeyEvents2, AddHotKeyBuild,
        ClearAllClipRectangles, DrawClippedText, AvailableIndex, ControlById, EntityGroupById, ToolTipShadow,
        LockDraw, RedrawIntersectControls, RemoveAllHotKeys, RemoveAllHotKeysForAGroup, RemoveControl,
        RemoveHotKeyKeys, RemoveHotKeyAt, SetAllControlsDirty, SetEvent, SetFormEvent, SetFormManager,
        SetHelpTextLabel, SetHelpTextTimeDelay, SetHotKeyGroupEnabled, SetLayout, SetMusicFileName, SetPopup,
        SetTabbing, SetTabStop, SetUseToolTips, ShiftTab, Tab, UpdateHelpString, UpdateMouseLocation,
        SetKeyboardCaptured, SetMouseCaptured, SetMouseOverControl, UpdateHelpText, CheckedRadioButton,
        AddCopyDirtyRectangle, AddDirtyRectangle, Control, DesignedHeight, EntityGroup, FadeOpacity, Event, FormId,
        FormManager, HelpTextLabel, HowLongOpen, KeyboardCaptured, MouseCaptured, UseExclusiveCoords, Manager,
        MouseLocation, MouseOverControl, MusicFileName, Rectangle, TabbingOn, DrawToolTipShadow,
        SetDrawToolTipShadow,
    ];
    calls.into_iter().find(|call| *call as u32 == id)
}

#[test]
fn rejects_retired_form_operations() {
    assert_eq!(replay_call(32), Some(EeUiFormCall::ControlById));
    assert_eq!(replay_call(40), Some(EeUiFormCall::RemoveAllHotKeysForAGroup));
    for retired in [0, 14, 31, 41, 60, 95, u32::MAX] {
        assert_eq!(replay_call(retired), None);
    }
}

unsafe fn dispatch(target: *const c_void, call: u32, a: isize, b: isize, f: *mut f32) -> isize {
    let call = replay_call(call).unwrap_or_else(|| panic!("unknown form operation {call}"));
    // SetMusicFileName's bytes travel as their hash
    let a = if call == EeUiFormCall::SetMusicFileName {
        MUSIC.iter().find(|m| fnv(m) == a).expect("a driver music name").as_ptr() as isize
    } else {
        a
    };
    // SAFETY: the target is the live form the test made; `f` is four live floats
    let r = unsafe { (*(target as *const EeUiForm)).call(call, a, b, f) };
    // the address answers as their values (the driver's ObjCall)
    // SAFETY: the addresses are the form's live members
    unsafe {
        match call {
            EeUiFormCall::MouseLocation => {
                let p = *(r as *const UiPoint);
                write_buf(f, [p.x, p.y, read_buf(f)[2], read_buf(f)[3]]);
                0
            }
            EeUiFormCall::Rectangle => {
                write_buf(f, crate::obj::rect_buf(*(r as *const UiRect)));
                0
            }
            EeUiFormCall::MusicFileName => fnv(core::ffi::CStr::from_ptr(r as *const c_char).to_bytes()),
            _ => r,
        }
    }
}

fn hexf(w: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(w, 16).expect("hex float"))
}

/// Replays a golden -> the lines checked.
fn run(golden: &str) -> usize {
    // Project the original trace onto the surviving form calls. Retired backgrounds also
    // emitted callbacks during live operations such as opening and releasing a form.
    let mut lines = golden.lines();
    let mut trace = String::new();
    while let Some(line) = lines.next() {
        let mut words = line.split_whitespace();
        match (words.next(), words.next()) {
            (Some("call"), Some("8" | "14" | "26" | "27" | "28" | "31" | "36" | "41" | "60")) => {
                lines.find(|l| l.starts_with("ret ")).expect("background reply");
            }
            (Some("op"), Some("259" | "260" | "261" | "262" | "263" | "264" | "265")) => {
                assert!(lines.next().unwrap().starts_with("= "));
            }
            _ => {
                trace.push_str(line);
                trace.push('\n');
            }
        }
    }
    let replay = Replay::new(&trace, dispatch);
    let mut form: Option<Box<EeUiForm>> = None;
    replay.run(|r, w| match w[0] {
        "new" => {
            let n = |i: usize| w[i].parse::<i64>().expect("an integer");
            let (obj, f) = r.host();
            let host = Host::new(obj, f);
            let made = if n(1) == 1 {
                EeUiForm::replay(host, n(2) as u32, n(3) as u32, 0x77, n(4) as u32, n(5) != 0)
            } else {
                let spec = FormSpec {
                    music: MUSIC[n(6) as usize].to_vec(),
                    form_id: n(4) as u32,
                    control_count: n(2) as u32,
                    control_group_count: n(3) as u32,
                    layout: Layout {
                        left_offset: hexf(w[15]),
                        right_offset: hexf(w[16]),
                        bottom_offset: hexf(w[18]),
                        top_offset: hexf(w[17]),
                        left_type: n(11) as u32,
                        right_type: n(12) as u32,
                        top_type: n(13) as u32,
                        bottom_type: n(14) as u32,
                    },
                    designed_width: 800,
                    designed_height: 600,
                    help_text_time_delay: n(7) as u32,
                    tabbing_on: n(9) != 0,
                    use_tool_tips: n(8) != 0,
                    use_exclusive_coords: n(10) != 0,
                };
                EeUiForm::with_layout(host, 0x77, spec, n(5) != 0)
            };
            let b = Box::new(made);
            r.target.set(&*b as *const EeUiForm as *const c_void);
            form = Some(b);
            true
        }
        "free" => {
            form.take().expect("a form").release();
            true
        }
        _ => false,
    });
    replay.checked.get()
}

#[test]
fn replays_the_census_forms_golden() {
    let checked = run(GOLDEN);
    assert!(checked > 3_000, "{checked} lines checked");
}

#[test]
#[should_panic]
fn a_changed_group_handle_fails() {
    // the first group the form makes answers another handle: the ops naming it differ
    let i = GOLDEN.find("\n= 8192 ").expect("a group made");
    let changed = format!("{}\n= 8193 {}", &GOLDEN[..i], &GOLDEN[i + 8..]);
    run(&changed);
}

#[test]
#[should_panic]
fn a_changed_control_index_fails() {
    // a control's index answers another slot: the form files it elsewhere
    let i = GOLDEN.find("\nset 205 4096 0 ").expect("the first control's index");
    let changed = format!("{}\nset 205 4096 1 {}", &GOLDEN[..i], &GOLDEN[i + 16..]);
    run(&changed);
}

#[test]
fn a_form_without_a_host_answers_its_getters() {
    let f = EeUiForm::replay(Host::new(core::ptr::null_mut(), None), 3, 2, 0, 7, true);
    // SAFETY: no float buffer
    unsafe {
        assert_eq!(f.call(EeUiFormCall::ControlCount, 0, 0, core::ptr::null_mut()), 3);
        assert_eq!(f.call(EeUiFormCall::FormId, 0, 0, core::ptr::null_mut()), 7);
        assert_eq!(f.call(EeUiFormCall::UseGdiForText, 0, 0, core::ptr::null_mut()), 1);
        assert_eq!(f.call(EeUiFormCall::ReserveControlIndex, 5, 0, core::ptr::null_mut()), 0);
        assert_eq!(f.call(EeUiFormCall::ControlCount, 0, 0, core::ptr::null_mut()), 6);
        assert_eq!(f.call(EeUiFormCall::AvailableIndex, 0, 0, core::ptr::null_mut()), -1);
    }
}

// The historical form trace includes calls into a native help label. Keep its
// event ordering in the replay host while the game publishes help to Iced.
impl EeUiForm {
    pub(super) fn publish_help(&self, restart: bool) {
        if restart {
            let label = self.with(|s| s.help_label);
            if label == 0 {
                return;
            }
            let poll = self.with(|s| s.help_poll);
            self.op(Op::PollStop, poll, 0);
            if self.with(|s| s.use_tool_tips && s.popup == s.help_label) {
                self.set_popup(0);
            }
            let label = self.with(|s| s.help_label);
            self.op(Op::FormCtlSetDisplayMode, label, HIDDEN as isize);
            let over = self.with(|s| s.mouse_over);
            if over != 0 && self.op(Op::FormHelpGet, over, 0) != 0 {
                let poll = self.with(|s| s.help_poll);
                self.op(Op::PollStart, poll, 0);
                let label = self.with(|s| s.help_label);
                self.op(Op::FormHelpSetText, label, 0);
            }
            return;
        }
        let (label, over) = self.with(|s| (s.help_label, s.mouse_over));
        if label == 0 || over == 0 {
            return;
        }
        self.op(Op::FormHelpGet, over, 0);
        let fitted_tip =
            self.with(|s| s.use_tool_tips && s.popup == s.help_label) && self.op(Op::FormLabelFit, label, 0) != 0;
        if fitted_tip {
            self.op(Op::FormCtlSetDisplayMode, label, HIDDEN as isize);
            self.set_popup(0);
            let label = self.with(|s| s.help_label);
            self.op(Op::FormHelpSetText, label, 0);
            self.update_help_text(true);
        } else {
            let label = self.with(|s| s.help_label);
            self.op(Op::FormHelpSetText, label, 0);
        }
    }
}

#[test]
fn activation_music_distinguishes_keep_stop_and_track_names() {
    let form = EeUiForm::replay(Host::new(core::ptr::null_mut(), None), 0, 0, 0, 11, true);
    assert!(form.activation_music().is_empty());
    form.set_activation_music(b"none\0");
    assert_eq!(form.activation_music(), b"none");
    form.set_activation_music("sounds/été.mp3".as_bytes());
    assert_eq!(form.activation_music(), "sounds/été.mp3".as_bytes());
    form.set_activation_music(b"\0unused");
    assert!(form.activation_music().is_empty());
}
