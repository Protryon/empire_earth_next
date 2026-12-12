//! Navigation for the HUD and scenario editor. Iced menu layers are tracked
//! separately. A covered world stays on the stack and reopens when uncovered.

mod layers;

use super::world_form::{self, Slot};
use crate::frame::FrameGuard;
use core::ffi::c_void;
use ee_base::plat_ui::rect::UiRect;
use std::sync::Mutex;

pub(crate) type Handle = *mut c_void;

#[derive(Default)]
struct State {
    stack: Vec<usize>,
    visible: Vec<usize>,
    covered: bool,
    input_requested: bool,
}

static STATE: Mutex<State> =
    Mutex::new(State { stack: Vec::new(), visible: Vec::new(), covered: false, input_requested: false });

fn handle(address: usize) -> Handle {
    core::ptr::with_exposed_provenance_mut(address)
}

pub(crate) fn current_form_ptr() -> Handle {
    handle(STATE.lock().unwrap().stack.last().copied().unwrap_or_default())
}

pub(crate) fn form_by_id(id: u32) -> Handle {
    world_form::by_id(id)
}

pub(crate) fn is_visible(form: Handle) -> bool {
    STATE.lock().unwrap().visible.contains(&(form as usize))
}

pub(crate) fn on_stack(form: Handle) -> bool {
    STATE.lock().unwrap().stack.contains(&(form as usize))
}

pub(crate) fn visible_forms() -> Vec<usize> {
    STATE.lock().unwrap().visible.clone()
}

pub(crate) fn stacked_forms() -> Vec<usize> {
    STATE.lock().unwrap().stack.clone()
}

pub(crate) fn stack_snapshot() -> Vec<(Handle, bool)> {
    let state = STATE.lock().unwrap();
    state.stack.iter().map(|&f| (handle(f), state.visible.contains(&f))).collect()
}

pub(crate) fn set_top_covered(covered: bool) {
    STATE.lock().unwrap().covered = covered;
}

pub(crate) fn top_covered() -> bool {
    STATE.lock().unwrap().covered
}

pub(crate) fn request_input_update() {
    STATE.lock().unwrap().input_requested = true;
}

pub(crate) fn input_requested() -> bool {
    STATE.lock().unwrap().input_requested
}

pub(crate) fn finish_input() {
    STATE.lock().unwrap().input_requested = false;
}

pub(crate) fn reset() {
    *STATE.lock().unwrap() = State::default();
}

pub(crate) fn forget(form: Handle) {
    let mut state = STATE.lock().unwrap();
    state.stack.retain(|&f| f != form as usize);
    state.visible.retain(|&f| f != form as usize);
}

// Hold the recursive frame guard through each transition, releasing the
// collection mutex before calling game code that can query the same stack.
pub(crate) fn push(form: Handle) {
    let _guard = FrameGuard::hold();
    if world_form::get(form).is_some() {
        layers::push(&mut Live, form as usize);
    }
}

pub(crate) fn pop() {
    let _guard = FrameGuard::hold();
    layers::pop(&mut Live);
}

pub(crate) fn pop_to(form: Handle) {
    let _guard = FrameGuard::hold();
    layers::pop_to(&mut Live, form as usize);
}

pub(crate) fn swap(form: Handle) {
    let _guard = FrameGuard::hold();
    if world_form::get(form).is_some() {
        layers::swap_form(&mut Live, form as usize);
    }
}

struct Live;

impl Live {
    fn notify(&self, form: usize, slot: Slot) {
        #[cfg(not(test))]
        super::list_kinds::form_member(handle(form), slot);
        #[cfg(test)]
        if let Some(state) = world_form::get(handle(form)) {
            match slot {
                Slot::Open => state.open(),
                Slot::Close => state.close(),
                Slot::Activate => state.activate(),
                Slot::Deactivate => state.deactivate(),
                _ => unreachable!(),
            }
        }
    }
}

impl layers::StackHost for Live {
    fn stack_len(&self) -> usize {
        STATE.lock().unwrap().stack.len()
    }
    fn stack(&self, i: usize) -> usize {
        STATE.lock().unwrap().stack[i]
    }
    fn stack_push(&mut self, form: usize) {
        STATE.lock().unwrap().stack.push(form);
    }
    fn stack_pop(&mut self) {
        STATE.lock().unwrap().stack.pop();
    }
    fn visible_len(&self) -> usize {
        STATE.lock().unwrap().visible.len()
    }
    fn visible(&self, i: usize) -> usize {
        STATE.lock().unwrap().visible[i]
    }
    fn visible_push(&mut self, form: usize) {
        STATE.lock().unwrap().visible.push(form);
    }
    fn visible_pop(&mut self) {
        STATE.lock().unwrap().visible.pop();
    }
    fn visible_insert(&mut self, i: usize, form: usize) {
        STATE.lock().unwrap().visible.insert(i, form);
    }
    fn visible_erase(&mut self, i: usize) {
        STATE.lock().unwrap().visible.remove(i);
    }
    fn rect(&self, form: usize) -> UiRect {
        world_form::get(handle(form)).map_or_else(UiRect::default, |state| state.rectangle())
    }
    fn open(&mut self, form: usize) {
        self.notify(form, Slot::Open);
    }
    fn close(&mut self, form: usize) {
        self.notify(form, Slot::Close);
    }
    fn activate(&mut self, form: usize) {
        self.notify(form, Slot::Activate);
    }
    fn deactivate(&mut self, form: usize) {
        self.notify(form, Slot::Deactivate);
    }
    #[cfg(test)]
    fn forms_len(&self) -> usize {
        self.stack_len()
    }
    #[cfg(test)]
    fn forms(&self, i: usize) -> usize {
        self.stack(i)
    }
    #[cfg(test)]
    fn form_id(&self, form: usize) -> u32 {
        world_form::get(handle(form)).unwrap().id()
    }
    #[cfg(test)]
    fn relayout(&mut self, form: usize, rect: UiRect) {
        world_form::get(handle(form)).unwrap().set_rectangle(rect);
    }
}
