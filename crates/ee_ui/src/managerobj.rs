//! UI manager state for the form stack, input events and layout.
//! The game initializes the manager before installing the HUD and keyboard bindings.
//!
//! The game and manager share the recursive frame lock while processing UI events and copying
//! frame data.

use core::ffi::c_void;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::manager::{self, EventHost, Form, StackHost, Trigger};
use crate::obj::{read_buf, rect_buf, write_buf, EeUiOp as Op, Host};
use crate::rect::{UiPoint, UiRect};

/// The inward calls (the C++ shim's methods). Rectangles and points travel in `f`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiManagerCall {
    /// `AddEventToTrigger(event a, form b, entity c)`.
    AddEventToTrigger = 2,
    /// `AddForm(a)` (winspool.h maps the name AddForm).
    AppendForm = 3,
    VisibleFormCount = 30,
    ProcessAllEventsForForm = 38,
}

// MgrFormCall's calls
const F_OPEN: isize = 0;
const F_CLOSE: isize = 1;
const F_ACTIVATE: isize = 2;
const F_DEACTIVATE: isize = 3;
const F_COPY: isize = 6;
const F_UPDATE_KEYBOARD: isize = 9;
const F_UPDATE_MOUSE: isize = 10;
const F_DELETE: isize = 11;
// MgrFormRectCall's
const R_RELAYOUT: isize = 3;
const R_MOUSE_LOCATION: isize = 4;

/// The manager's members.
struct State {
    stack: Vec<isize>,
    forms: Vec<isize>,
    visible: Vec<isize>,
    events: VecDeque<(usize, usize, usize)>,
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
    window_size: fn() -> (u32, u32),
    s: Mutex<State>,
}

fn at(v: &[isize], i: usize) -> isize {
    v.get(i).copied().unwrap_or(0)
}

/// The constructor's arguments.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Config {
    window_size: fn() -> (u32, u32),
}

impl EeUiManager {
    /// The manager state before graphics startup.
    pub(crate) fn blank(host: Host, c: Config) -> Self {
        let s = State {
            stack: Vec::new(),
            forms: Vec::new(),
            visible: Vec::new(),
            events: VecDeque::new(),
            force_update: false,
            top_covered: false,
        };
        EeUiManager { host, window_size: c.window_size, s: Mutex::new(s) }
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
        ee_base::plat_ui::frame::enter();
    }

    fn leave(&self) {
        ee_base::plat_ui::frame::leave();
    }

    fn top(&self) -> isize {
        self.with(|s| s.stack.last().copied().unwrap_or(0))
    }

    /// Release registered forms.
    fn release(&self) {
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
        self.op(Op::MgrHotKeysDelete, 0, 0, 0, 0);
        // Shutdown can leave events targeting a form that has just closed.
        // Drop their retained references without invoking the callbacks.
        for (event, _, _) in self.with(|s| core::mem::take(&mut s.events)) {
            crate::lle_hosts::chains::ref_release(event);
        }
        self.with(|s| {
            s.forms.clear();
            s.visible.clear();
        });
    }

    /// `Push`, `Pop`, `PopTo` and `SwapForm`: the body under the frame lock -> OK.
    fn locked(&self, body: impl FnOnce(&mut Stack)) {
        self.enter();
        body(&mut Stack(self));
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
        let mut i = 0;
        while let Some(form) = self.with(|s| s.visible.get(i).copied()) {
            result = self.op(Op::MgrFormCall, form, F_COPY, 0, 0);
            // the original pushed mVisibleForms[i] read again after the copy
            i += 1;
        }
        result
    }

    /// The base `UpdateKeyboard`: the top form's keyboard pass when the keyboard changed, a control holds it, or an
    /// update is forced.
    fn update_keyboard(&self) -> isize {
        let mut result = 0;
        self.enter();
        let top = self.top();
        let should_update = top != 0 && {
            let changed = self.op(Op::MgrKeyboardShouldUpdate, 0, 0, 0, 0) != 0;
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
    fn update_mouse(&self, p: UiPoint) -> isize {
        let mut result = 0;
        self.enter();
        let top = self.top();
        let should_update = top != 0 && !self.with(|s| s.top_covered) && {
            let changed = self.op(Op::MgrMouseShouldUpdate, 0, 0, 0, 0) != 0;
            changed || self.with(|s| s.force_update)
        };
        if should_update {
            self.op_f(Op::MgrFormRectCall, top, R_MOUSE_LOCATION, 0, [p.x, p.y, 0.0, 0.0]);
            result = self.op(Op::MgrFormCall, top, F_UPDATE_MOUSE, 0, 0);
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
    pub fn update_input(&self, x: f32, y: f32, shortcut: impl FnOnce() -> bool) {
        let top = self.top();
        let defer = top == 0;
        if defer || !shortcut() {
            self.update_keyboard();
        }
        self.update_mouse(UiPoint { x, y });
        self.finish_update();
    }

    /// Read the client area at layout time, including after a graphics mode change.
    pub(crate) fn window_size(&self) -> (u32, u32) {
        {
            (self.window_size)()
        }
    }

    pub fn relayout_all_forms(&self) {
        let (width, height) = self.window_size();
        manager::relayout_all_forms(&mut Stack(self), width, height);
    }

    fn finish_update(&self) {
        self.with(|s| s.force_update = false);
        self.enter();
        manager::process_all_events(&mut Events(self));
        self.leave();
    }

    /// Whether a screen that is not the toolkit's covers the top form (`ee_game`'s screen stack): its mouse pass is
    /// skipped while it is ([`Self::update_mouse`]), as under a toolkit form pushed over it.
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
    /// `f` is NULL or four live floats. Any provided pointers must remain live.
    pub unsafe fn call(&self, call: EeUiManagerCall, a: isize, b: isize, c: isize, f: *mut f32) -> isize {
        use EeUiManagerCall as C;
        // SAFETY: the contract
        let fl = unsafe { read_buf(f) };
        match call {
            C::AddEventToTrigger => {
                {
                    if a == 0 {
                        return 0;
                    }
                    crate::lle_hosts::chains::ref_reference(a as usize);
                }
                self.with(|s| s.events.push_back((a as usize, b as usize, c as usize)));
            }
            C::AppendForm => self.with(|s| s.forms.push(a)),
            C::VisibleFormCount => return self.with(|s| s.visible.len() as isize),
            C::ProcessAllEventsForForm => manager::process_all_events_for_form(&mut Events(self), a as *mut c_void),
        }
        // SAFETY: the contract
        unsafe { write_buf(f, fl) };
        0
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
    fn copied_clear(&mut self) {}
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
    fn relayout(&mut self, form: Form, rect: UiRect) {
        self.0.op_f(Op::MgrFormRectCall, form as isize, R_RELAYOUT, 0, rect_buf(rect));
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
        crate::lle_hosts::chains::ref_release(t.event as usize);
    }
    fn push_back(&mut self, t: Trigger) {
        self.0.with(|s| s.events.push_back((t.event as usize, t.form as usize, t.entity as usize)))
    }
}

// ---- the C ABI

/// Register the manager before its host can call back into the game.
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
