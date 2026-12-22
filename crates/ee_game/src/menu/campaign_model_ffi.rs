//! Shared campaign model for editor events and the iced bridge.
use crate::menu::campaign_model_calls::CampaignFiles;
use crate::ui_host::game_cpp::Ffi;
use std::sync::Mutex;

use crate::menu::campaign_model::CampaignModel;

/// The model (the original's `gCampaignEditor` but its campaign). No host op re-enters the editor's events, so the
/// lock is held across the model's host calls.
static MODEL: Mutex<CampaignModel> = Mutex::new(CampaignModel {
    campaigns: Vec::new(),
    available: Vec::new(),
    password: Vec::new(),
    is_new: false,
    password_entered: false,
    error: Vec::new(),
    list_ok: false,
});

pub(super) fn model() -> std::sync::MutexGuard<'static, CampaignModel> {
    MODEL.lock().unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn unlocked() -> bool {
    model().unlocked(&mut CampaignFiles(Ffi))
}
