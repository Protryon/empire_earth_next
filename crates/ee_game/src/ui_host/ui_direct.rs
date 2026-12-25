//! The UI cluster's host cases answered on Rust objects directly (round 2): the UI thread's messages and the screens'
//! calls on the main form's record and the toolkit's objects. An op that is not here is answered elsewhere (`None`).
//! Only the hosts' adapters call this module.

// (the casts of the C `unsigned long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use crate::hud::hud_direct::resource_string;

/// `kFormSplash`, its `kSplashLoadLabel` (ee/EEUIManager.h).
const SPLASH_LOAD_LABEL: u32 = 3;

/// `ShowEpochName` (0x2769da): the local player's epoch name in the main game form's title label.
pub(crate) fn show_epoch_name(sim_world: &ee_sim::World) {
    let id = ee_sim::world::WorldView::from_world(sim_world).and_then(|world| {
        let tree = world.current_player()?.player().objects.technologies?;
        Some(i64::from(sim_world.tech().tree_fields(tree).epoch_name_id))
    });
    if let Some(id) = id {
        crate::iced_ui::hud_model::record_label(
            crate::iced_ui::hud::Control::Title,
            resource_string(id).unwrap_or(b""),
        );
    }
}

/// `ShowLoadingText` (0x279fbc): the string on the splash form's load label while it is the current form (the loading
/// screen is model-backed: the top screen of all, its label its model's).
pub(crate) fn show_loading_text(text: u32) {
    if crate::ui_runtime::ui_objects::manager().is_some()
        && crate::iced_ui::nav_top() == Some(crate::iced_ui::ScreenId::Splash)
    {
        let text = resource_string(text.into()).unwrap_or(b"");
        crate::iced_ui::with_nav_model(crate::iced_ui::ScreenId::Splash, |model| {
            model.set_label(SPLASH_LOAD_LABEL, text)
        });
    }
}

/// Physics requests attention on the options button.
pub(crate) fn options_button_blink() {
    crate::iced_ui::hud_model::record_blink(crate::iced_ui::hud::Control::Options, true);
}

/// The options button stops asking for attention.
pub(crate) fn options_button_seen() {
    crate::iced_ui::hud_model::record_blink(crate::iced_ui::hud::Control::Options, false);
}
