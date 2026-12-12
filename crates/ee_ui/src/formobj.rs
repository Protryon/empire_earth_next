//! Form events, input and layout for the Iced renderer.
//! Access to form state goes through [`EeUiForm::with`]. Its mutex must be
//! released before host calls that can re-enter the form.

use core::ffi::c_void;
use std::sync::{Arc, Mutex};

use crate::form_state::{self, FormEvent, LifeHost};
use crate::layout::Layout;
use crate::obj::{buf_rect, read_buf, write_buf, EeUiHostFn, EeUiOp as Op, Host};
use crate::rect::{UiPoint, UiRect};

/// The form's events (the setters' index): 0..12 are `UIFormEventType`'s numbers (the database's form events).
pub(crate) const EV_OPEN: usize = 0;
pub(crate) const EV_CLOSE: usize = 1;
pub(crate) const EV_MOVE: usize = 11;
pub(crate) const EV_WHEEL: usize = 12;
pub(crate) const EV_UPDATE: usize = 13;
pub(crate) const EV_ACTIVATE: usize = 14;
pub(crate) const EV_DEACTIVATE: usize = 15;
pub(crate) const EV_KEYBOARD: usize = 16;
const EVENTS: usize = 17;

/// The inward calls (the C++ shim's methods). Rectangles and points travel in `f`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiFormCall {
    Activate = 1,
    Deactivate = 2,
    Close = 3,
    Open = 4,
    /// -> its result.
    CopyData = 5,
    RelayoutForm = 9,
    /// The virtual `SetRectangle(f)`'s base body.
    SetRectangle = 13,
    ShouldFadeIn = 34,
    /// One of the seventeen event setters: event index `a` (`EV_*`), the event `b`.
    SetEvent = 46,
    /// `SetLayout`: the four types 16 bits each in `a` (left, right, top, bottom), the offsets in `f` (same order).
    SetLayout = 52,
    UpdateMouseLocation = 62,
    DesignedHeight = 73,
    DesignedWidth = 74,
    /// -> 0, `f[0]` the opacity.
    FadeOpacity = 76,
    /// The event of index `a`.
    Event = 77,
    FormId = 78,
    HowLongOpen = 81,
    UseExclusiveCoords = 84,
    Manager = 85,
    /// -> the address of the mouse location (`GE2DPoint`'s layout).
    MouseLocation = 86,
    /// -> the address of the rectangle (`GERectangle`'s layout).
    Rectangle = 89,
    UseGdiForText = 92,
    DrawToolTipShadow = 93,
    SetDrawToolTipShadow = 94,
}

/// Initial state for a form with a custom layout. The caller resolves the
/// layout, flags and music before handing ownership to the form.
pub struct FormSpec {
    pub form_id: u32,
    pub layout: Layout,
    pub designed_width: u32,
    pub designed_height: u32,
    pub music: Vec<u8>,
    pub use_tool_tips: bool,
    pub use_exclusive_coords: bool,
}

/// The form's members.
struct State {
    draw_shadow: bool,
    layout: Layout,
    rect: UiRect,
    /// NUL-terminated.
    music: Vec<u8>,
    mouse: UiPoint,
    manager: isize,
    events: [isize; EVENTS],
    form_id: u32,
    designed_width: u32,
    designed_height: u32,
    open_time: u32,
    fade: f32,
    use_gdi: bool,
    exclusive: bool,
}

/// Typed reference to a live Rust `UIForm`.
pub type FormRef = Arc<EeUiForm>;

/// The Rust UIForm.
pub struct EeUiForm {
    host: Host,
    s: Mutex<State>,
    /// The C++ class (LLE/UI round 10: UIForm's family has no vtable; [`ee_ui_form_set_kind`]).
    kind: Mutex<EeUiFormKind>,
}

/// A form's class (UIForm's family: the kind its most derived constructor sets).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiFormKind {
    /// `UIForm`.
    Plain = 0,
    /// The game's `EEUIFMainGame`.
    MainGame = 1,
    /// The game's `EEUIFScenarioEditor`.
    ScenarioEditor = 2,
}

/// The family's once-virtual members ([`ee_ui_form_virtual`], [`ee_ui_form_base`]).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiFormSlot {
    Activate = 0,
    Deactivate = 1,
    /// `f` the rectangle.
    RelayoutForm = 3,
    UpdateKeyboard = 5,
    UpdateMouse = 6,
    Close = 8,
    CopyData = 9,
    Open = 12,
    /// `f` the rectangle.
    SetRectangle = 13,
    /// The destructor's own body (before the base's: the game's classes' members).
    Destroy = 14,
}

/// The game's kinds' overrides (ee_game registers them at start: ee_ui cannot depend on ee_game): `(kind, the C++
/// form, slot, a, b, f)` -> `Some(result)` when the kind overrides the slot, `None` for the base's.
pub type FormKindFn = fn(EeUiFormKind, *mut c_void, EeUiFormSlot, isize, isize, *mut f32) -> Option<isize>;

static FORM_KINDS: std::sync::OnceLock<FormKindFn> = std::sync::OnceLock::new();

/// Registers the game's kinds' overrides (once).
pub fn register_form_kinds(f: FormKindFn) {
    let _ = FORM_KINDS.set(f);
}

/// Drops a Rust-allocated `UIForm` (`ee_game` registers this at start).
pub type FormDropFn = unsafe fn(*mut c_void);

static FORM_DROP: std::sync::OnceLock<FormDropFn> = std::sync::OnceLock::new();

/// Registers the form destructor/deallocator (once).
pub fn register_form_drop(f: FormDropFn) {
    let _ = FORM_DROP.set(f);
}

/// Drops a live `UIForm*` through the registered form deallocator.
///
/// # Safety
/// `form` is NULL or a live Rust-allocated `UIForm*`.
pub(crate) unsafe fn drop_form(form: *mut c_void) {
    if let Some(f) = FORM_DROP.get() {
        // SAFETY: caller's contract
        unsafe { f(form) };
    }
}

impl EeUiForm {
    fn blank(manager: isize) -> State {
        State {
            draw_shadow: false,
            layout: Layout::default(),
            rect: UiRect::default(),
            music: vec![0],
            mouse: UiPoint::default(),
            manager,
            events: [0; EVENTS],
            form_id: 0,
            designed_width: 0,
            designed_height: 0,
            open_time: 0,
            fade: 0.0,
            use_gdi: false,
            exclusive: false,
        }
    }

    /// A plain form starts with no layout and no registered controls.
    pub fn new(host: Host, manager: isize, id: u32, gdi: bool) -> Self {
        let mut s = Self::blank(manager);
        s.form_id = id;
        s.use_gdi = gdi;
        EeUiForm { host, s: Mutex::new(s), kind: Mutex::new(EeUiFormKind::Plain) }
    }

    /// Apply the flags, music and geometry from the form record.
    fn with_layout(host: Host, manager: isize, d: FormSpec, gdi: bool) -> Self {
        let mut s = Self::blank(manager);
        s.form_id = d.form_id;
        s.draw_shadow = d.use_tool_tips;
        s.music = d.music;
        if s.music.last() != Some(&0) {
            s.music.push(0);
        }
        let f = EeUiForm { host, s: Mutex::new(s), kind: Mutex::new(EeUiFormKind::Plain) };
        f.with(|s| {
            s.layout = d.layout;
            s.designed_height = d.designed_height;
            s.designed_width = d.designed_width;
            s.use_gdi = gdi;
            s.exclusive = d.use_exclusive_coords;
        });
        f
    }

    pub fn id(&self) -> u32 {
        self.with(|s| s.form_id)
    }

    /// The state, for a closure that makes no call out.
    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.s.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn op(&self, op: Op, a: isize, b: isize) -> isize {
        self.host.op(op, a, b, 0, 0)
    }

    // ---- construction and destruction

    /// Release events, hot keys, groups, database controls.
    pub fn release(&self) {
        for ev in [
            EV_CLOSE,
            EV_OPEN,
            EV_KEYBOARD,
            EV_UPDATE,
            4,
            2,
            3,
            7,
            5,
            6,
            EV_MOVE,
            10,
            8,
            9,
            EV_WHEEL,
            EV_ACTIVATE,
            EV_DEACTIVATE,
            EV_OPEN,
            EV_CLOSE,
        ] {
            self.set_event(ev, 0);
        }
    }

    // ---- events

    /// Retain the replacement before releasing the old event. Reinstalling the
    /// same event is valid even if the form holds its only reference.
    fn set_event(&self, i: usize, event: isize) {
        if event != 0 {
            crate::lle_hosts::chains::ref_reference(event as usize);
        }
        let old = self.with(|s| core::mem::replace(&mut s.events[i], event));
        if old != 0 {
            crate::lle_hosts::chains::ref_release(old as usize);
        }
    }

    /// The event's `ProcessEvent(this, NULL)` when the form has it.
    fn fire(&self, i: usize) -> Option<isize> {
        let e = self.with(|s| s.events[i]);
        (e != 0).then(|| self.op(Op::FormEventProcess, e, 0))
    }

    // ---- the virtuals' base bodies

    /// The game's activation handler selects music before firing the form's events.
    pub fn activation_music(&self) -> Vec<u8> {
        self.with(|s| s.music.strip_suffix(&[0]).unwrap_or(&s.music).to_vec())
    }

    pub fn set_activation_music(&self, bytes: &[u8]) {
        self.with(|s| {
            s.music.clear();
            s.music.extend_from_slice(bytes.split(|&b| b == 0).next().unwrap_or_default());
            s.music.push(0);
        });
    }

    pub fn activate(&self) {
        self.fire(EV_ACTIVATE);
    }

    pub fn deactivate(&self) {
        self.fire(EV_DEACTIVATE);
    }

    /// The form's current rectangle in screen pixels.
    pub fn rectangle(&self) -> UiRect {
        self.with(|s| s.rect)
    }

    /// A once-virtual member by the form's kind: the game's kinds' override (registered), else the base's.
    ///
    /// # Safety
    /// `f` NULL or four live floats; `a`, `b` as the slot says.
    pub unsafe fn virt(&self, slot: EeUiFormSlot, a: isize, b: isize, f: *mut f32) -> isize {
        let kind = *self.kind.lock().unwrap_or_else(|e| e.into_inner());
        if kind != EeUiFormKind::Plain {
            if let Some(v) = FORM_KINDS.get().and_then(|g| g(kind, self.host.obj_ptr(), slot, a, b, f)) {
                return v;
            }
        }
        // SAFETY: the contract
        unsafe { self.base(slot, a, b, f) }
    }

    /// The base class's (`UIForm::`) once-virtual member.
    ///
    /// # Safety
    /// As [`EeUiForm::virt`].
    pub unsafe fn base(&self, slot: EeUiFormSlot, a: isize, b: isize, f: *mut f32) -> isize {
        use EeUiFormCall as C;
        use EeUiFormSlot as S;
        let call = match slot {
            S::Activate => C::Activate,
            S::Deactivate => C::Deactivate,
            S::RelayoutForm => C::RelayoutForm,
            // Gameplay and the editor dispatch their own inputs. The plain
            // layout form has no keyboard or pointer handlers.
            S::UpdateKeyboard | S::UpdateMouse => return 0,
            S::Close => C::Close,
            S::CopyData => C::CopyData,
            S::Open => C::Open,
            S::SetRectangle => C::SetRectangle,
            S::Destroy => return 0,
        };
        // SAFETY: f NULL or four live floats (the slots with a rectangle pass one)
        let r = unsafe { self.call(call, a, b, f) };
        // the void members answer 0; the long ones their result
        match slot {
            S::UpdateKeyboard | S::UpdateMouse | S::CopyData => r as i32 as isize,
            _ => 0,
        }
    }

    pub fn relayout(&self, parent: UiRect) {
        self.with(|s| s.rect = s.layout.calculate(&parent, false));
    }

    // ---- controls and groups

    pub(crate) fn mouse_location(&self) -> (f32, f32) {
        self.with(|s| (s.mouse.x, s.mouse.y))
    }
}

impl EeUiForm {
    // ---- focus, popup and help text

    /// Keep the pointer coordinates for world and editor gestures.
    pub fn update_mouse_location(&self, p: UiPoint) {
        self.with(|s| s.mouse = p);
    }

    /// The address of a field of the state (the getters answering a `const&`): stable while the object lives.
    fn field_addr(&self, f: impl FnOnce(&State) -> *const u8) -> isize {
        let s = self.s.lock().unwrap_or_else(|e| e.into_inner());
        f(&s) as isize
    }

    /// One inward call; `f` points at four floats (or is NULL for the calls without).
    ///
    /// # Safety
    /// `f` is NULL or four live floats; the calls taking an address (`AddHotKey`'s hot key, `SetMusicFileName`'s
    /// bytes) get a live one.
    pub unsafe fn call(&self, call: EeUiFormCall, a: isize, b: isize, f: *mut f32) -> isize {
        type C = EeUiFormCall;
        // SAFETY: the contract
        let buf = unsafe { read_buf(f) };
        let rect = buf_rect(&buf);
        match call {
            C::Activate => self.activate(),
            C::Deactivate => self.deactivate(),
            C::Close => form_state::close(&mut Life(self)),
            C::Open => form_state::open(&mut Life(self)),
            C::CopyData => return form_state::copy_data(&mut Life(self)) as isize,
            C::RelayoutForm => self.relayout(rect),
            C::SetRectangle => self.with(|s| s.rect = rect),
            C::ShouldFadeIn => return 0,
            C::SetEvent => {
                if (a as usize) < EVENTS {
                    self.set_event(a as usize, b);
                }
            }
            C::SetLayout => self.with(|s| {
                let t = |n: u32| ((a as u64 >> n) & 0xffff) as u32;
                s.layout = Layout {
                    left_offset: buf[0],
                    right_offset: buf[1],
                    top_offset: buf[2],
                    bottom_offset: buf[3],
                    left_type: t(0),
                    right_type: t(16),
                    top_type: t(32),
                    bottom_type: t(48),
                };
            }),
            C::UpdateMouseLocation => self.update_mouse_location(UiPoint { x: buf[0], y: buf[1] }),
            C::DesignedHeight => return self.with(|s| s.designed_height) as isize,
            C::DesignedWidth => return self.with(|s| s.designed_width) as isize,
            C::FadeOpacity => {
                let v = self.with(|s| s.fade);
                // SAFETY: the contract
                unsafe { write_buf(f, [v, 0.0, 0.0, 0.0]) };
            }
            C::Event => return self.with(|s| s.events.get(a as usize).copied().unwrap_or(0)),
            C::FormId => return self.id() as isize,
            C::HowLongOpen => {
                let now = self.op(Op::FormNow, 0, 0) as u32;
                return now.wrapping_sub(self.with(|s| s.open_time)) as isize;
            }
            C::UseExclusiveCoords => return self.with(|s| s.exclusive) as isize,
            C::Manager => return self.with(|s| s.manager),
            C::MouseLocation => return self.field_addr(|s| &s.mouse as *const UiPoint as *const u8),
            C::Rectangle => return self.field_addr(|s| &s.rect as *const UiRect as *const u8),
            C::UseGdiForText => return self.with(|s| s.use_gdi) as isize,
            C::DrawToolTipShadow => return self.with(|s| s.draw_shadow) as isize,
            C::SetDrawToolTipShadow => self.with(|s| s.draw_shadow = a != 0),
        }
        0
    }
}

/// The form as the algorithms of rounds 1-9 ask about it.
struct Life<'a>(&'a EeUiForm);

impl Life<'_> {}

impl LifeHost for Life<'_> {
    fn layout(&mut self, screen: UiRect) {
        self.0.with(|s| s.rect = s.layout.calculate(&screen, false));
    }
    fn window_size(&self) -> (u32, u32) {
        {
            let manager = self.0.with(|s| s.manager) as crate::direct::Cpp;
            crate::direct::manager(manager).map_or((0, 0), |manager| manager.window_size())
        }
    }
    fn now(&self) -> u32 {
        self.0.op(Op::FormNow, 0, 0) as u32
    }
    fn open_time(&self) -> u32 {
        self.0.with(|s| s.open_time)
    }
    fn set_open_time(&mut self, t: u32) {
        self.0.with(|s| s.open_time = t);
    }
    fn should_fade_in(&mut self) -> bool {
        false
    }
    fn set_fade_opacity(&mut self, v: f32) {
        self.0.with(|s| s.fade = v);
    }
    fn process_event(&mut self, which: FormEvent) -> Option<i32> {
        let i = match which {
            FormEvent::Update => EV_UPDATE,
            FormEvent::Open => EV_OPEN,
            FormEvent::Close => EV_CLOSE,
        };
        self.0.fire(i).map(|r| r as i32)
    }
    fn manager_process_events(&mut self) {
        self.0.op(Op::FormManagerProcessEvents, 0, 0);
    }
}

// ---- the C ABI

/// Register a plain form.
pub fn ee_ui_form_new(form: *mut c_void, host: EeUiHostFn, manager: *mut c_void, id: u32, gdi: bool) -> FormRef {
    crate::direct::made_ref(
        crate::direct::Kind::Form,
        form,
        Arc::new(EeUiForm::new(Host::new(form, host), manager as isize, id, gdi)),
    )
}

/// Register a form with the caller's layout.
pub fn ee_ui_form_with_layout(
    form: *mut c_void,
    host: EeUiHostFn,
    manager: *mut c_void,
    spec: FormSpec,
    gdi: bool,
) -> FormRef {
    crate::direct::made_ref(
        crate::direct::Kind::Form,
        form,
        Arc::new(EeUiForm::with_layout(Host::new(form, host), manager as isize, spec, gdi)),
    )
}

/// The destructor: the events, hot keys, groups, backgrounds, database controls, form manager and lock
/// released; the form unregistered.
pub fn ee_ui_form_free(form: &EeUiForm) {
    form.release();
    crate::direct::forget_cpp(crate::direct::Kind::Form, form.host.obj as *const core::ffi::c_void);
}

/// The form's class ([`EeUiFormKind`]: the most derived C++ constructor's).
pub fn ee_ui_form_set_kind(form: &EeUiForm, kind: EeUiFormKind) {
    *form.kind.lock().unwrap_or_else(|e| e.into_inner()) = kind;
}

/// The form's class.
pub fn ee_ui_form_kind(form: &EeUiForm) -> EeUiFormKind {
    *form.kind.lock().unwrap_or_else(|e| e.into_inner())
}

/// Returns the form's rectangle.
pub(crate) fn form_rect_of(form: &EeUiForm) -> UiRect {
    form.with(|s| s.rect)
}

/// A once-virtual member of the form `cpp` (the C++ `UIForm*`) by its kind ([`EeUiForm::virt`]).
///
/// # Safety
/// `cpp` a live form; `f` NULL or four live floats; `a`, `b` as the slot says.
pub unsafe fn ee_ui_form_virtual(cpp: *mut c_void, slot: EeUiFormSlot, a: isize, b: isize, f: *mut f32) -> isize {
    let Some(form) = crate::direct::form(cpp) else {
        return 0;
    };
    let mut z = [0.0f32; 4];
    let f = if f.is_null() { z.as_mut_ptr() } else { f };
    // SAFETY: the contract
    unsafe { form.virt(slot, a, b, f) }
}

/// The base class's once-virtual member (`UIForm::X()`, a kind's base call) of the Rust form `form`.
///
/// # Safety
/// As [`ee_ui_form_virtual`].
pub unsafe fn ee_ui_form_base(form: &EeUiForm, slot: EeUiFormSlot, a: isize, b: isize, f: *mut f32) -> isize {
    let mut z = [0.0f32; 4];
    let f = if f.is_null() { z.as_mut_ptr() } else { f };
    // SAFETY: the contract
    unsafe { form.base(slot, a, b, f) }
}

/// One of UIForm's methods ([`EeUiFormCall`]).
///
/// # Safety
/// `f` is NULL or four live floats; see [`EeUiForm::call`].
pub unsafe fn ee_ui_form_call(form: &EeUiForm, call: EeUiFormCall, a: isize, b: isize, f: *mut f32) -> isize {
    // SAFETY: the contract
    unsafe { form.call(call, a, b, f) }
}

#[cfg(test)]
#[path = "formobj_tests.rs"]
mod tests;
