//! UI manager state for the form stack, input events and layout.
//! The game initializes the manager before installing the HUD and keyboard bindings.
//!
//! The game and manager share the recursive frame lock while processing UI events and copying
//! frame data. Only the original C++ replay uses a separate draw pass and draw lock.

use core::ffi::c_void;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::manager::{self, EventHost, Form, StackHost, Trigger};
#[cfg(test)]
use crate::manager_media::{self, ImeCall, ImeHost};
#[cfg(test)]
use crate::manager_media::{Instance, MusicHost};
#[cfg(test)]
use crate::obj::buf_rect;
use crate::obj::{read_buf, rect_buf, write_buf, EeUiOp as Op, Host};
#[cfg(test)]
use crate::rect::UiPoint;
use crate::rect::UiRect;

/// The inward calls (the C++ shim's methods). Rectangles and points travel in `f`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiManagerCall {
    /// `AddDirtyRectangle(f, form a)`.
    #[cfg(test)]
    AddDirtyRectangle = 1,
    /// `AddEventToTrigger(event a, form b, entity c)`.
    AddEventToTrigger = 2,
    /// `AddForm(a)` (winspool.h maps the name AddForm).
    AppendForm = 3,
    /// `AddIMEResultString(*(const UWideString*)a)`.
    #[cfg(test)]
    AddImeResult = 4,
    /// `ChangeIMECandidateWindow(*(const UIIMECandidateList*)a)`: its style `b`, its count `c` -> OK.
    #[cfg(test)]
    ChangeCandidateWindow = 5,
    /// `ChangeIMECompositionString`: `a` the host's record of its three arguments -> the form's result.
    #[cfg(test)]
    ChangeComposition = 6,
    #[cfg(test)]
    CloseCandidateWindow = 7,
    #[cfg(test)]
    CloseComposition = 8,
    /// -> the last copy's result.
    #[cfg(test)]
    CopyData = 9,
    /// `CreateBitmapForScaledControl(bitmap a, f)` -> the new bitmap.
    #[cfg(test)]
    ScaledBitmap = 10,
    /// `CreateIMECandidateWindow(font a)`.
    #[cfg(test)]
    CreateCandidateWindow = 13,
    #[cfg(test)]
    DrawPolygons = 14,
    #[cfg(test)]
    DrawText = 15,
    /// The control bitmap `a` ([`Bitmap`]).
    #[cfg(test)]
    Bitmap = 16,
    #[cfg(test)]
    CandidateWindow = 17,
    #[cfg(test)]
    CurrentForm = 18,
    #[cfg(test)]
    DrawCandidateWindow = 19,
    /// `GetFormByID(a)` -> the form or NULL.
    #[cfg(test)]
    FormById = 21,
    /// The stack's size.
    #[cfg(test)]
    FormCount = 22,
    /// `GetStackedForm(a)`.
    #[cfg(test)]
    StackedForm = 23,
    #[cfg(test)]
    NumberOfSurfaces = 24,
    #[cfg(test)]
    Rasterizer = 25,
    #[cfg(test)]
    Screen = 26,
    #[cfg(test)]
    SoundManager = 27,
    #[cfg(test)]
    TextureBitDepth = 29,
    VisibleFormCount = 30,
    #[cfg(test)]
    IsFormOnStack = 31,
    #[cfg(test)]
    IsFormVisible = 32,
    /// `LockUIForCopyData` (`a` 0) / `UnlockUIForCopyData` (1).
    #[cfg(test)]
    LockForCopy = 33,
    #[cfg(test)]
    OpenCandidateWindow = 34,
    #[cfg(test)]
    OpenComposition = 35,
    #[cfg(test)]
    Pop = 36,
    #[cfg(test)]
    PopTo = 37,
    ProcessAllEventsForForm = 38,
    #[cfg(test)]
    Push = 39,
    #[cfg(test)]
    RedrawAll = 40,
    #[cfg(test)]
    RelayoutAllForms = 43,
    #[cfg(test)]
    SwapForm = 45,
    /// `SetMusicVolume(f[0])`.
    #[cfg(test)]
    SetMusicVolume = 46,
    /// `StartMusic`: `a` the name's NUL-terminated bytes.
    #[cfg(test)]
    StartMusic = 48,
    #[cfg(test)]
    StopMusic = 49,
    /// `UpdateUI(f[0], f[1])` -> the mouse's result.
    #[cfg(test)]
    UpdateUi = 50,
    /// `UpdateTranslatedKey(a, repeat b)` -> the form's result.
    #[cfg(test)]
    UpdateTranslatedKey = 51,
    /// The virtual `UpdateKeyboard()`'s base body.
    #[cfg(test)]
    UpdateKeyboard = 52,
    /// The virtual `UpdateMouse(f[0], f[1])`'s base body.
    #[cfg(test)]
    UpdateMouse = 53,
    #[cfg(test)]
    RemoveAndStopSoundInstance = 54,
    #[cfg(test)]
    RemoveSoundInstance = 55,
    #[cfg(test)]
    SetSoundInstance = 56,
    #[cfg(test)]
    ResetClippedForms = 57,
    #[cfg(test)]
    ChangeRasterizer = 58,
    #[cfg(test)]
    ForceUiUpdate = 59,
    /// The original manager-owned section in the replay.
    #[cfg(test)]
    UiLock = 61,
}

/// The control bitmaps (the header's member order; [`EeUiManagerCall::Bitmap`]'s index).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub(crate) enum Bitmap {
    AlphaSortUp = 0,
    AlphaSortDown = 1,
    SbDownNormal = 2,
    SbDownPressed = 3,
    SbLeftNormal = 4,
    SbLeftPressed = 5,
    SbRightNormal = 6,
    SbRightPressed = 7,
    SbUpNormal = 8,
    SbUpPressed = 9,
    DragBar = 10,
    CheckOff = 11,
    CheckDownOff = 12,
    CheckOn = 13,
    CheckDownOn = 14,
    CheckNot = 15,
    CheckDownNot = 16,
    RadioOff = 17,
    RadioDownOff = 18,
    RadioOn = 19,
    RadioDownOn = 20,
}

#[cfg(test)]
const BITMAPS: usize = 21;

/// The constructor's bitmaps in its order, each the texture's pixel square from (x0, y0) to (x1, y1).
#[cfg(test)]
const CUTS: [(Bitmap, [f32; 4]); BITMAPS] = [
    (Bitmap::DragBar, [80.0, 40.0, 100.0, 60.0]),
    (Bitmap::CheckOn, [0.0, 0.0, 20.0, 20.0]),
    (Bitmap::CheckDownOn, [20.0, 0.0, 40.0, 20.0]),
    (Bitmap::CheckNot, [0.0, 60.0, 20.0, 80.0]),
    (Bitmap::CheckDownNot, [20.0, 60.0, 40.0, 80.0]),
    (Bitmap::AlphaSortUp, [40.0, 60.0, 60.0, 80.0]),
    (Bitmap::AlphaSortDown, [60.0, 60.0, 80.0, 80.0]),
    (Bitmap::CheckOff, [40.0, 0.0, 60.0, 20.0]),
    (Bitmap::CheckDownOff, [60.0, 0.0, 80.0, 20.0]),
    (Bitmap::RadioOn, [80.0, 0.0, 100.0, 20.0]),
    (Bitmap::RadioDownOn, [100.0, 0.0, 120.0, 20.0]),
    (Bitmap::RadioOff, [0.0, 20.0, 20.0, 40.0]),
    (Bitmap::RadioDownOff, [20.0, 20.0, 40.0, 40.0]),
    (Bitmap::SbUpNormal, [40.0, 20.0, 60.0, 40.0]),
    (Bitmap::SbUpPressed, [60.0, 20.0, 80.0, 40.0]),
    (Bitmap::SbDownPressed, [80.0, 20.0, 100.0, 40.0]),
    (Bitmap::SbDownNormal, [100.0, 20.0, 120.0, 40.0]),
    (Bitmap::SbRightNormal, [0.0, 40.0, 20.0, 60.0]),
    (Bitmap::SbRightPressed, [20.0, 40.0, 40.0, 60.0]),
    (Bitmap::SbLeftPressed, [40.0, 40.0, 60.0, 60.0]),
    (Bitmap::SbLeftNormal, [60.0, 40.0, 80.0, 60.0]),
];

/// The destructor's release order.
#[cfg(test)]
const RELEASES: [Bitmap; BITMAPS] = [
    Bitmap::SbDownNormal,
    Bitmap::SbDownPressed,
    Bitmap::SbLeftNormal,
    Bitmap::SbLeftPressed,
    Bitmap::SbRightNormal,
    Bitmap::SbRightPressed,
    Bitmap::SbUpNormal,
    Bitmap::SbUpPressed,
    Bitmap::DragBar,
    Bitmap::CheckOff,
    Bitmap::CheckDownOff,
    Bitmap::CheckNot,
    Bitmap::CheckDownNot,
    Bitmap::CheckOn,
    Bitmap::CheckDownOn,
    Bitmap::RadioOff,
    Bitmap::RadioDownOff,
    Bitmap::RadioOn,
    Bitmap::RadioDownOn,
    Bitmap::AlphaSortUp,
    Bitmap::AlphaSortDown,
];

/// `kBlendSrcAlpha`, `kBlendInvSrcAlpha`.
#[cfg(test)]
const BLEND_SRC_ALPHA: isize = 4;
#[cfg(test)]
const BLEND_INV_SRC_ALPHA: isize = 5;

// MgrFormCall's calls
const F_OPEN: isize = 0;
const F_CLOSE: isize = 1;
const F_ACTIVATE: isize = 2;
const F_DEACTIVATE: isize = 3;
#[cfg(test)]
const F_CLEAR_CLIPS: isize = 4;
#[cfg(test)]
const F_ALL_DIRTY: isize = 5;
const F_COPY: isize = 6;
#[cfg(test)]
const F_DRAW_POLYGONS: isize = 7;
#[cfg(test)]
const F_DRAW_TEXT: isize = 8;
#[cfg(test)]
const F_UPDATE_KEYBOARD: isize = 9;
#[cfg(test)]
const F_UPDATE_MOUSE: isize = 10;
const F_DELETE: isize = 11;
// MgrFormRectCall's
#[cfg(test)]
const R_ADD_DIRTY: isize = 0;
#[cfg(test)]
const R_REDRAW: isize = 1;
#[cfg(test)]
const R_ADD_CLIP: isize = 2;
const R_RELAYOUT: isize = 3;
#[cfg(test)]
const R_MOUSE_LOCATION: isize = 4;
// MgrCandidateCall's
#[cfg(test)]
const C_DRAW_POLYGONS: isize = 0;
#[cfg(test)]
const C_DRAW_TEXT: isize = 1;
#[cfg(test)]
const C_CLOSE: isize = 2;
#[cfg(test)]
const C_COPY: isize = 3;
#[cfg(test)]
const C_DELETE: isize = 4;

/// The manager's members.
struct State {
    #[cfg(test)]
    lock: isize,
    #[cfg(test)]
    draw_lock: isize,
    stack: Vec<isize>,
    forms: Vec<isize>,
    visible: Vec<isize>,
    events: VecDeque<(usize, usize, usize)>,
    #[cfg(test)]
    copied: Vec<isize>,
    /// The track's lower-cased name (bytes, no NUL).
    #[cfg(test)]
    music_name: Vec<u8>,
    #[cfg(test)]
    rasterizer: isize,
    #[cfg(test)]
    sound: isize,
    #[cfg(test)]
    texture: isize,
    #[cfg(test)]
    bitmaps: [isize; BITMAPS],
    #[cfg(test)]
    candidate: isize,
    #[cfg(test)]
    music_id: i32,
    #[cfg(test)]
    music_instance: isize,
    #[cfg(test)]
    music_volume: f32,
    #[cfg(test)]
    surfaces: u32,
    #[cfg(test)]
    screen: u32,
    #[cfg(test)]
    depth: u32,
    #[cfg(test)]
    candidate_open: bool,
    #[cfg(test)]
    draw_candidate: bool,
    #[cfg(test)]
    stop_music: bool,
    #[cfg(test)]
    start_music: bool,
    force_update: bool,
    /// The top form is covered by a screen that is not the toolkit's (an iced screen over it: `ee_game`'s screen
    /// stack). The covered form loses the mouse pass, as it did under a toolkit form pushed over it.
    top_covered: bool,
}

/// Typed reference to a live Rust `UIManager`.
pub type ManagerRef = Arc<EeUiManager>;

/// The Rust UIManager.
pub struct EeUiManager {
    host: Host,
    #[cfg(not(test))]
    window_size: fn() -> (u32, u32),
    s: Mutex<State>,
}

fn at(v: &[isize], i: usize) -> isize {
    v.get(i).copied().unwrap_or(0)
}

#[cfg(test)]
fn bits2(a: f32, b: f32) -> isize {
    (a.to_bits() as u64 | (b.to_bits() as u64) << 32) as isize
}

/// The constructor's arguments.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Config {
    #[cfg(not(test))]
    window_size: fn() -> (u32, u32),
    #[cfg(test)]
    pub(crate) rasterizer: isize,
    #[cfg(test)]
    pub sound: isize,
    #[cfg(test)]
    pub surfaces: u32,
    #[cfg(test)]
    pub depth: u32,
    #[cfg(test)]
    pub screen: u32,
}

impl EeUiManager {
    /// The constructor: the draw lock, the UI texture and the bitmaps cut from it, no candidate window.
    #[cfg(test)]
    pub(crate) fn new(host: Host, c: Config) -> Self {
        let m = Self::blank(host, c);
        m.init();
        m
    }

    /// The manager state before graphics startup.
    pub(crate) fn blank(host: Host, c: Config) -> Self {
        let s = State {
            #[cfg(test)]
            lock: 0,
            #[cfg(test)]
            draw_lock: 0,
            stack: Vec::new(),
            forms: Vec::new(),
            visible: Vec::new(),
            events: VecDeque::new(),
            #[cfg(test)]
            copied: Vec::new(),
            #[cfg(test)]
            music_name: Vec::new(),
            #[cfg(test)]
            rasterizer: c.rasterizer,
            #[cfg(test)]
            sound: c.sound,
            #[cfg(test)]
            texture: 0,
            #[cfg(test)]
            bitmaps: [0; BITMAPS],
            #[cfg(test)]
            candidate: 0,
            #[cfg(test)]
            music_id: -1,
            #[cfg(test)]
            music_instance: 0,
            #[cfg(test)]
            music_volume: 1.0,
            #[cfg(test)]
            surfaces: c.surfaces,
            #[cfg(test)]
            screen: c.screen,
            #[cfg(test)]
            depth: c.depth,
            #[cfg(test)]
            candidate_open: false,
            #[cfg(test)]
            draw_candidate: false,
            #[cfg(test)]
            stop_music: false,
            #[cfg(test)]
            start_music: false,
            force_update: false,
            top_covered: false,
        };
        EeUiManager {
            host,
            #[cfg(not(test))]
            window_size: c.window_size,
            s: Mutex::new(s),
        }
    }

    /// The state, for a closure that makes no call out.
    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.s.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn op(&self, op: Op, a: isize, b: isize, c: isize, d: isize) -> isize {
        self.host.op(op, a, b, c, d)
    }

    fn op_f(&self, op: Op, a: isize, b: isize, c: isize, f: [f32; 4]) -> isize {
        let mut f = f;
        self.host.op_f(op, a, b, c, 0, &mut f)
    }

    fn enter(&self) {
        #[cfg(not(test))]
        ee_base::plat_ui::frame::enter();
        #[cfg(test)]
        self.op(Op::FormLockEnter, self.with(|s| s.lock), 0, 0, 0);
    }

    fn leave(&self) {
        #[cfg(not(test))]
        ee_base::plat_ui::frame::leave();
        #[cfg(test)]
        self.op(Op::FormLockLeave, self.with(|s| s.lock), 0, 0, 0);
    }

    #[cfg(test)]
    fn enter_draw(&self) {
        self.op(Op::FormLockEnter, self.with(|s| s.draw_lock), 0, 0, 0);
    }

    #[cfg(test)]
    fn leave_draw(&self) {
        self.op(Op::FormLockLeave, self.with(|s| s.draw_lock), 0, 0, 0);
    }

    fn top(&self) -> isize {
        self.with(|s| s.stack.last().copied().unwrap_or(0))
    }

    /// Replay the original manager's draw locks and control atlas.
    #[cfg(test)]
    fn init(&self) {
        let lock = self.op(Op::MgrLockNew, 81, 0, 0, 0);
        self.with(|s| s.lock = lock);
        let draw_lock = self.op(Op::MgrLockNew, 82, 0, 0, 0);
        self.with(|s| s.draw_lock = draw_lock);
        let texture = self.op(Op::MgrTextureLoad, 0, 0, 0, 0);
        self.with(|s| s.texture = texture);
        let size = self.host.get_point(Op::MgrTextureSize, texture);
        let (w, h) = (size.x, size.y);
        for (which, [x0, y0, x1, y1]) in CUTS {
            let bitmap = self.op(Op::MgrBitmapNew, texture, 0, 0, 0);
            self.with(|s| s.bitmaps[which as usize] = bitmap);
            let (u0, v0, u1, v1) = (x0 / w, y0 / h, x1 / w, y1 / h);
            // CreateBitmap: the opacity and coordinates, then the scale (top-right u - top-left u, bottom-left v -
            // top-left v)
            self.op_f(Op::MgrBitmapCoords, bitmap, 0, 0, [u0, v0, u1, v1]);
            let (sx, sy) = (u1 - u0, v1 - v0);
            self.op_f(Op::BitmapSetScale, bitmap, 0, 0, [sx, sy, 0.0, 0.0]);
        }
    }

    /// Release the forms and retained events.
    fn release(&self) {
        #[cfg(test)]
        manager_media::remove_and_stop_sound_instance(&mut Media { m: self, args: 0 });
        #[cfg(test)]
        {
            let (texture, bitmaps) = self.with(|s| (s.texture, s.bitmaps));
            self.op(Op::MgrLockDelete, self.with(|s| s.lock), 0, 0, 0);
            self.op(Op::MgrLockDelete, self.with(|s| s.draw_lock), 0, 0, 0);
            self.op(Op::MgrTextureRelease, texture, 0, 0, 0);
            for b in RELEASES {
                self.op(Op::BitmapRelease, bitmaps[b as usize], 0, 0, 0);
            }
        }
        let mut i = 0;
        while let Some(form) = self.with(|s| s.forms.get(i).copied()) {
            self.op(Op::MgrFormCall, form, F_DELETE, 0, 0);
            self.with(|s| {
                if let Some(slot) = s.forms.get_mut(i) {
                    *slot = 0;
                }
            });
            i += 1;
        }
        #[cfg(test)]
        self.op(Op::MgrHotKeysDelete, 0, 0, 0, 0);
        // Shutdown can leave events targeting a form that has just closed.
        // Drop their retained references without invoking the callbacks.
        #[cfg(not(test))]
        for (event, _, _) in self.with(|s| core::mem::take(&mut s.events)) {
            crate::lle_hosts::chains::ref_release(event);
        }
        self.with(|s| {
            s.forms.clear();
            s.visible.clear();
        });
        #[cfg(test)]
        {
            let candidate = self.with(|s| s.candidate);
            self.op(Op::MgrCandidateCall, candidate, C_DELETE, 0, 0);
        }
    }

    /// `Push`, `Pop`, `PopTo` and `SwapForm`: the body under the frame lock -> OK.
    fn locked(&self, body: impl FnOnce(&mut Stack)) {
        self.enter();
        #[cfg(test)]
        self.enter_draw();
        body(&mut Stack(self));
        #[cfg(test)]
        self.leave_draw();
        self.leave();
    }

    /// Copy every visible form on each frame. Iced renders the whole overlay,
    /// so neither anti-aliasing nor rasterizer damage tracking affects this pass.
    pub fn copy_frame(&self) {
        ee_base::plat_ui::frame::take_redraw();
        self.copy_data();
    }

    fn copy_data(&self) -> isize {
        let mut result = 0;
        #[cfg(test)]
        self.with(|s| s.copied.clear());
        let mut i = 0;
        while let Some(form) = self.with(|s| s.visible.get(i).copied()) {
            result = self.op(Op::MgrFormCall, form, F_COPY, 0, 0);
            // the original pushed mVisibleForms[i] read again after the copy
            #[cfg(test)]
            self.with(|s| {
                let again = at(&s.visible, i);
                s.copied.push(again)
            });
            i += 1;
        }
        #[cfg(test)]
        let result = manager_media::copy_candidate_window(&mut Media { m: self, args: 0 }, result as i32) as isize;
        result
    }

    #[cfg(test)]
    fn draw_polygons(&self) -> isize {
        let blending = self.op(Op::MgrBlending, 0, 0, 0, 0);
        let (source, destination) = (blending as u64 & 0xffff_ffff, blending as u64 >> 32);
        self.op(Op::MgrSetBlending, BLEND_SRC_ALPHA, BLEND_INV_SRC_ALPHA, 0, 0);
        self.enter_draw();
        let mut result = 0;
        let mut i = 0;
        while let Some(form) = self.with(|s| s.copied.get(i).copied()) {
            result = self.op(Op::MgrFormCall, form, F_DRAW_POLYGONS, 0, 0);
            // the original read mCopiedForms[i] again for each step
            let form = self.with(|s| at(&s.copied, i));
            if self.op(Op::MgrFormUseGdi, form, 0, 0, 0) == 0 {
                let form = self.with(|s| at(&s.copied, i));
                result = self.op(Op::MgrFormCall, form, F_DRAW_TEXT, 0, 0);
            }
            i += 1;
        }
        let (draw, candidate) = self.with(|s| (s.draw_candidate, s.candidate));
        if draw {
            result = self.op(Op::MgrCandidateCall, candidate, C_DRAW_POLYGONS, 0, 0);
        }
        self.leave_draw();
        self.op(Op::MgrSetBlending, source as isize, destination as isize, 0, 0);
        result
    }

    #[cfg(test)]
    fn draw_text(&self) -> isize {
        let mut result = 0;
        self.enter_draw();
        let mut i = 0;
        while let Some(form) = self.with(|s| s.copied.get(i).copied()) {
            if self.op(Op::MgrFormUseGdi, form, 0, 0, 0) != 0 {
                let form = self.with(|s| at(&s.copied, i));
                result = self.op(Op::MgrFormCall, form, F_DRAW_TEXT, 0, 0);
            }
            i += 1;
        }
        let (draw, candidate) = self.with(|s| (s.draw_candidate, s.candidate));
        if draw {
            result = self.op(Op::MgrCandidateCall, candidate, C_DRAW_TEXT, 0, 0);
        }
        self.leave_draw();
        result
    }

    #[cfg(test)]
    fn scaled_bitmap(&self, bitmap: isize, r: UiRect) -> isize {
        let made = self.op(Op::MgrScaledBitmapNew, bitmap, 0, 0, 0);
        let scale = self.host.get_point(Op::BitmapScale, bitmap);
        let (sx, sy) = (r.width() * scale.x * 0.05, r.height() * scale.y * 0.05);
        self.op_f(Op::BitmapSetScale, made, 0, 0, [sx, sy, 0.0, 0.0]);
        made
    }

    /// The base `UpdateKeyboard`: the top form's keyboard pass when the keyboard changed, a control holds it, or an
    /// update is forced.
    #[cfg(test)]
    fn update_keyboard(&self) -> isize {
        let mut result = 0;
        self.enter();
        let top = self.top();
        let should_update = top != 0 && {
            let changed = self.op(Op::MgrKeyboardShouldUpdate, 0, 0, 0, 0) != 0;
            let changed = changed || self.op(Op::MgrFormKeyboard, top, 0, 0, 0) != 0;
            changed || self.with(|s| s.force_update)
        };
        if should_update {
            self.op(Op::MgrHotKeyPoll, 0, 0, 0, 0);
            result = self.op(Op::MgrFormCall, top, F_UPDATE_KEYBOARD, 0, 0);
        }
        self.leave();
        result
    }

    /// The base `UpdateMouse`: the top form's mouse pass when the mouse changed, it is captured, or an update is
    /// forced.
    #[cfg(test)]
    fn update_mouse(&self, p: UiPoint) -> isize {
        let mut result = 0;
        self.enter();
        let top = self.top();
        let should_update = top != 0 && !self.with(|s| s.top_covered) && {
            let changed = self.op(Op::MgrMouseShouldUpdate, 0, 0, 0, 0) != 0;
            let changed = changed || self.op(Op::MgrFormMouse, top, 0, 0, 0) != 0;
            changed || self.with(|s| s.force_update)
        };
        if should_update {
            self.op_f(Op::MgrFormRectCall, top, R_MOUSE_LOCATION, 0, [p.x, p.y, 0.0, 0.0]);
            result = self.op(Op::MgrFormCall, top, F_UPDATE_MOUSE, 0, 0);
        }
        self.leave();
        result
    }

    #[cfg(test)]
    fn update_translated_key(&self, key: isize, repeat: isize) -> isize {
        let mut result = 0;
        self.enter();
        let top = self.top();
        if top != 0 && (repeat as i16) < 0x10 {
            result = self.op(Op::MgrTranslatedKey, top, key, repeat, 0);
        }
        self.leave();
        result
    }

    /// Re-evaluate input even if no device reported motion on the next pass.
    pub fn request_input_update(&self) {
        self.with(|s| s.force_update = true);
    }

    /// Offer the game's shortcut when a form is active and no control owns the keyboard.
    /// Even when the shortcut consumes the keyboard, the mouse and queued events still run.
    #[cfg(test)]
    pub fn update_input(&self, x: f32, y: f32, shortcut: impl FnOnce() -> bool) {
        let top = self.top();
        let defer = top == 0;
        let defer = defer || self.op(Op::MgrFormKeyboard, top, 0, 0, 0) != 0;
        if defer || !shortcut() {
            self.update_keyboard();
        }
        self.update_mouse(UiPoint { x, y });
        self.finish_update();
    }

    #[cfg(test)]
    pub fn change_rasterizer(&self, rasterizer: *mut c_void) {
        self.with(|s| s.rasterizer = rasterizer as isize);
    }

    /// Read the client area at layout time, including after a graphics mode change.
    pub(crate) fn window_size(&self) -> (u32, u32) {
        #[cfg(not(test))]
        {
            (self.window_size)()
        }
        #[cfg(test)]
        {
            let size = self.op(Op::MgrWindowSize, 0, 0, 0, 0) as u64;
            (size as u32, (size >> 32) as u32)
        }
    }

    pub fn relayout_all_forms(&self) {
        let (width, height) = self.window_size();
        manager::relayout_all_forms(&mut Stack(self), width, height);
    }

    /// The original virtual calls are only recorded by the manager replay.
    #[cfg(test)]
    fn update_ui(&self, p: UiPoint) -> isize {
        self.op(Op::MgrVirtUpdateKeyboard, 0, 0, 0, 0);
        let result = self.op_f(Op::MgrVirtUpdateMouse, 0, 0, 0, [p.x, p.y, 0.0, 0.0]);
        self.finish_update();
        result
    }

    /// Input flags are sampled separately on each pass. A keyboard shortcut can switch
    /// the active world or cover it before the mouse runs.
    pub fn input_requested(&self) -> bool {
        self.with(|s| s.force_update)
    }

    pub fn top_covered(&self) -> bool {
        self.with(|s| s.top_covered)
    }

    /// Consume the request before processing events, since a callback can request another pass.
    pub fn finish_input(&self) {
        self.with(|s| s.force_update = false);
    }

    /// Drain the queue while the game holds the frame guard.
    pub fn process_events(&self) {
        manager::process_all_events(&mut Events(self));
    }

    #[cfg(test)]
    fn finish_update(&self) {
        self.finish_input();
        self.enter();
        self.process_events();
        manager_media::update_music(&mut Media { m: self, args: 0 });
        self.leave();
    }

    #[cfg(test)]
    fn bitmap(&self, i: isize) -> isize {
        self.with(|s| if (0..BITMAPS as isize).contains(&i) { s.bitmaps[i as usize] } else { 0 })
    }

    /// An overlaid screen blocks pointer input to the world beneath it.
    pub fn set_top_covered(&self, covered: bool) {
        self.with(|s| s.top_covered = covered);
    }

    pub fn current_form_ptr(&self) -> crate::direct::Cpp {
        core::ptr::with_exposed_provenance_mut(self.top() as usize)
    }

    pub fn form_by_id(&self, id: u32) -> Form {
        manager::form_by_id(&Stack(self), id).unwrap_or(core::ptr::null_mut())
    }

    pub fn on_stack(&self, form: Form) -> bool {
        self.with(|s| s.stack.contains(&(form as isize)))
    }

    pub fn is_visible(&self, form: Form) -> bool {
        self.with(|s| s.visible.contains(&(form as isize)))
    }

    pub fn push(&self, form: Form) {
        self.locked(|h| manager::push(h, form));
    }

    pub fn pop(&self) {
        self.locked(|h| manager::pop(h));
    }

    pub fn pop_to(&self, form: Form) {
        self.locked(|h| manager::pop_to(h, form));
    }

    pub fn swap(&self, form: Form) {
        self.locked(|h| manager::swap_form(h, form));
    }

    /// Read the stack bottom first, including hidden forms so navigation keeps its indices.
    pub fn stack_snapshot(&self) -> Vec<(crate::direct::Cpp, bool)> {
        self.with(|s| {
            s.stack
                .iter()
                .map(|&form| (core::ptr::with_exposed_provenance_mut(form as usize), s.visible.contains(&form)))
                .collect()
        })
    }

    /// One inward call ([`EeUiManagerCall`]).
    ///
    /// # Safety
    /// `f` is NULL or four live floats; the pointers a call takes (names, the IME arguments) are live.
    pub unsafe fn call(&self, call: EeUiManagerCall, a: isize, b: isize, c: isize, f: *mut f32) -> isize {
        use EeUiManagerCall as C;
        // SAFETY: the contract
        let fl = unsafe { read_buf(f) };
        #[cfg(test)]
        let point = UiPoint { x: fl[0], y: fl[1] };
        match call {
            #[cfg(test)]
            C::AddDirtyRectangle => manager::add_dirty_rectangle(&mut Stack(self), buf_rect(&fl), a as Form),
            C::AddEventToTrigger => {
                #[cfg(not(test))]
                {
                    if a == 0 {
                        return 0;
                    }
                    crate::lle_hosts::chains::ref_reference(a as usize);
                }
                #[cfg(test)]
                self.op(Op::FormEventCall, a, 2, 0, 0);
                self.with(|s| s.events.push_back((a as usize, b as usize, c as usize)));
            }
            C::AppendForm => self.with(|s| s.forms.push(a)),
            #[cfg(test)]
            C::AddImeResult => return self.ime(ImeCall::AddResult, a),
            #[cfg(test)]
            C::ChangeCandidateWindow => {
                return manager_media::change_candidate_window(&mut Media { m: self, args: a }, b as u32, c as u32)
                    as isize
            }
            #[cfg(test)]
            C::ChangeComposition => return self.ime(ImeCall::ChangeComposition, a),
            #[cfg(test)]
            C::CloseCandidateWindow => {
                return manager_media::close_candidate_window(&mut Media { m: self, args: 0 }) as isize
            }
            #[cfg(test)]
            C::CloseComposition => return self.ime(ImeCall::CloseComposition, 0),
            #[cfg(test)]
            C::CopyData => return self.copy_data(),
            #[cfg(test)]
            C::ScaledBitmap => return self.scaled_bitmap(a, buf_rect(&fl)),
            #[cfg(test)]
            C::CreateCandidateWindow => {
                let w = self.op(Op::MgrCandidateNew, a, 0, 0, 0);
                self.with(|s| s.candidate = w);
            }
            #[cfg(test)]
            C::DrawPolygons => return self.draw_polygons(),
            #[cfg(test)]
            C::DrawText => return self.draw_text(),
            #[cfg(test)]
            C::Bitmap => return self.bitmap(a),
            #[cfg(test)]
            C::CandidateWindow => return self.with(|s| s.candidate),
            #[cfg(test)]
            C::CurrentForm => return self.top(),
            #[cfg(test)]
            C::DrawCandidateWindow => return self.with(|s| s.draw_candidate) as isize,
            #[cfg(test)]
            C::FormById => return self.form_by_id(a as u32) as isize,
            #[cfg(test)]
            C::FormCount => return self.with(|s| s.stack.len() as isize),
            #[cfg(test)]
            C::UiLock => return self.with(|s| s.lock),
            #[cfg(test)]
            C::StackedForm => return self.with(|s| at(&s.stack, a as usize)),
            #[cfg(test)]
            C::NumberOfSurfaces => return self.with(|s| s.surfaces as isize),
            #[cfg(test)]
            C::Rasterizer => return self.with(|s| s.rasterizer),
            #[cfg(test)]
            C::Screen => return self.with(|s| s.screen as isize),
            #[cfg(test)]
            C::SoundManager => return self.with(|s| s.sound),
            #[cfg(test)]
            C::TextureBitDepth => return self.with(|s| s.depth as isize),
            C::VisibleFormCount => return self.with(|s| s.visible.len() as isize),
            #[cfg(test)]
            C::IsFormOnStack => return self.on_stack(a as Form) as isize,
            #[cfg(test)]
            C::IsFormVisible => return self.is_visible(a as Form) as isize,
            #[cfg(test)]
            C::LockForCopy => {
                if a == 0 {
                    self.enter()
                } else {
                    self.leave()
                }
            }
            #[cfg(test)]
            C::OpenCandidateWindow => {
                return manager_media::open_candidate_window(&mut Media { m: self, args: 0 }) as isize
            }
            #[cfg(test)]
            C::OpenComposition => return self.ime(ImeCall::OpenComposition, 0),
            #[cfg(test)]
            C::Pop => self.pop(),
            #[cfg(test)]
            C::PopTo => self.pop_to(a as Form),
            C::ProcessAllEventsForForm => manager::process_all_events_for_form(&mut Events(self), a as *mut c_void),
            #[cfg(test)]
            C::Push => self.push(a as Form),
            #[cfg(test)]
            C::RedrawAll => {
                self.enter();
                manager::redraw_all(&mut Stack(self));
                self.leave();
            }
            #[cfg(test)]
            C::RelayoutAllForms => self.relayout_all_forms(),
            #[cfg(test)]
            C::SwapForm => self.swap(a as Form),
            #[cfg(test)]
            C::SetMusicVolume => manager_media::set_music_volume(&mut Media { m: self, args: 0 }, fl[0]),
            #[cfg(test)]
            C::StartMusic => {
                // SAFETY: the contract (a NUL-terminated name)
                let name = unsafe { core::ffi::CStr::from_ptr(a as *const core::ffi::c_char) }.to_bytes().to_vec();
                manager_media::start_music(&mut Media { m: self, args: 0 }, &name);
            }
            #[cfg(test)]
            C::StopMusic => manager_media::stop_music(&mut Media { m: self, args: 0 }),
            #[cfg(test)]
            C::UpdateUi => return self.update_ui(point),
            #[cfg(test)]
            C::UpdateTranslatedKey => return self.update_translated_key(a, b),
            #[cfg(test)]
            C::UpdateKeyboard => return self.update_keyboard(),
            #[cfg(test)]
            C::UpdateMouse => return self.update_mouse(point),
            #[cfg(test)]
            C::RemoveAndStopSoundInstance => {
                manager_media::remove_and_stop_sound_instance(&mut Media { m: self, args: 0 })
            }
            #[cfg(test)]
            C::RemoveSoundInstance => manager_media::remove_sound_instance(&mut Media { m: self, args: 0 }),
            #[cfg(test)]
            C::SetSoundInstance => manager_media::set_sound_instance(&mut Media { m: self, args: 0 }, a as Instance),
            #[cfg(test)]
            C::ResetClippedForms => manager::reset_clipped_forms(&mut Stack(self)),
            #[cfg(test)]
            C::ChangeRasterizer => self.change_rasterizer(core::ptr::with_exposed_provenance_mut(a as usize)),
            #[cfg(test)]
            C::ForceUiUpdate => self.request_input_update(),
        }
        // SAFETY: the contract
        unsafe { write_buf(f, fl) };
        0
    }

    #[cfg(test)]
    fn ime(&self, call: ImeCall, args: isize) -> isize {
        manager_media::ime_form_call(&mut Media { m: self, args }, call) as isize
    }
}

/// The form stack's host over the object.
struct Stack<'a>(&'a EeUiManager);

impl StackHost for Stack<'_> {
    fn stack_len(&self) -> usize {
        self.0.with(|s| s.stack.len())
    }
    fn stack(&self, i: usize) -> Form {
        self.0.with(|s| at(&s.stack, i)) as Form
    }
    fn stack_push(&mut self, form: Form) {
        self.0.with(|s| s.stack.push(form as isize))
    }
    fn stack_pop(&mut self) {
        self.0.with(|s| s.stack.pop());
    }
    fn visible_len(&self) -> usize {
        self.0.with(|s| s.visible.len())
    }
    fn visible(&self, i: usize) -> Form {
        self.0.with(|s| at(&s.visible, i)) as Form
    }
    fn visible_insert(&mut self, i: usize, form: Form) {
        self.0.with(|s| {
            let i = i.min(s.visible.len());
            s.visible.insert(i, form as isize)
        })
    }
    fn visible_erase(&mut self, i: usize) {
        self.0.with(|s| {
            if i < s.visible.len() {
                s.visible.remove(i);
            }
        })
    }
    fn visible_push(&mut self, form: Form) {
        self.0.with(|s| s.visible.push(form as isize))
    }
    fn visible_pop(&mut self) {
        self.0.with(|s| s.visible.pop());
    }
    fn forms_len(&self) -> usize {
        self.0.with(|s| s.forms.len())
    }
    fn forms(&self, i: usize) -> Form {
        self.0.with(|s| at(&s.forms, i)) as Form
    }
    fn copied_clear(&mut self) {
        #[cfg(test)]
        self.0.with(|s| s.copied.clear())
    }
    fn rect(&self, form: Form) -> UiRect {
        self.0.host.get_rect(Op::MgrFormRect, form as isize)
    }
    fn form_id(&self, form: Form) -> u32 {
        self.0.op(Op::MgrFormId, form as isize, 0, 0, 0) as u32
    }
    fn open(&mut self, form: Form) {
        self.0.op(Op::MgrFormCall, form as isize, F_OPEN, 0, 0);
    }
    fn close(&mut self, form: Form) {
        self.0.op(Op::MgrFormCall, form as isize, F_CLOSE, 0, 0);
    }
    fn activate(&mut self, form: Form) {
        self.0.op(Op::MgrFormCall, form as isize, F_ACTIVATE, 0, 0);
    }
    fn deactivate(&mut self, form: Form) {
        self.0.op(Op::MgrFormCall, form as isize, F_DEACTIVATE, 0, 0);
    }
    #[cfg(test)]
    fn add_dirty(&mut self, form: Form, rect: UiRect) {
        self.0.op_f(Op::MgrFormRectCall, form as isize, R_ADD_DIRTY, 0, rect_buf(rect));
    }
    #[cfg(test)]
    fn redraw_intersect(&mut self, form: Form, rect: UiRect) {
        self.0.op_f(Op::MgrFormRectCall, form as isize, R_REDRAW, 0, rect_buf(rect));
    }
    #[cfg(test)]
    fn clear_clips(&mut self, form: Form) {
        self.0.op(Op::MgrFormCall, form as isize, F_CLEAR_CLIPS, 0, 0);
    }
    #[cfg(test)]
    fn add_clip(&mut self, form: Form, rect: UiRect) {
        self.0.op_f(Op::MgrFormRectCall, form as isize, R_ADD_CLIP, 0, rect_buf(rect));
    }
    fn relayout(&mut self, form: Form, rect: UiRect) {
        self.0.op_f(Op::MgrFormRectCall, form as isize, R_RELAYOUT, 0, rect_buf(rect));
    }
    #[cfg(test)]
    fn set_all_dirty(&mut self, form: Form) {
        self.0.op(Op::MgrFormCall, form as isize, F_ALL_DIRTY, 0, 0);
    }
}

/// The event queue's host over the object.
struct Events<'a>(&'a EeUiManager);

impl EventHost for Events<'_> {
    fn take_front(&mut self) -> Option<Trigger> {
        self.0.with(|s| s.events.pop_front()).map(|(event, form, entity)| Trigger {
            event: event as *mut c_void,
            form: form as *mut c_void,
            entity: entity as *mut c_void,
        })
    }
    fn process(&mut self, t: Trigger) {
        self.0.op(Op::MgrEventProcess, t.event as isize, t.form as isize, t.entity as isize, 0);
        #[cfg(not(test))]
        crate::lle_hosts::chains::ref_release(t.event as usize);
        #[cfg(test)]
        self.0.op(Op::FormEventCall, t.event as isize, 1, 0, 0);
    }
    fn push_back(&mut self, t: Trigger) {
        self.0.with(|s| s.events.push_back((t.event as usize, t.form as usize, t.entity as usize)))
    }
}

/// The IME's host over the object; `args` the C++ call's own arguments (the IME strings, the
/// candidate list), handed back to the host untouched.
#[cfg(test)]
struct Media<'a> {
    m: &'a EeUiManager,
    args: isize,
}

#[cfg(test)]
impl MusicHost for Media<'_> {
    fn has_sound_manager(&self) -> bool {
        self.m.with(|s| s.sound != 0)
    }
    fn volume(&self) -> f32 {
        self.m.with(|s| s.music_volume)
    }
    fn set_volume(&mut self, v: f32) {
        self.m.with(|s| s.music_volume = v)
    }
    fn file_name(&self) -> Vec<u8> {
        self.m.with(|s| s.music_name.clone())
    }
    fn set_file_name(&mut self, name: &[u8]) {
        self.m.with(|s| s.music_name = name.to_vec())
    }
    fn lower(&self, name: &[u8]) -> Vec<u8> {
        // PlatMbsLwr on a copy (UWideString's bytes)
        let mut v = name.to_vec();
        ee_base::plat_core::utf8::map_in_place(&mut v, ee_base::plat_core::utf8::fold);
        v
    }
    fn music_id(&self) -> i32 {
        self.m.with(|s| s.music_id)
    }
    fn set_music_id(&mut self, id: i32) {
        self.m.with(|s| s.music_id = id)
    }
    fn start_flag(&self) -> bool {
        self.m.with(|s| s.start_music)
    }
    fn set_start_flag(&mut self, v: bool) {
        self.m.with(|s| s.start_music = v)
    }
    fn stop_flag(&self) -> bool {
        self.m.with(|s| s.stop_music)
    }
    fn set_stop_flag(&mut self, v: bool) {
        self.m.with(|s| s.stop_music = v)
    }
    fn instance(&self) -> Instance {
        self.m.with(|s| s.music_instance) as Instance
    }
    fn set_instance_field(&mut self, i: Instance) {
        self.m.with(|s| s.music_instance = i as isize)
    }
    fn reference(&mut self, i: Instance) {
        self.m.op(Op::MgrInstanceRef, i as isize, 0, 0, 0);
    }
    fn dereference(&mut self, i: Instance) {
        self.m.op(Op::MgrInstanceRef, i as isize, 1, 0, 0);
    }
    fn stop(&mut self, i: Instance) {
        self.m.op(Op::MgrSoundStop, i as isize, 0, 0, 0);
    }
    fn unload(&mut self, id: i32) {
        self.m.op(Op::MgrSoundUnload, id as isize, 0, 0, 0);
    }
    fn load(&mut self, name: &[u8]) -> i32 {
        let mut z = name.to_vec();
        z.push(0);
        self.m.op(Op::MgrSoundLoad, z.as_ptr() as isize, 0, 0, 0) as i32
    }
    fn play(&mut self, id: i32, volume: f32) -> Instance {
        self.m.op_f(Op::MgrSoundPlay, id as isize, 0, 0, [volume, 0.0, 0.0, 0.0]) as Instance
    }
    fn set_parameters(&mut self, i: Instance, volume: f32) {
        self.m.op_f(Op::MgrSoundParameters, i as isize, 0, 0, [volume, 0.0, 0.0, 0.0]);
    }
    fn lock(&mut self) {
        self.m.enter()
    }
    fn unlock(&mut self) {
        self.m.leave()
    }
}

#[cfg(test)]
impl ImeHost for Media<'_> {
    fn lock(&mut self) {
        self.m.enter()
    }
    fn unlock(&mut self) {
        self.m.leave()
    }
    fn has_form(&self) -> bool {
        self.m.top() != 0
    }
    fn form_call(&mut self, call: ImeCall) -> i32 {
        let top = self.m.top();
        self.m.op(Op::MgrFormIme, top, call as isize, self.args, 0) as i32
    }
    fn captured_ime(&mut self, _current: bool) -> bool {
        // GetCurrentForm() and the stack's back are the same form (the back of an empty stack: none)
        let top = self.m.top();
        if top == 0 {
            return false;
        }
        let control = self.m.op(Op::MgrFormKeyboard, top, 0, 0, 0);
        control != 0 && self.m.op(Op::MgrCtlIme, control, 0, 0, 0) != 0
    }
    fn captured_rect(&self, _current: bool) -> UiRect {
        let control = self.m.op(Op::MgrFormKeyboard, self.m.top(), 0, 0, 0);
        self.m.host.get_rect(Op::PartRect, control)
    }
    fn window(&mut self) -> Option<(f32, f32, u32, u32)> {
        let mut f = [0.0f32; 4];
        if self.m.host.op_f(Op::MgrWindow, 0, 0, 0, 0, &mut f) == 0 {
            return None;
        }
        let size = self.m.op(Op::MgrWindowSize, 0, 0, 0, 0) as u64;
        Some((f[0], f[1], (size & 0xffff_ffff) as u32, (size >> 32) as u32))
    }
    fn candidate_open(&self) -> bool {
        self.m.with(|s| s.candidate_open)
    }
    fn set_candidate_open(&mut self, v: bool) {
        self.m.with(|s| s.candidate_open = v)
    }
    fn set_draw_candidate(&mut self, v: bool) {
        self.m.with(|s| s.draw_candidate = v)
    }
    fn candidate_set_list(&mut self, left: f32) {
        let w = self.m.with(|s| s.candidate);
        self.m.op_f(Op::MgrCandidateSetList, w, self.args, 0, [left, 0.0, 0.0, 0.0]);
    }
    fn candidate_open_window(&mut self, screen: UiRect, control: UiRect) {
        let w = self.m.with(|s| s.candidate);
        self.m.op_f(
            Op::MgrCandidateOpen,
            w,
            bits2(control.bottom, control.left),
            bits2(control.right, control.top),
            rect_buf(screen),
        );
    }
    fn candidate_close(&mut self) {
        let w = self.m.with(|s| s.candidate);
        self.m.op(Op::MgrCandidateCall, w, C_CLOSE, 0, 0);
    }
    fn candidate_copy(&mut self) -> i32 {
        let w = self.m.with(|s| s.candidate);
        self.m.op(Op::MgrCandidateCall, w, C_COPY, 0, 0) as i32
    }
}

// ---- the C ABI

/// Register the manager before its host can call back into the game.
#[cfg(not(test))]
pub fn ee_ui_manager_new(
    manager: *mut c_void,
    host: crate::obj::EeUiHostFn,
    window_size: fn() -> (u32, u32),
) -> ManagerRef {
    let c = Config { window_size };
    crate::direct::made_ref(
        crate::direct::Kind::Manager,
        manager,
        Arc::new(EeUiManager::blank(Host::new(manager, host), c)),
    )
}

/// Release the manager's resources and unregister it.
pub fn ee_ui_manager_free(manager: &EeUiManager) {
    manager.release();
    crate::direct::forget_cpp(crate::direct::Kind::Manager, manager.host.obj as *const core::ffi::c_void);
}

/// One of UIManager's methods ([`EeUiManagerCall`]).
///
/// # Safety
/// `f` is NULL or four live floats; see [`EeUiManager::call`].
pub unsafe fn ee_ui_manager_call(
    manager: &EeUiManager,
    call: EeUiManagerCall,
    a: isize,
    b: isize,
    c: isize,
    f: *mut f32,
) -> isize {
    // SAFETY: the contract
    unsafe { manager.call(call, a, b, c, f) }
}

#[cfg(test)]
#[path = "managerobj_tests.rs"]
mod tests;
