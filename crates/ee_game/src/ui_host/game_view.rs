//! What the screens read of the game: the settings, the session, the world, the players, the campaign and the
//! intro, one named read each, and the sound objects' levels. Every read goes on the screens' trace (`sgvw.rs`).
//!
//! A read asks only the objects it needs, and a missing object answers with zero or an empty text: the session's
//! reads without a session, a player's without the player.

use ee_audio::sound::conductorobj::{self, ConductorId};
use ee_audio::sound::managerobj::{self, InstanceId, SoundManagerId};
use ee_base::ustring::until_nul;
use ee_sim::World;

use crate::hud::hud_views::{airport_selected, of_current_player, world_state};
use crate::hud::main_form::HotKeyMode;
use crate::hud::main_game::SpeedEntry;
use crate::lobby::lobby_form::EE_SCREENS_LE_SOURCE_LOBBY;
use crate::menu::chat::ChatEntry;
use crate::menu::menus::BuiltInCampaign;
use crate::menu::scenario_screens::{IntroFlags, IntroPage};
use crate::menu::splash::SplashSlot;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut};
use crate::ui_host::sgvw::{self, value};
use crate::ui_host::texts_calls::out_text;

/// A text up to its first 0 byte, on the trace.
fn text(name: &str, arg: u32, read: impl FnOnce(EeScreensShimOut)) -> Vec<u8> {
    sgvw::text(name, arg, || until_nul(&out_text(read)).to_vec())
}

// ---- the settings and the program's own state

/// The current rasterizer's index among the renderer's, 0 when it is none of them.
pub(crate) fn current_rasterizer<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    value("current_rasterizer", 0, || {
        let count = c.gv_rasterizer_count();
        (0..count).find(|&i| c.gv_rasterizer_is_current(i)).unwrap_or(0)
    })
}
/// How many rasterizers the settings screen lists.
pub(crate) fn rasterizer_count<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    value("rasterizer_count", 0, || c.gv_display_rasterizers())
}
/// Whether the settings offer Show Blood (the Korean release did not).
pub(crate) fn show_blood_allowed<C: Cpp + ?Sized>(c: &mut C) -> bool {
    value("show_blood_allowed", 0, || c.gv_not_korean())
}
pub(crate) fn difficulty<C: Cpp + ?Sized>(c: &mut C) -> i32 {
    value("difficulty", 0, || c.gv_difficulty())
}
pub(crate) fn free_camera() -> bool {
    value("free_camera", 0, || {
        crate::ui_runtime::ui_objects::manager().is_some_and(|manager| manager.session.camera.free())
    })
}
/// The session camera's mode, 0 without a camera.
pub(crate) fn camera_mode() -> u32 {
    value("camera_mode", 0, || {
        let manager = crate::ui_runtime::ui_objects::manager();
        manager.and_then(|manager| manager.owner.camera.snapshot()).map_or(0, |snapshot| snapshot.mode) as u32
    })
}
/// How the units behind buildings are shown.
pub(crate) fn hidden_mode<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    value("hidden_mode", 0, || c.gv_hidden_mode() as u32)
}
/// The main game form's hot key mode, the first without the form.
pub(crate) fn hot_key_mode<C: Cpp + ?Sized>(c: &mut C) -> HotKeyMode {
    value("hot_key_mode", 0, || if c.gv_main_form() { c.gv_hot_key_mode() } else { HotKeyMode::First })
}
/// An entry of the world's game speed table.
pub(crate) fn speed_entry<C: Cpp + ?Sized>(c: &mut C, entry: SpeedEntry) -> f32 {
    let (name, read): (&str, fn(&mut C) -> f32) = match entry {
        SpeedEntry::Step => ("speed_step", C::gv_speed_step),
        SpeedEntry::Lowest => ("speed_lowest", C::gv_speed_low),
        SpeedEntry::Highest => ("speed_highest", C::gv_speed_high),
    };
    value(name, 0, || read(c))
}
/// Whether the manager can show the form.
pub(crate) fn form_available(form: u32) -> bool {
    value("form_available", form, || crate::iced_ui::form_available(form))
}
/// The game screen is the active one.
pub(crate) fn screen_active<C: Cpp + ?Sized>(c: &mut C, world: &World) -> bool {
    value("screen_active", 0, || c.gv_screen_active(world))
}
/// A game's main form is kept while the scenario editor or another screen is shown.
pub(crate) fn has_saved_main_form<C: Cpp + ?Sized>(c: &mut C) -> bool {
    value("saved_main_form", 0, || c.gv_saved_main_form())
}
/// The player count of the loaded game's header, 0 without one.
pub(crate) fn header_players<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    value("header_players", 0, || c.gv_header_players())
}

// ---- the session

pub(crate) fn is_server<C: Cpp + ?Sized>(c: &mut C) -> bool {
    value("is_server", 0, || c.gv_comms() && c.gv_is_server())
}
pub(crate) fn is_client<C: Cpp + ?Sized>(c: &mut C) -> bool {
    value("is_client", 0, || c.gv_comms() && c.gv_is_client())
}
pub(crate) fn is_multiplayer<C: Cpp + ?Sized>(c: &mut C) -> bool {
    value("multiplayer_session", 0, || c.gv_comms() && c.gv_multiplayer_session())
}
/// How many communications ticks the physics thread has processed.
pub(crate) fn ticks_processed<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    value("ticks_processed", 0, || if c.gv_comms() { c.gv_cts_processed() } else { 0 })
}
/// The server is handing the game over, or the client plays a recording.
pub(crate) fn cannot_exit<C: Cpp + ?Sized>(c: &mut C) -> bool {
    value("cannot_exit", 0, || {
        c.gv_comms() && if c.gv_is_server() { c.gv_server_migrating() } else { c.gv_client_playback() }
    })
}
pub(crate) fn human_count<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    value("human_count", 0, || if c.gv_comms() { c.gv_humans() } else { 0 })
}

// ---- the world and the current player

pub(crate) fn user_paused(world: &World) -> bool {
    value("user_paused", 0, || world_state(world).user_paused)
}
pub(crate) fn player_count(world: &World) -> u32 {
    value("player_count", 0, || world_state(world).players)
}
pub(crate) fn current_player(world: &World) -> i32 {
    value("current_player", 0, || world_state(world).current_player)
}
pub(crate) fn teams_locked(world: &World) -> bool {
    value("teams_locked", 0, || world_state(world).teams_locked)
}
pub(crate) fn cheats_enabled(world: &World) -> bool {
    value("cheats_enabled", 0, || world_state(world).cheats)
}
pub(crate) fn has_player(world: &World) -> bool {
    value("has_player", 0, || world_state(world).has_player)
}
pub(crate) fn game_speed(world: &World) -> f32 {
    value("game_speed", 0, || world_state(world).game_speed)
}
/// The host locked the game's speed.
pub(crate) fn speed_locked<C: Cpp + ?Sized>(c: &mut C, world: &World) -> bool {
    value("speed_locked", 0, || c.gv_lock_speed(world))
}
/// How many buildings are placed but not begun.
pub(crate) fn ghost_count(world: &World) -> u32 {
    value("ghosts", 0, || world_state(world).ghosts)
}
/// The current player's selection holds an airport.
pub(crate) fn current_airport_selected(world: &World) -> bool {
    value("airport_selected", 0, || of_current_player(world, |player| airport_selected(player, world)).unwrap_or(false))
}
/// The current player only observes.
fn observes(world: &World) -> bool {
    of_current_player(world, |player| player.observer()).unwrap_or(false)
}
/// The chat asks whether the player observes; the fixture can force a yes.
pub(crate) fn chat_observer(world: &World) -> bool {
    value("chat_observer", 0, || observes(world) || crate::fixture::force::chat_observer_forced())
}
/// The recipients the current player's chat goes to.
pub(crate) fn chat_type(world: &World) -> u32 {
    value("chat_type", 0, || of_current_player(world, |player| player.player().saved.mChatType).unwrap_or(0))
}
/// An observer or a scenario's player has no Resign.
pub(crate) fn resign_hidden<C: Cpp + ?Sized>(c: &mut C, world: &World) -> bool {
    value("resign_hidden", 0, || observes(world) || c.gv_scenario_game(world))
}
/// The lobby's slot, as the loading screen shows it.
pub(crate) fn loading_slot<C: Cpp + ?Sized>(c: &mut C, index: u32, world: &World) -> SplashSlot {
    let begun = sgvw::begin();
    let slot = crate::lobby::lobby_calls::player(c, EE_SCREENS_LE_SOURCE_LOBBY, index, world).r;
    if let Some(read) = begun {
        sgvw::record(read, &format!("V loading_slot {index} -> {} {}", slot.kind as u8, u32::from(slot.is_local)));
    }
    SplashSlot { kind: (slot.kind as u8).into(), local: slot.is_local }
}
/// The colour of the player in a lobby slot.
pub(crate) fn slot_colour<C: Cpp + ?Sized>(c: &mut C, index: u32, world: &World) -> [f32; 3] {
    let slot = crate::lobby::lobby_calls::player(c, EE_SCREENS_LE_SOURCE_LOBBY, index, world);
    player_colour(c, slot.r.color)
}
/// The name in a lobby slot.
pub(crate) fn slot_name<C: Cpp + ?Sized>(c: &mut C, index: u32, world: &World) -> Vec<u8> {
    text("slot_name", index, |out| {
        out.0.extend_from_slice(&crate::lobby::lobby_calls::player(c, EE_SCREENS_LE_SOURCE_LOBBY, index, world).name)
    })
}
/// The chat log's lines, each its sender and its text; none without an interface.
pub(crate) fn chat_log() -> Vec<ChatEntry> {
    let begun = sgvw::begin();
    let lines =
        crate::ui_runtime::ui_objects::ui().map_or_else(Vec::new, |ui| crate::menu::chat_log_ffi::lines(ui.owner));
    if let Some(read) = begun {
        sgvw::record(read, &format!("V chat_log 0 -> {}", lines.len()));
        for (i, line) in lines.iter().enumerate() {
            sgvw::record(read, &format!("T chat_sender {i} -> {}", sgvw::quote(&line.sender)));
            sgvw::record(read, &format!("T chat_line {i} -> {}", sgvw::quote(&line.text)));
        }
    }
    lines
}
/// A colour of the players' table.
pub(crate) fn player_colour<C: Cpp + ?Sized>(c: &mut C, colour: u32) -> [f32; 3] {
    [c.gv_red(colour), c.gv_green(colour), c.gv_blue(colour)]
}

// ---- the campaign and the intro

pub(crate) fn campaign_checksum<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    value("campaign_checksum", 0, || c.gv_campaign_checksum())
}
pub(crate) fn all_scenarios_open<C: Cpp + ?Sized>(c: &mut C) -> bool {
    value("all_scenarios_open", 0, || c.gv_all_scenarios_open())
}
pub(crate) fn intro_flags<C: Cpp + ?Sized>(c: &mut C) -> IntroFlags {
    value("intro_flags", 0, || IntroFlags {
        in_game: c.gv_intro_in_game(),
        loading: c.gv_intro_loading(),
        campaign: c.gv_intro_campaign(),
        scroll_to_end: c.gv_intro_scroll(),
    })
}

// ---- the sound (nothing is done without its object; a destroyed one answers with the engine's error code)

fn conductor<C: Cpp + ?Sized>(c: &mut C) -> Option<ConductorId> {
    if !c.gv_has_conductor() {
        return None;
    }
    ConductorId::from_raw(c.gv_conductor())
}
fn sound_manager<C: Cpp + ?Sized>(c: &mut C) -> Option<SoundManagerId> {
    SoundManagerId::from_raw(c.gv_sound_manager())
}

/// The music's volume set: the engine's code.
pub(crate) fn set_conductor_volume<C: Cpp + ?Sized>(c: &mut C, volume: f32) -> i32 {
    value("set_conductor_volume", volume.to_bits(), || {
        conductor(c).map_or(0, |conductor| conductorobj::result_code(conductor.set_volume(volume)))
    })
}
pub(crate) fn conductor_volume<C: Cpp + ?Sized>(c: &mut C) -> f32 {
    value("conductor_volume", 0, || conductor(c).map_or(0.0, |conductor| conductor.fields().unwrap_or_default().volume))
}
pub(crate) fn set_reverb<C: Cpp + ?Sized>(c: &mut C, enabled: bool) {
    if let Some(conductor) = conductor(c) {
        let _ = conductor.set_reverb(enabled);
    }
}
/// The music plays or is stopped.
pub(crate) fn set_conductor_enabled<C: Cpp + ?Sized>(c: &mut C, enabled: bool) {
    if let Some(conductor) = conductor(c) {
        let _ = conductor.set_running(enabled);
    }
}
pub(crate) fn conductor_enabled<C: Cpp + ?Sized>(c: &mut C) -> bool {
    value("conductor_state", 0, || conductor(c).is_some_and(|conductor| conductor.fields().unwrap_or_default().running))
}
/// The sounds' volume set: the engine's code.
pub(crate) fn set_master_volume<C: Cpp + ?Sized>(c: &mut C, volume: f32) -> i32 {
    value("set_master_volume", volume.to_bits(), || {
        sound_manager(c).map_or(0, |manager| managerobj::result_code(manager.set_master_volume(volume)))
    })
}
pub(crate) fn master_volume<C: Cpp + ?Sized>(c: &mut C) -> f32 {
    value("master_volume", 0, || sound_manager(c).and_then(|manager| manager.master_volume()).unwrap_or(0.0))
}
pub(crate) fn max_channels<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    value("max_channels", 0, || sound_manager(c).and_then(|manager| manager.max_channels()).unwrap_or(0))
}
pub(crate) fn set_max_channels<C: Cpp + ?Sized>(c: &mut C, channels: u32) {
    if let Some(manager) = sound_manager(c) {
        let _ = manager.set_max_channels(channels);
    }
}
pub(crate) fn stop_sound<C: Cpp + ?Sized>(c: &mut C, sound: u32) {
    if let (Some(manager), Some(sound)) = (sound_manager(c), InstanceId::from_raw(sound)) {
        manager.stop(sound, false);
    }
}
pub(crate) fn set_sound_latency<C: Cpp + ?Sized>(c: &mut C, milliseconds: u32) {
    if let Some(manager) = sound_manager(c) {
        let _ = manager.set_latency(milliseconds);
    }
}

// ---- the texts

/// The rasterizer the settings (or their defaults) name.
pub(crate) fn rasterizer_setting<C: Cpp + ?Sized>(c: &mut C, defaults: bool) -> Vec<u8> {
    text("rasterizer_setting", defaults.into(), |out| {
        if defaults {
            c.gt_default_rasterizer_name(out)
        } else {
            c.gt_rasterizer_name(out)
        }
    })
}
/// The audio device the settings (or their defaults) name; empty for the system's.
pub(crate) fn audio_device<C: Cpp + ?Sized>(c: &mut C, defaults: bool) -> Vec<u8> {
    text("audio_device", defaults.into(), |out| {
        if defaults {
            c.gt_default_audio_device(out)
        } else {
            c.gt_audio_device(out)
        }
    })
}
pub(crate) fn game_version<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("version", 0, |out| c.gt_game_version(out))
}
/// The name the player typed for himself.
pub(crate) fn own_name<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("own_name", 0, |out| c.gt_player_name(out))
}
/// A built-in campaign's file name.
pub(crate) fn built_in_campaign<C: Cpp + ?Sized>(c: &mut C, campaign: BuiltInCampaign) -> Vec<u8> {
    let (name, read): (&str, fn(&mut C, EeScreensShimOut)) = match campaign {
        BuiltInCampaign::Roman => ("campaign_roman", C::gt_campaign_roman),
        BuiltInCampaign::Pacific => ("campaign_pacific", C::gt_campaign_pacific),
        BuiltInCampaign::Asian => ("campaign_asian", C::gt_campaign_asian),
        BuiltInCampaign::Tutorial => ("campaign_tutorial", C::gt_campaign_learning),
    };
    text(name, 0, |out| read(c, out))
}
pub(crate) fn saved_game_extension<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("saved_game_extension", 0, |out| c.gt_saved_game_extension(out))
}
pub(crate) fn scenario_extension<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("scenario_extension", 0, |out| c.gt_scenario_extension(out))
}
pub(crate) fn campaign_extension<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("campaign_extension", 0, |out| c.gt_campaign_extension(out))
}
/// The name the loading screen's registration line ends with.
pub(crate) fn registered_name<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("registered_name", 0, |out| c.gt_u530bc8(out))
}
/// Why the last campaign did not load.
pub(crate) fn campaign_error<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("campaign_error", 0, |out| c.gt_campaign_error(out))
}
pub(crate) fn last_saved_game<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("last_saved_game", 0, |out| c.gt_load_saved_game_name(out))
}
pub(crate) fn last_scenario<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("last_scenario", 0, |out| c.gt_load_scenario_name(out))
}
/// The files the last load check did not find, a line each.
pub(crate) fn missing_files<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("missing_files", 0, |out| c.gt_lobby_missing(out))
}
/// The loaded campaign's description.
pub(crate) fn loaded_campaign_description<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("loaded_campaign_description", 0, |out| c.gt_campaign_description(out))
}
/// The first scenario the loaded campaign names (the civilization it asks for).
pub(crate) fn loaded_campaign_first<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("loaded_campaign_first", 0, |out| c.gt_campaign_civilization(out))
}
/// The campaign the scenario select screen shows: its name, its description.
pub(crate) fn campaign_name<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("campaign_name", 0, |out| c.gt_campaign_name(out))
}
pub(crate) fn campaign_description<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    text("campaign_description", 0, |out| c.gt_campaign_form_description(out))
}
pub(crate) fn intro_text<C: Cpp + ?Sized>(c: &mut C, page: IntroPage) -> Vec<u8> {
    let (name, read): (&str, fn(&mut C, EeScreensShimOut)) = match page {
        IntroPage::Briefing => ("intro_briefing", C::gt_intro_briefing),
        IntroPage::Hints => ("intro_hints", C::gt_intro_hints),
        IntroPage::History => ("intro_history", C::gt_intro_history),
    };
    text(name, 0, |out| read(c, out))
}
/// A player's name, empty for a missing player.
pub(crate) fn player_name<C: Cpp + ?Sized>(c: &mut C, player: u32, world: &World) -> Vec<u8> {
    text("player_name", player, |out| {
        let player = c.gt_player(player, world);
        if player != 0 {
            c.gt_player_name_of(player, out, world);
        }
    })
}
pub(crate) fn current_player_name<C: Cpp + ?Sized>(c: &mut C, world: &World) -> Vec<u8> {
    text("current_player_name", 0, |out| {
        let player = c.current_player(world);
        if player != 0 {
            c.gt_player_name_of(player, out, world);
        }
    })
}
/// A player's civilization, empty for a missing player.
pub(crate) fn civilization_name<C: Cpp + ?Sized>(c: &mut C, player: u32, world: &World) -> Vec<u8> {
    text("civilization_name", player, |out| {
        let player = c.gt_player(player, world);
        if player != 0 {
            c.gt_player_civilization(player, out, world);
        }
    })
}
/// The map type of a source of lobby options (`EE_SCREENS_LE_SOURCE_*`).
pub(crate) fn map_type<C: Cpp + ?Sized>(c: &mut C, source: u32, world: &World) -> Vec<u8> {
    let options = crate::lobby::lobby_calls::options_of(c, source, world);
    text("map_type", source, |out| c.gt_map_type(options, out))
}

#[cfg(test)]
#[path = "game_view_golden.rs"]
mod golden;
#[cfg(test)]
#[path = "game_view_tests.rs"]
mod tests;
