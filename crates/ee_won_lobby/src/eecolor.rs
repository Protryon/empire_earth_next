//! The game room's colour button and its colour chooser popup as Rust objects (R6 WONLobby round 6; the original
//! EELobbyColorButton.cpp): EELobbyColorButton (a `Button` showing one of the sixteen player colours; a click opens
//! the chooser below it, or closes it) and EELobbyColorChooser (a `Component`: the 4 x 4 swatches of the colours no
//! other player uses, the one under the mouse framed, a click choosing it). The sixteen colours (the original's
//! `gEELobbyColors`, filled from the game's player colours by the lobby's set-up) are this module's palette.
//!
//! The C++ keeps both classes (their virtuals forward here: the resource factory, the player rows' look-ups and the
//! popup machinery did not change). Every call on a component, a graphics context, the root window or the lobby is
//! one op of the host given to `ee_won_eecolor_new` (`WONLobby/EELobbyGlueHost.cpp`), the original's statements with
//! no decision between them. The chooser's taken colours come from the game's Rust object directly. The state is in
//! `Cell`s behind a shared reference: closing a popup and the button's event come back into these objects.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ops::Deref;

use std::sync::{Arc, Mutex, Weak};

use ee_won_core::handles::SyncCell;

use crate::eegame::{game_call, EeWonEeGameCall as GC};

/// The two objects.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonEeColorKind {
    Button = 0,
    Chooser = 1,
}

/// The host's ops (`a`..`f` as documented; `self` the C++ object the Rust object belongs to).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonEeColorOp {
    /// `((Component*)a)->Invalidate()`.
    Invalidate = 1,
    /// `((Component*)a)->Width()`.
    Width,
    /// `((Component*)a)->Height()`.
    Height,
    /// `((Button*)a)->IsDisabled()` (0 or 1).
    IsDisabled,
    /// `((Button*)a)->IsPressed()` (0 or 1).
    IsPressed,
    /// `((Component*)a)->Component::Paint(*(Graphics*)b)`.
    BasePaint,
    /// `((Graphics*)a)->SetColor(b)` (0x00rrggbb).
    SetColor,
    /// `((Graphics*)a)->SetSysColor(StandardColor_MenuBack)`.
    SetMenuBackColor,
    /// `((Graphics*)a)->FillRect(b, c, d, e)`.
    FillRect,
    /// `((Graphics*)a)->DrawRect(b, c, d, e)`.
    DrawRect,
    /// `LobbyDraw3DFrame(*(Graphics*)a, b, c, d, e, f != 0)`.
    Draw3DFrame,
    /// `LobbyDrawFrame(*(Graphics*)a, b, c, d, e, f != 0)`.
    DrawFrame,
    /// `new EELobbyColorChooser` with a reference added (the button's `SmartPtr`).
    ChooserNew,
    /// `((EELobbyColorChooser*)a)->mRust`: the chooser's Rust object.
    ChooserRust,
    /// `((Component*)a)->SetDesiredSize(b, c)`.
    SetDesiredSize,
    /// `((Component*)a)->AddListener(new ComponentListenerComp((Component*)b))`.
    AddListener,
    /// `((Component*)a)->mParent`.
    Parent,
    /// `((Component*)a)->GetRoot()->ClosePopup((Component*)b)`.
    ClosePopup,
    /// `((Component*)a)->LocalToRoot(*(int*)b, *(int*)c)`.
    LocalToRoot,
    /// `PopupParams p((Component*)b, 0x23e7, (Component*)a, c, d); p.mAvoidRect.height = a->Height();
    /// p.mAvoidRect.y = d - a->Height(); p.mInputComponent = a; a->GetRoot()->OpenPopup(p)`.
    OpenPopup,
    /// `((Component*)a)->FireEvent(100064, false)` (the player rows' colour change).
    FireColorChanged,
    /// `((Button*)a)->Button::HandleComponentEvent((ComponentEvent*)b)`.
    BaseEvent,
    /// `((Component*)a)->Component::AddedToParent()`.
    BaseAddedToParent,
    /// `((Component*)a)->Component::MouseExit()`.
    BaseMouseExit,
    /// `GetMyLobbyGame()`.
    MyGame,
    /// `((EELobbyGame*)a)->mRust`: the game's Rust object.
    GameRust,
    /// `((RefCount*)a)->Release()`.
    Release,
    // ---- R6 WON round 35: ChooserNew's and OpenPopup's statements (composed while the network core is bound)
    /// `new EELobbyColorChooser` (no reference).
    ChooserAlloc = 100,
    /// `((EELobbyColorChooser*)a)->AddRef()`.
    ChooserAddRef,
    /// `new PopupParams((Component*)b, 0x23e7, (Component*)a, c, d)` (OpenPopup's local).
    PopupNew,
    /// `((PopupParams*)b)->mAvoidRect.height = c`.
    PopupAvoidHeight,
    /// `((PopupParams*)b)->mAvoidRect.y = c`.
    PopupAvoidY,
    /// `((PopupParams*)b)->mInputComponent = (Component*)a`.
    PopupInput,
    /// `((Component*)a)->GetRoot()->OpenPopup(*(PopupParams*)b)`.
    PopupOpen,
    /// `delete (PopupParams*)b`.
    PopupFree,
}

/// The inward calls (the classes' methods and virtuals).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum EeWonEeColorCall {
    /// Button: `SetColor(a)` (0 or 1: whether it changed).
    SetColor = 1,
    /// Button: `mColor`.
    GetColor,
    /// Both: `Paint(*(Graphics*)a)`.
    Paint,
    /// Button: `HandleActivate()` (0).
    Activate,
    /// Button: `HandleComponentEvent(a)`, `b` 1 for an end of popup.
    Event,
    /// Chooser: `AddedToParent()`.
    AddedToParent,
    /// Chooser: `MouseMove(a, b)`.
    MouseMove,
    /// Chooser: `MouseDown(a, b, c)`.
    MouseDown,
    /// Chooser: `MouseExit()`.
    MouseExit,
    /// Chooser: a member: 0 `mHover`, 1 `mSelected`, 2..17 `mTaken[a - 2]`; Button: 0 `mChooser`.
    Field,
    /// Chooser: `mSelected = a`.
    SetSelected,
}

/// The host: `(object, op, a, b, c, d, e, f) -> result`.
pub type EeWonEeColorHostFn = Option<
    fn(obj: *mut c_void, op: EeWonEeColorOp, a: isize, b: isize, c: isize, d: isize, e: isize, f: isize) -> isize,
>;

/// The chooser's swatches: 4 x 4 of 20 pixels, 28 apart, 8 from the edge; its size.
const SWATCH: i32 = 20;
const PITCH: i32 = 28;
const MARGIN: i32 = 8;

pub(crate) use crate::player_colors::{palette, set_palette};
/// The swatch under a point of the chooser, -1 in the gaps or outside (MouseMove's rule).
pub(crate) fn swatch_at(x: i32, y: i32) -> i32 {
    let mut outside = false;
    let mut x = x.wrapping_sub(MARGIN);
    if x < 0 || x % PITCH >= SWATCH {
        outside = true;
    } else {
        x /= PITCH;
    }
    let mut y = y.wrapping_sub(MARGIN);
    if y < 0 || y % PITCH >= SWATCH {
        outside = true;
    } else {
        y /= PITCH;
    }
    if outside {
        -1
    } else {
        x.wrapping_add(y.wrapping_mul(4))
    }
}

/// A colour button or a colour chooser.
pub struct EeWonEeColor {
    obj: usize,
    host: EeWonEeColorHostFn,
    kind: EeWonEeColorKind,
    /// the button's `mColor` (0..15)
    color: SyncCell<i32>,
    /// the button's `mChooser` (a held `SmartPtr`)
    chooser: SyncCell<isize>,
    /// the chooser's `mHover` and `mSelected` (-1 none)
    hover: SyncCell<i32>,
    selected: SyncCell<i32>,
    /// the chooser's `mTaken` (another player's colours)
    taken: [SyncCell<bool>; 16],
}

/// Typed shared reference to a colour button or chooser object.
#[derive(Clone)]
pub struct EeColorRef(Arc<EeWonEeColor>);

impl Deref for EeColorRef {
    type Target = EeWonEeColor;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Weak back-references to live colour objects by their component address (for `Op::ChooserRust` in tests).
static BY_COMP: Mutex<BTreeMap<usize, Weak<EeWonEeColor>>> = Mutex::new(BTreeMap::new());

impl EeColorRef {
    /// Creates a new colour button or chooser for `obj` and records a weak back-reference.
    pub fn new(obj: *mut c_void, kind: EeWonEeColorKind, host: EeWonEeColorHostFn) -> Self {
        let arc = Arc::new(EeWonEeColor::new(obj, kind, host));
        if !obj.is_null() {
            BY_COMP.lock().unwrap_or_else(|e| e.into_inner()).insert(obj as usize, Arc::downgrade(&arc));
        }
        Self(arc)
    }

    /// Releases the button's chooser and removes the component back-reference.
    pub fn free(&self) {
        let target = Arc::downgrade(&self.0);
        BY_COMP
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, w| !Weak::ptr_eq(w, &target) && w.strong_count() > 0);
        self.0.release_all();
    }
}

use EeWonEeColorOp as Op;

impl EeWonEeColor {
    pub fn new(obj: *mut c_void, kind: EeWonEeColorKind, host: EeWonEeColorHostFn) -> Self {
        Self {
            obj: obj as usize,
            host,
            kind,
            color: SyncCell::new(0),
            chooser: SyncCell::new(0),
            hover: SyncCell::new(-1),
            selected: SyncCell::new(-1),
            taken: Default::default(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn op(&self, op: Op, a: isize, b: isize, c: isize, d: isize, e: isize, f: isize) -> isize {
        match self.host {
            Some(h) => h(self.obj as *mut c_void, op, a, b, c, d, e, f),
            None => 0,
        }
    }

    fn op1(&self, op: Op, a: isize) -> isize {
        self.op(op, a, 0, 0, 0, 0, 0)
    }

    fn me(&self) -> isize {
        self.obj as isize
    }

    /// The chooser's Rust object (`mChooser`'s), for its selection.
    fn chooser_rust(&self) -> Option<EeColorRef> {
        let c = self.chooser.get();
        if c == 0 {
            return None;
        }
        let id = self.op1(Op::ChooserRust, c) as usize;
        let weak = BY_COMP.lock().unwrap_or_else(|e| e.into_inner()).get(&id)?.clone();
        weak.upgrade().map(EeColorRef)
    }

    // ---- EELobbyColorButton

    fn set_color(&self, color: i32) -> bool {
        if self.color.get() != color && (0..16).contains(&color) {
            self.color.set(color);
            self.op1(Op::Invalidate, self.me());
            return true;
        }
        false
    }

    fn button_paint(&self, g: isize) {
        self.op(Op::BasePaint, self.me(), g, 0, 0, 0, 0);
        self.op(Op::SetColor, g, palette(self.color.get() as usize) as isize, 0, 0, 0, 0);
        let w = self.op1(Op::Width, self.me());
        let h = self.op1(Op::Height, self.me());
        self.op(Op::FillRect, g, 0, 0, w, h, 0);
        if self.op1(Op::IsDisabled, self.me()) == 0 {
            let w = self.op1(Op::Width, self.me());
            let h = self.op1(Op::Height, self.me());
            let pressed = self.op1(Op::IsPressed, self.me());
            self.op(Op::Draw3DFrame, g, 0, 0, w, h, pressed);
        }
    }

    /// HandleActivate: the chooser made once; open, it closes; else it opens centred below the button.
    fn activate(&self) {
        if self.chooser.get() == 0 {
            let c = if ee_won_net::cppnet::bound() {
                chooser_new(&|op, a, b, c, d| self.op(op, a, b, c, d, 0, 0))
            } else {
                self.op1(Op::ChooserNew, 0)
            };
            let old = self.chooser.replace(c);
            if old != 0 {
                self.op1(Op::Release, old);
            }
            self.op(Op::SetDesiredSize, c, 0, 0, 0, 0, 0);
            self.op(Op::AddListener, c, self.me(), 0, 0, 0, 0);
        } else if self.op1(Op::Parent, self.chooser.get()) != 0 {
            self.op(Op::ClosePopup, self.me(), self.chooser.get(), 0, 0, 0, 0);
            return;
        }
        if let Some(rust) = self.chooser_rust() {
            rust.selected.set(-1);
        }
        let w = self.op1(Op::Width, self.me());
        let cw = self.op1(Op::Width, self.chooser.get());
        let mut x = ((w as i32).wrapping_sub(cw as i32)) / 2;
        let mut y = self.op1(Op::Height, self.me()) as i32;
        self.op(Op::LocalToRoot, self.me(), &mut x as *mut i32 as isize, &mut y as *mut i32 as isize, 0, 0, 0);
        if ee_won_net::cppnet::bound() {
            open_popup(&|op, a, b, c, d| self.op(op, a, b, c, d, 0, 0), self.me(), self.chooser.get(), x, y);
        } else {
            self.op(Op::OpenPopup, self.me(), self.chooser.get(), x as isize, y as isize, 0, 0);
        }
    }

    fn button_event(&self, event: isize, end_popup: bool) {
        if end_popup {
            let selected = self.chooser_rust().map_or(-1, |c| c.selected.get());
            if self.set_color(selected) {
                self.op1(Op::FireColorChanged, self.me());
            }
        } else {
            self.op(Op::BaseEvent, self.me(), event, 0, 0, 0, 0);
        }
    }

    // ---- EELobbyColorChooser

    fn added_to_parent(&self) {
        self.op1(Op::BaseAddedToParent, self.me());
        self.hover.set(-1);
        let game = self.op1(Op::MyGame, 0);
        if game != 0 {
            let mut taken = [false; 16];
            let handle = self.op1(Op::GameRust, game);
            game_call(handle, GC::GetTakenColors, taken.as_mut_ptr() as isize, -1, 0);
            for (t, v) in self.taken.iter().zip(taken) {
                t.set(v);
            }
        }
    }

    fn mouse_move(&self, x: i32, y: i32) {
        let hover = swatch_at(x, y);
        if hover != self.hover.get() {
            self.hover.set(hover);
            self.op1(Op::Invalidate, self.me());
        }
    }

    fn mouse_down(&self) {
        let h = self.hover.get();
        if (0..16).contains(&h) && !self.taken[h as usize].get() {
            self.selected.set(h);
            self.op(Op::ClosePopup, self.me(), self.me(), 0, 0, 0, 0);
        }
    }

    fn mouse_exit(&self) {
        self.op1(Op::BaseMouseExit, self.me());
        if self.hover.get() != -1 {
            self.hover.set(-1);
            self.op1(Op::Invalidate, self.me());
        }
    }

    fn chooser_paint(&self, g: isize) {
        self.op(Op::BasePaint, self.me(), g, 0, 0, 0, 0);
        self.op1(Op::SetMenuBackColor, g);
        let w = self.op1(Op::Width, self.me());
        let h = self.op1(Op::Height, self.me());
        self.op(Op::FillRect, g, 0, 0, w, h, 0);
        let w = self.op1(Op::Width, self.me());
        let h = self.op1(Op::Height, self.me());
        self.op(Op::DrawFrame, g, 0, 0, w, h, 0);
        let s = SWATCH as isize;
        for i in 0..16 {
            if self.taken[i].get() {
                continue;
            }
            let x = (MARGIN + PITCH * (i as i32 % 4)) as isize;
            let y = (MARGIN + PITCH * (i as i32 / 4)) as isize;
            self.op(Op::SetColor, g, palette(i) as isize, 0, 0, 0, 0);
            self.op(Op::FillRect, g, x, y, s, s, 0);
            self.op(Op::SetColor, g, 0x888888, 0, 0, 0, 0);
            self.op(Op::DrawRect, g, x, y, s, s, 0);
            if i as i32 == self.hover.get() {
                self.op(Op::Draw3DFrame, g, x, y, s, s, 0);
            }
        }
    }

    /// One inward call.
    pub fn call(&self, call: EeWonEeColorCall, a: isize, b: isize, _c: isize) -> isize {
        use EeWonEeColorCall as C;
        use EeWonEeColorKind as K;
        match (self.kind, call) {
            (K::Button, C::SetColor) => return self.set_color(a as i32) as isize,
            (K::Button, C::GetColor) => return self.color.get() as isize,
            (K::Button, C::Paint) => self.button_paint(a),
            (K::Button, C::Activate) => self.activate(),
            (K::Button, C::Event) => self.button_event(a, b != 0),
            (K::Button, C::Field) => return if a == 0 { self.chooser.get() } else { 0 },
            (K::Chooser, C::Paint) => self.chooser_paint(a),
            (K::Chooser, C::AddedToParent) => self.added_to_parent(),
            (K::Chooser, C::MouseMove) => self.mouse_move(a as i32, b as i32),
            (K::Chooser, C::MouseDown) => self.mouse_down(),
            (K::Chooser, C::MouseExit) => self.mouse_exit(),
            (K::Chooser, C::SetSelected) => self.selected.set(a as i32),
            (K::Chooser, C::Field) => {
                return match a {
                    0 => self.hover.get() as isize,
                    1 => self.selected.get() as isize,
                    2..=17 => self.taken[a as usize - 2].get() as isize,
                    _ => 0,
                }
            }
            _ => {}
        }
        0
    }

    /// The destructor: the button's chooser released (its `SmartPtr`).
    fn release_all(&self) {
        let c = self.chooser.replace(0);
        if c != 0 {
            self.op1(Op::Release, c);
        }
    }
}

/// The calls out of the compositions below: the host's op with `a`..`d`.
type Out<'a> = &'a dyn Fn(Op, isize, isize, isize, isize) -> isize;

/// ChooserNew's statements (R6 WON round 35): the chooser made, then the button's reference on it.
fn chooser_new(out: Out) -> isize {
    let c = out(Op::ChooserAlloc, 0, 0, 0, 0);
    out(Op::ChooserAddRef, c, 0, 0, 0);
    c
}

/// OpenPopup's statements: the params for the chooser at (x, y) owned by the button `me`, avoiding the button's
/// height above y, the button the input component; opened, then the local gone.
fn open_popup(out: Out, me: isize, chooser: isize, x: i32, y: i32) {
    let p = out(Op::PopupNew, me, chooser, x as isize, y as isize);
    let h = out(Op::Height, me, 0, 0, 0);
    out(Op::PopupAvoidHeight, me, p, h, 0);
    let h = out(Op::Height, me, 0, 0, 0) as i32;
    out(Op::PopupAvoidY, me, p, y.wrapping_sub(h) as isize, 0);
    out(Op::PopupInput, me, p, 0, 0);
    out(Op::PopupOpen, me, p, 0, 0);
    out(Op::PopupFree, me, p, 0, 0);
}

#[cfg(test)]
#[path = "eecolor_tests.rs"]
mod tests;
