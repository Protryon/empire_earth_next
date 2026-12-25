//! Civilization builder events use the screen stack.

use crate::civilization::civ_builder::{self, CivBuilderEvent, CivBuilderHost, OpenButtons};
use crate::civilization::civ_builder_model::BuilderForm;
use crate::civilization::civ_whole::BuilderEvent;
use crate::civilization::civ_whole_ffi::Host;

/// The event dispatcher handles its own dialogs. UI events have no return value.
pub(crate) fn dispatch(event: CivBuilderEvent, sim_world: &mut ee_sim::World) {
    let form = crate::iced_ui::nav_top().and_then(BuilderForm::of_screen);
    if let Some(mut builder) = form.and_then(|form| builder(form, sim_world)) {
        let _ = civ_builder::dispatch(&mut builder, event, sim_world);
    }
}

fn builder(form: BuilderForm, sim_world: &ee_sim::World) -> Option<BuilderEvent<Host>> {
    Some(BuilderEvent { host: Host::for_event(sim_world)?, form })
}

/// The buttons the builder form opens with; `None` for a dialog, and before the builder was ever opened.
fn open_buttons(form: BuilderForm) -> Option<OpenButtons> {
    crate::iced_ui::with_civ_builder(|m| m.open_buttons).filter(|_| form == BuilderForm::Builder)
}

/// One of the builder's forms pushed (`CivBuilderPushForm`): its screen on the screen stack, its music, then the
/// builder's buttons.
pub(crate) fn push(form: BuilderForm, sim_world: &mut ee_sim::World) {
    crate::iced_ui::nav_push(form.screen(), sim_world);
    if let Some(buttons) = open_buttons(form) {
        if let Some(mut builder) = builder(form, sim_world) {
            civ_builder::opened(&mut builder, buttons);
        }
    }
}

/// One of the builder's forms closed (popped from the screen stack): with the builder's own, the edited civilization
/// is deleted.
pub(crate) fn closed(form: BuilderForm, sim_world: &mut ee_sim::World) {
    if open_buttons(form).is_some() {
        if let Some(mut builder) = builder(form, sim_world) {
            builder.clean_up();
        }
    }
}
