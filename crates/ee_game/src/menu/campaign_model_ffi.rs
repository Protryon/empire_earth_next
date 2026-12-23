//! Shared campaign model for editor events and the iced bridge.
use crate::menu::campaign_model::CampaignModel;
use crate::menu::campaign_model_calls::CampaignFiles;
use crate::ui_host::game_cpp::Ffi;
use std::cell::RefCell;

thread_local! {
    /// The campaign editor's model but its campaign (the UI thread's). No host call re-enters the editor's events, so
    /// it is borrowed across the model's host calls.
    static MODEL: RefCell<CampaignModel> = RefCell::default();
}

pub(super) fn with_model<R>(f: impl FnOnce(&mut CampaignModel) -> R) -> R {
    MODEL.with_borrow_mut(f)
}
pub(crate) fn unlocked() -> bool {
    with_model(|m| m.unlocked(&mut CampaignFiles(Ffi)))
}
