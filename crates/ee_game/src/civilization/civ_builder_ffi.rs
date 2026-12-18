//! Civilization builder events use the screen stack and the builder model's form ids.

use std::sync::Mutex;

use crate::civilization::civ_builder::{CivBuilder, CivBuilderHost};
use crate::civilization::civ_builder_model::is_builder_form;
use crate::civilization::{civ_whole, civ_whole_ffi::Host};

static CIV_BUILDER: Mutex<CivBuilder> = Mutex::new(CivBuilder::new());

struct BuilderEvent {
    host: Host,
    form: usize,
}

/// The current builder screen is the sender for button and posted events.
pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    if !crate::civilization::civ_builder::is_civ_builder_event(event) {
        return None;
    }
    let form = crate::iced_ui::nav_top_form().filter(|&id| is_builder_form(i64::from(id)))?;
    dispatch_on(form, event, sim_world)
}

fn dispatch_on(form: u32, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::civilization::civ_builder::dispatch(
        &mut BuilderEvent { host: Host::for_event(sim_world)?, form: form as usize },
        &CIV_BUILDER,
        event,
        sim_world,
    )
}

/// One of the builder's forms pushed (`CivBuilderPushForm`): its screen on the screen stack, its music, then its
/// open event (the builder's, set before the push).
pub(crate) fn push(form: i64, sim_world: &mut ee_sim::World) {
    crate::iced_ui::nav_push(form as u32, sim_world);
    let open = crate::iced_ui::with_civ_builder(|m| m.events.get(&form).map(|&(open, _)| open));
    if let Some(event) = open.filter(|&e| e != 0) {
        dispatch_on(form as u32, event as u32, sim_world);
    }
}

/// One of the builder's forms closed (popped from the screen stack): its close event.
pub(crate) fn closed(form: u32, sim_world: &mut ee_sim::World) {
    let close = crate::iced_ui::with_civ_builder(|m| m.events.get(&i64::from(form)).map(|&(_, close)| close));
    if let Some(event) = close.filter(|&e| e != 0) {
        dispatch_on(form, event as u32, sim_world);
    }
}

impl CivBuilderHost for BuilderEvent {
    fn call(&mut self, op: u32, a: u32, sim_world: &mut ee_sim::World) -> u32 {
        civ_whole::event_call(&mut self.host, self.form, op, a, sim_world).expect("builder event op")
    }
    fn text(&mut self, which: u32) -> Vec<u8> {
        civ_whole::event_text(which).expect("builder event text")
    }
    fn put_text(&mut self, which: u32, text: &[u8], sim_world: &mut ee_sim::World) -> u32 {
        civ_whole::event_put_text(&mut self.host, which, text, sim_world).expect("builder event output")
    }
}
