//! Menu models and their interaction with game settings, files and sessions.

pub mod campaign_editor;
#[cfg(not(test))]
pub(crate) mod campaign_editor_ffi;
pub mod campaign_model;
pub(crate) mod campaign_model_calls;
#[cfg(not(test))]
pub(crate) mod campaign_model_ffi;
pub mod chat;
#[cfg(not(test))]
pub(crate) mod chat_ffi;
pub mod chat_log;
pub(crate) mod chat_log_ffi;
pub mod custom_campaign;
pub mod debug_sound;
pub(crate) mod debug_sound_calls;
#[cfg(not(test))]
pub(crate) mod debug_sound_ffi;
pub mod dialog;
#[cfg(test)]
pub(crate) mod dialog_calls;
#[cfg(not(test))]
pub(crate) mod dialog_inputs_ffi;
pub mod diplomacy;
#[cfg(not(test))]
pub(crate) mod diplomacy_ffi;
pub(crate) mod display_modes;
pub(crate) mod file_archive;
pub(crate) mod form_managers;
pub mod main_game_options;
#[cfg(not(test))]
pub(crate) mod main_game_options_ffi;
pub mod menus;
#[cfg(not(test))]
pub(crate) mod menus_ffi;
pub mod post_game;
pub(crate) mod post_game_calls;
#[cfg(not(test))]
pub(crate) mod post_game_ffi;
pub(crate) mod question_answers_ffi;
pub mod save_load;
#[cfg(not(test))]
pub(crate) mod save_load_ffi;
pub mod scenario_screens;
#[cfg(not(test))]
pub(crate) mod scenario_screens_ffi;
pub(crate) mod sci_calls;
pub mod settings;
pub mod settings_form;
#[cfg(not(test))]
pub(crate) mod settings_form_ffi;
pub mod settings_model;
pub(crate) mod shell_calls;
#[cfg(test)]
pub mod shells;
#[cfg(test)]
pub mod shells_dialog;
pub mod shells_saved;
pub mod single_player;
pub(crate) mod single_player_ffi;
pub mod splash;
#[cfg(not(test))]
pub(crate) mod splash_ffi;
pub(crate) mod toolkit;
