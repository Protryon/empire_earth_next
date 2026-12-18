//! The screens' game calls (`ee_screenscpp_call`'s cases, `UI Events/EEScreens.cpp`) in Rust (UI lane round 7):
//! each case that was more than one C++ statement is here, over the one-statement shims of [`Cpp`]
//! (`game_cpp.rs`). The dispatchers' adapter (`menus_ffi.rs` `Form::op`) asks [`call`] before the C++ host, below
//! the hosts' traits: the screens' replay goldens are unchanged. An op that is not here goes on to the C++ host.
//!
//! Pointers are the C++ objects' addresses (`usize`): the form, a background, an event, a file spec, a server.

// (the casts of the C `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use crate::lobby::lobby_form::*;
use crate::menu::main_game_options::*;
use crate::menu::menus::*;
use crate::menu::save_load::*;
use crate::menu::scenario_screens::*;
use crate::menu::settings_form::*;
use crate::ui_host::game_cpp::{
    Cpp, EeScreensShimFileOut as OutFile, EeScreensShimI32Out as OutI32, EeScreensShimOut as Out,
    EeScreensShimText as Text, EeScreensShimULongOut as OutUL,
};
use ee_base::fs::FileHandle;

pub(crate) fn boot_refuse<C: Cpp + ?Sized>(c: &mut C, player: &LobbyPlayer) {
    let a = player.r.kind;
    // the boot answered yes: WON's counts, the slot's client refused (the copy, reset)
    let server = c.server_dynamic();
    c.lobby_info_reset();
    if c.lobby_net() != 0 {
        c.lobby_info_load();
    }
    if a != 0 {
        let humans = c.lobby_info_humans();
        c.lobby_info_set_humans(humans.wrapping_sub(1));
    }
    if a == 4 {
        let players = c.lobby_info_players();
        c.lobby_info_set_players(players.wrapping_sub(1));
    }
    if server != 0 {
        c.server_refuse_boot(server, player);
    }
    if c.lobby_net() != 0 {
        c.lobby_info_store();
    }
}

/// The host can reenter while the recursive lock is held. Each acquisition owns its own release.
pub(crate) struct LobbyOptionsGuard<'a, H: ?Sized> {
    pub(crate) host: &'a mut H,
    pub(crate) world: &'a mut ee_sim::World,
    release: Option<fn(&mut H, &mut ee_sim::World)>,
}

impl<'a, H: ?Sized> LobbyOptionsGuard<'a, H> {
    pub(crate) fn acquire(
        host: &'a mut H,
        acquire: fn(&mut H, &mut ee_sim::World),
        release: fn(&mut H, &mut ee_sim::World),
        world: &'a mut ee_sim::World,
    ) -> Self {
        acquire(host, world);
        Self { host, world, release: Some(release) }
    }

    /// Only the random-map protocol splits acquisition and release between separate host calls.
    pub(crate) fn hand_off(mut self) {
        self.release = None;
    }
}

impl<H: ?Sized> Drop for LobbyOptionsGuard<'_, H> {
    fn drop(&mut self) {
        if let Some(release) = self.release {
            release(self.host, self.world);
        }
    }
}

pub(crate) fn with_lobby_options<H: ?Sized, R>(
    host: &mut H,
    acquire: fn(&mut H, &mut ee_sim::World),
    release: fn(&mut H, &mut ee_sim::World),
    run: impl FnOnce(&mut H, &mut ee_sim::World) -> R,
    world: &mut ee_sim::World,
) -> R {
    let guard = LobbyOptionsGuard::acquire(host, acquire, release, world);
    run(guard.host, guard.world)
}

/// `gResource->GetString(id, s)` (the language strings; "" for a missing id).
pub(crate) fn string(id: u32) -> Vec<u8> {
    crate::hud::hud_direct::resource_string(id as i64).unwrap_or(b"").to_vec()
}

/// `UString::Find(dir) != GetLength()` on the two lowered strings: whether `file` names the folder `dir`
/// (lower case already) anywhere.
pub(crate) fn names_folder(file: &[u8], dir: &[u8]) -> bool {
    let lower = file.to_ascii_lowercase();
    dir.is_empty() || lower.windows(dir.len()).any(|w| w == dir)
}

/// `file` below `folder` unless it already names it (the intro's sound and map).
fn in_folder(file: Vec<u8>, folder: &[u8]) -> Vec<u8> {
    if names_folder(&file, &folder.to_ascii_lowercase()) {
        file
    } else {
        [folder, &file].concat()
    }
}

/// A file spec's file name (a new spec filled by `fill`, then deleted).
fn spec_file<C: Cpp + ?Sized>(c: &mut C, fill: impl FnOnce(&mut C, FileHandle)) -> Vec<u8> {
    let spec = c.spec_new();
    fill(c, spec);
    let mut file = Vec::new();
    c.spec_file(spec, Out::of(&mut file));
    c.spec_delete(spec);
    file
}

/// The campaign's background image (a file of Scenarios, below the scenario prefix) given to `show` when the data
/// path has it (`EE_SCREENS_GAME_CS_MAP_BACKDROP`: the model owns it); the
/// found spec deleted after.
pub(crate) fn campaign_backdrop<C: Cpp + ?Sized>(c: &mut C, show: impl FnOnce(&mut C, &[u8])) {
    let mut name = Vec::new();
    c.campaign_background_image(Out::of(&mut name));
    let mut prefix = Vec::new();
    c.scenario_prefix(Out::of(&mut prefix));
    let file = [&b"Scenarios\\"[..], &prefix, &name].concat();
    let mut spec = FileHandle::NULL;
    if c.data_find_file(Text::of(&file), OutFile::of(&mut spec)).is_ok() {
        show(c, &file);
        if !spec.is_null() {
            c.spec_delete(spec);
        }
    }
}

/// The scenario intro's map picture's file (`GetMap`'s, below Scenarios unless it names the folder):
/// `EE_SCREENS_GAME_SI_MAP_BACKDROP`'s backdrop, the scenario model owns it.
pub(crate) fn intro_map_file<C: Cpp + ?Sized>(c: &mut C) -> Vec<u8> {
    let file = spec_file(c, |c, spec| {
        c.intro_get_map(spec);
    });
    in_folder(file, b"Scenarios\\")
}

pub(crate) fn new_civilization<C: Cpp + ?Sized>(c: &mut C) {
    c.civ_clear_upgrades();
    c.civ_reset_points();
    let points = c.civ_builder_points();
    c.civ_set_points_and_max(points);
    c.open_civ_builder();
}

pub(crate) fn begin_random_map<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    let guard = LobbyOptionsGuard::acquire(
        c,
        |c, sim_world| Cpp::lobby_options_write_lock(c, sim_world),
        |c, sim_world| Cpp::lobby_options_write_unlock(c, sim_world),
        sim_world,
    );
    guard.host.options_from_last_game(guard.world);
    guard.hand_off(); // random_map now owns the release via lobby_fill or LOBBY_END
}

/// The case of `op` (its C++ arguments a..d), `None` for an op that is not here.
pub(crate) fn call<C: Cpp + ?Sized>(
    c: &mut C,
    form: usize,
    op: u32,
    a: u32,
    b: u32,
    cc: u32,
    d: u32,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> Option<u32> {
    Some(match op {
        // the lobby's (lobby_calls.rs)
        EE_SCREENS_GAME_LE_APPLY_SAVED => {
            crate::lobby::lobby_calls::apply_saved(c, sim_world);
            0
        }
        EE_SCREENS_GAME_VIEW => {
            // the game view rectangle the settings reset (left, top, right, bottom)
            c.set_game_view(0.0, 35.0, 1600.0, 1085.0);
            0
        }
        EE_SCREENS_GAME_TEST_SOUND => {
            let sound = c.sound_object(a);
            if sound != 0 {
                c.sound_load_media(sound);
                c.sound_play(sound);
            }
            0
        }
        EE_SCREENS_GAME_WINDOW_MODE => {
            // the settings' window mode on the game window (the caller resizes the game)
            let game_window = c.game_window();
            let window = if game_window != 0 { c.game_window_os(game_window) } else { 0 };
            if window == 0 {
                return Some(0);
            }
            if c.settings_window_mode() == 0 {
                c.window_set_fixed_size(window, 0);
                c.window_set_fullscreen(window, 1);
            } else {
                let (mut width, mut height) = (0i32, 0i32);
                c.window_set_fullscreen(window, 0);
                c.window_set_fixed_size(window, 0);
                if c.display_logical_size(OutI32::of(&mut width), OutI32::of(&mut height)) != 0 && width > 0 {
                    c.window_set_size(window, [width * 4 / 5, height * 4 / 5]);
                }
                c.window_set_fixed_size(window, 1);
            }
            0
        }
        EE_SCREENS_GAME_CIV_BUILDER => {
            new_civilization(c);
            0
        }
        EE_SCREENS_GAME_LOBBY_BEGIN => {
            begin_random_map(c, sim_world);
            0
        }
        EE_SCREENS_OP_POST_EVENT => {
            let event = c.screen_event_new(a);
            c.post_event(event);
            c.event_dereference(event);
            0
        }
        EE_SCREENS_GAME_PAUSE_SERVER => {
            // (the save screen's original did not check the cast: a client crashed there)
            let server = c.server_dynamic();
            if server != 0 && !c.server_paused(server) {
                c.server_pause(server);
                c.post_pause_information(true);
            }
            0
        }
        EE_SCREENS_GAME_SI_SET_FLAG => {
            use crate::ui_host::game_cpp::IntroFlag;
            let flag = match a {
                1 => IntroFlag::InGame,
                2 => IntroFlag::LoadingFromGame,
                4 => IntroFlag::Campaign,
                8 => IntroFlag::ScrollToEnd,
                _ => return Some(0),
            };
            c.intro_set_flag(flag, b != 0);
            0
        }
        EE_SCREENS_GAME_SI_PLAY_SOUND => {
            // the briefing sound once (below Sounds\ unless its file names the folder)
            let file = spec_file(c, |c, spec| {
                c.intro_get_sound(spec);
            });
            let file = in_folder(file, b"Sounds\\");
            c.sound_set_latency(500);
            let (mut sample, mut id): (u32, u32) = (0, a as u32);
            c.load_sound(Text::of(&file), OutUL::of(&mut sample), OutUL::of(&mut id));
            c.sound_register_one_shot(sample as u32, id as u32);
            id as u32
        }
        EE_SCREENS_GAME_SI_START_GAME => {
            // a single player game of the scenario (a: the campaign's), a new local server, start loading
            with_lobby_options(
                c,
                |c, sim_world| Cpp::options_write_lock(c, sim_world),
                |c, sim_world| Cpp::options_write_unlock(c, sim_world),
                |c, sim_world| {
                    c.options_set_defaults(sim_world);
                    if a != 0 {
                        c.options_set_load_type(4, sim_world);
                        c.options_campaign_difficulty(sim_world);
                        c.options_campaign_name(sim_world);
                        c.options_campaign_checksum(sim_world);
                        c.options_campaign_scenario(sim_world);
                        c.options_campaign_first_map(sim_world);
                    } else {
                        c.options_set_load_type(1, sim_world);
                        c.load_scenario_name_from_intro();
                    }
                    c.options_map_type_from_intro(sim_world);
                    c.options_set_multiplayer(false, sim_world);
                },
                sim_world,
            );
            new_local_server(c, world_cell);
            c.server_stop_ping();
            c.server_set_load_state(true);
            c.set_local_player_out(false);
            c.send_scenario_start_loading();
            0
        }
        EE_SCREENS_GAME_CS_SET_DIFFICULTY => {
            c.campaign_set_difficulty(a as i32);
            c.set_difficulty_level(a as i32);
            c.set_difficulty_level2(a as i32);
            with_lobby_options(
                c,
                |c, sim_world| Cpp::options_write_lock(c, sim_world),
                |c, sim_world| Cpp::options_write_unlock(c, sim_world),
                |c, sim_world| {
                    c.options_set_difficulty(a as i32, sim_world);
                },
                sim_world,
            );
            0
        }
        EE_SCREENS_GAME_LE_LOCK => {
            match a {
                EE_SCREENS_LE_READ_LOCK => c.options_read_lock(sim_world),
                EE_SCREENS_LE_READ_UNLOCK => c.options_read_unlock(sim_world),
                EE_SCREENS_LE_WRITE_LOCK => c.options_write_lock(sim_world),
                _ => c.options_write_unlock(sim_world),
            }
            0
        }
        EE_SCREENS_GAME_LE_DIFFICULTY_LEVELS => {
            c.set_difficulty_level(a as i32);
            c.set_difficulty_level2(a as i32);
            0
        }
        EE_SCREENS_GAME_LE_REMOVE_HOST => {
            let action = c.remove_player_new(0xfe);
            c.post_action(action, sim_world);
            c.action_dereference(action, sim_world);
            0
        }
        EE_SCREENS_GAME_LE_LOBBY_REJOIN => {
            // the lobby's Cancel: back to WON's room (the form closes unless that failed)
            let mut close = true;
            if c.lobby_net() != 0 {
                c.lobby_clear_game_list();
                close = c.lobby_rejoin_room(true);
            }
            close as u32
        }
        EE_SCREENS_GAME_LE_START_SERVER => {
            // Start: the server closed to new players (WON's game told the humans and players), its transfers reset
            c.lobby_info_reset();
            c.lobby_start_time_now();
            c.server_allow_new_players(false);
            c.server_set_game_state(2);
            c.server_set_load_responses(false);
            if c.lobby_net() != 0 {
                c.lobby_info_load();
                let flags = c.lobby_info_flags();
                c.lobby_info_set_flags(flags & !1);
                c.lobby_info_set_players(b as u8);
                c.lobby_info_set_humans(a as u8);
                c.lobby_info_store();
            }
            c.server_stop_ping();
            c.server_reset_xfer();
            c.server_set_load_state(true);
            c.server_allow_new_players(false);
            0
        }
        EE_SCREENS_GAME_LE_FULL_PLAYER => {
            if a < 16 {
                c.send_full_player(a, sim_world);
            }
            0
        }
        EE_SCREENS_GAME_LE_FIND_GENERATOR => {
            let mut line: u32 = 0;
            let options = crate::lobby::lobby_calls::options_of(c, a, sim_world);
            let found = c.find_generator(options, OutUL::of(&mut line)) == 0;
            (line as u32 & 0x7fff_ffff) | if found { 0 } else { 0x8000_0000 }
        }
        EE_SCREENS_GAME_LE_XFER => {
            // a joined human's transfer of the loaded file: the old one aborted, the new one's id
            if !c.lobby_has_file() {
                return Some(0);
            }
            c.server_abort_xfer(b);
            let mut id: u32 = 0;
            c.server_xfer_lobby_file(a as u8, OutUL::of(&mut id));
            id as u32
        }
        EE_SCREENS_GAME_GO_TO_EDITOR => {
            // back to the scenario editor from its single player test game: the simulation stopped, the editor
            // posted
            c.physics_post(0x402, world_cell);
            c.post_enter_scenario_editor();
            c.post_pause_information(true);
            0
        }
        EE_SCREENS_GAME_GO_USER_PAUSE => {
            // Both the options menu and the HUD transfer a separate reference to the queue.
            let action = c.user_pause_new();
            c.post_action(action, sim_world);
            c.action_dereference(action, sim_world);
            0
        }
        EE_SCREENS_GAME_GO_TO_SCENARIO_LOAD => {
            // Play Scenario: the scenario load form swapped in for the menu (keeping its music), the game paused, the
            // main game form remembered
            const SCENARIO_LOAD: u32 = 20; // kFormScenarioLoad
            let mut music = Vec::new();
            c.form_music(SCENARIO_LOAD, Out::of(&mut music));
            c.form_set_music(SCENARIO_LOAD, Text::of(b""));
            c.manager_pop(sim_world);
            c.manager_swap(SCENARIO_LOAD, sim_world);
            c.form_set_music(SCENARIO_LOAD, Text::of(&music));
            let server = c.server_dynamic();
            c.server_pause(server);
            c.post_pause_information(true);
            c.intro_set_flag(crate::ui_host::game_cpp::IntroFlag::InGame, false);
            c.intro_set_flag(crate::ui_host::game_cpp::IntroFlag::LoadingFromGame, true);
            c.save_main_game_form();
            0
        }
        _ => return crate::ui_host::game_calls_more::call(c, form, op, a, b, cc, d, sim_world, world_cell),
    })
}

/// `gCommunications` replaced by a new local server (the old one deleted), its threads started, no load
/// responses (the scenario start's and the random map's).
pub(crate) fn new_local_server<C: Cpp + ?Sized>(c: &mut C, world_cell: &'static crate::sim_world::WorldCell) {
    c.delete_communications();
    c.new_local_server(world_cell);
    c.server_start_threads();
    c.server_set_load_responses(false);
}

#[cfg(test)]
#[path = "game_calls_tests.rs"]
mod tests;
