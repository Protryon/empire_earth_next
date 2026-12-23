//! A message box is queued like other model-backed screens. Its answer still runs on
//! the UI thread after the closing pop.

use crate::menu::dialog::{
    model::Model,
    request::{Answer, Request},
    Display,
};
use crate::ui_runtime::ui_objects;

pub(crate) fn show(display: Display, request: Request) {
    let mut model = Model::new(request, display, |id| {
        String::from_utf8_lossy(crate::hud::hud_direct::resource_string(id.into()).unwrap_or_default()).into_owned()
    });
    model.wrap_message();
    crate::iced_ui::request_modal(model);
}

pub(crate) fn post_answer(answer: Answer) {
    ui_objects::UiSignal::Answer(answer).post();
}
