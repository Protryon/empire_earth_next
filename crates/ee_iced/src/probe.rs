//! What the test fixture lists of an iced screen: every widget that reports a [`ProbeTag`] (the skinned button
//! does) with its key, label and bounds, gathered by an iced operation after each frame's layout.

use iced_core::widget::Operation;
use iced_core::Rectangle;

/// A probed widget's report, handed to the probe through `Operation::custom`.
pub struct ProbeTag {
    pub key: &'static str,
    pub label: String,
}

/// One probed widget: its key (stable, what the fixture's `iclick` names), label and bounds (logical pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct Probed {
    pub key: &'static str,
    pub label: String,
    pub bounds: Rectangle,
}

/// The operation that gathers [`Probed`]s.
#[derive(Default)]
pub struct Probe {
    pub found: Vec<Probed>,
}

impl Operation for Probe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn custom(&mut self, _id: Option<&iced_core::widget::Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(tag) = state.downcast_ref::<ProbeTag>() {
            self.found.push(Probed { key: tag.key, label: tag.label.clone(), bounds });
        }
    }
}

/// The probed widgets of `element` laid out at `size`: what the fixture would list of it (for tests of screens and
/// widgets).
pub fn probe<M, R: crate::UiRenderer>(
    element: iced_core::Element<'_, M, iced_core::Theme, R>,
    size: iced_core::Size,
    renderer: &mut R,
) -> Vec<Probed> {
    let cache = iced_runtime::user_interface::Cache::default();
    let mut ui = iced_runtime::UserInterface::build(element, size, cache, renderer);
    let mut probe = Probe::default();
    ui.operate(renderer, &mut probe);
    probe.found
}
