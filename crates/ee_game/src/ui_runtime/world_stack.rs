//! Navigation for the HUD and scenario editor. Iced menu layers are tracked
//! separately. A covered world stays on the stack and reopens when uncovered.

mod layers;

use crate::frame::FrameGuard;
use crate::ui_runtime::world_form::{self, Slot};
use core::ffi::c_void;
use ee_base::plat_ui::rect::UiRect;
use std::sync::{Arc, Mutex};
use world_form::WorldForm;

pub(crate) type Handle = *mut c_void;

// Navigation keeps the registered owner alive through callbacks. A replacement
// with the same database ID is a different form.
#[derive(Clone)]
struct Layer(Arc<WorldForm>);

impl PartialEq for Layer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for Layer {}

#[derive(Default)]
struct State {
    stack: Vec<Layer>,
    visible: Vec<Layer>,
    covered: bool,
    input_requested: bool,
}

static STATE: Mutex<State> =
    Mutex::new(State { stack: Vec::new(), visible: Vec::new(), covered: false, input_requested: false });

fn handle(address: usize) -> Handle {
    core::ptr::with_exposed_provenance_mut(address)
}

pub(crate) fn current_form_ptr() -> Handle {
    current().map_or(core::ptr::null_mut(), |form| handle(form.address()))
}

pub(crate) fn current() -> Option<Arc<WorldForm>> {
    STATE.lock().unwrap().stack.last().map(|layer| layer.0.clone())
}

pub(crate) fn form_by_id(id: u32) -> Handle {
    world_form::by_id(id).map_or(core::ptr::null_mut(), |state| handle(state.address()))
}

pub(crate) fn is_visible(form: Handle) -> bool {
    STATE.lock().unwrap().visible.iter().any(|layer| layer.0.address() == form as usize)
}

pub(crate) fn on_stack(form: Handle) -> bool {
    STATE.lock().unwrap().stack.iter().any(|layer| layer.0.address() == form as usize)
}

pub(crate) fn visible_forms() -> Vec<Arc<WorldForm>> {
    STATE.lock().unwrap().visible.iter().map(|layer| layer.0.clone()).collect()
}

pub(crate) fn stacked_forms() -> Vec<Arc<WorldForm>> {
    STATE.lock().unwrap().stack.iter().map(|layer| layer.0.clone()).collect()
}

pub(crate) fn stack_snapshot() -> Vec<(Arc<WorldForm>, bool)> {
    let state = STATE.lock().unwrap();
    state.stack.iter().map(|layer| (layer.0.clone(), state.visible.contains(layer))).collect()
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
    state.stack.retain(|layer| layer.0.address() != form as usize);
    state.visible.retain(|layer| layer.0.address() != form as usize);
}

// Hold the recursive frame guard through each transition, releasing the
// collection mutex before calling game code that can query the same stack.
pub(crate) fn push(form: Handle, sim_world: &mut ee_sim::World) {
    let _guard = FrameGuard::hold();
    if let Some(form) = world_form::get(form) {
        layers::push(&mut Live, Layer(form), sim_world);
    }
}

pub(crate) fn pop(sim_world: &mut ee_sim::World) {
    let _guard = FrameGuard::hold();
    layers::pop(&mut Live, sim_world);
}

pub(crate) fn pop_to(form: Handle, sim_world: &mut ee_sim::World) {
    let _guard = FrameGuard::hold();
    if let Some(form) = world_form::get(form) {
        layers::pop_to(&mut Live, Layer(form), sim_world);
    }
}

pub(crate) fn swap(form: Handle, sim_world: &mut ee_sim::World) {
    let _guard = FrameGuard::hold();
    if let Some(form) = world_form::get(form) {
        layers::swap_form(&mut Live, Layer(form), sim_world);
    }
}

struct Live;

impl Live {
    fn notify(&self, form: Layer, slot: Slot, sim_world: &mut ee_sim::World) {
        if form.0.registered() {
            let state = form.0;
            #[cfg(not(test))]
            state.dispatch(slot, sim_world);
            #[cfg(test)]
            match slot {
                Slot::Open => state.open(),
                Slot::Activate => state.activate(),
                Slot::Close | Slot::Deactivate => {}
            }
        }
    }
}

impl layers::StackHost for Live {
    type Form = Layer;
    fn stack_len(&self) -> usize {
        STATE.lock().unwrap().stack.len()
    }
    fn stack(&self, i: usize) -> Layer {
        STATE.lock().unwrap().stack[i].clone()
    }
    fn stack_push(&mut self, form: Layer) {
        STATE.lock().unwrap().stack.push(form);
    }
    fn stack_pop(&mut self) {
        STATE.lock().unwrap().stack.pop();
    }
    fn visible_len(&self) -> usize {
        STATE.lock().unwrap().visible.len()
    }
    fn visible(&self, i: usize) -> Layer {
        STATE.lock().unwrap().visible[i].clone()
    }
    fn visible_push(&mut self, form: Layer) {
        STATE.lock().unwrap().visible.push(form);
    }
    fn visible_pop(&mut self) {
        STATE.lock().unwrap().visible.pop();
    }
    fn visible_insert(&mut self, i: usize, form: Layer) {
        STATE.lock().unwrap().visible.insert(i, form);
    }
    fn visible_erase(&mut self, i: usize) {
        STATE.lock().unwrap().visible.remove(i);
    }
    fn rect(&self, form: Layer) -> UiRect {
        form.0.rectangle()
    }
    fn open(&mut self, form: Layer, sim_world: &mut ee_sim::World) {
        self.notify(form, Slot::Open, sim_world);
    }
    fn close(&mut self, form: Layer, sim_world: &mut ee_sim::World) {
        self.notify(form, Slot::Close, sim_world);
    }
    fn activate(&mut self, form: Layer, sim_world: &mut ee_sim::World) {
        self.notify(form, Slot::Activate, sim_world);
    }
    fn deactivate(&mut self, form: Layer, sim_world: &mut ee_sim::World) {
        self.notify(form, Slot::Deactivate, sim_world);
    }
    #[cfg(test)]
    fn forms_len(&self) -> usize {
        self.stack_len()
    }
    #[cfg(test)]
    fn forms(&self, i: usize) -> Layer {
        self.stack(i)
    }
    #[cfg(test)]
    fn form_id(&self, form: Layer) -> u32 {
        form.0.id()
    }
    #[cfg(test)]
    fn relayout(&mut self, form: Layer, rect: UiRect) {
        form.0.set_rectangle(rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::ptr::NonNull;

    #[test]
    fn an_old_snapshot_cannot_dispatch_to_a_replacement_at_the_same_address() {
        let mut token = 0u8;
        let address = NonNull::from(&mut token);
        let handle = address.as_ptr().cast();
        let register = || {
            world_form::register(address, world_form::FormSpec { form_id: 303, ..Default::default() });
            Layer(world_form::get(handle).unwrap())
        };
        let snapshot = register();
        snapshot.0.unregister();
        let replacement = register();
        assert!(snapshot != replacement);
        assert!(!snapshot.0.registered());
        assert!(replacement.0.registered());
        replacement.0.unregister();
    }

    #[test]
    fn snapshots_preserve_stack_order_while_a_covering_world_hides_the_previous_one() {
        let sim_world = &mut ee_sim::World::new();
        let mut first = 0u8;
        let mut second = 0u8;
        let a = NonNull::from(&mut first);
        let b = NonNull::from(&mut second);
        world_form::register(a, world_form::FormSpec { form_id: 301, ..Default::default() });
        world_form::register(b, world_form::FormSpec { form_id: 302, ..Default::default() });
        let a = a.as_ptr().cast();
        let b = b.as_ptr().cast();
        push(a, sim_world);
        push(b, sim_world);
        assert_eq!(stacked_forms().iter().map(|f| f.id()).collect::<Vec<_>>(), [301, 302]);
        assert_eq!(visible_forms().iter().map(|f| f.id()).collect::<Vec<_>>(), [302]);
        assert_eq!(
            stack_snapshot().iter().map(|(f, visible)| (f.id(), *visible)).collect::<Vec<_>>(),
            [(301, false), (302, true)]
        );
        set_top_covered(true);
        request_input_update();
        assert!(top_covered() && input_requested());
        finish_input();
        assert!(top_covered() && !input_requested());
        set_top_covered(false);
        pop_to(a, sim_world);
        assert_eq!(visible_forms().iter().map(|f| f.id()).collect::<Vec<_>>(), [301]);
        forget(a);
        assert!(stack_snapshot().is_empty());
        reset();
        world_form::get(a).unwrap().unregister();
        world_form::get(b).unwrap().unregister();
    }
}
