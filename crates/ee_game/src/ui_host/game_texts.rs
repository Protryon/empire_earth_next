//! What the screens ask of the game's files and names in more than one step, over the one-statement calls of [`Cpp`]
//! (`game_cpp.rs`), as `game_calls.rs` does for the other calls.

use crate::gamecpp::persist_parts::Header;
use crate::hud::main_game::QuickSave;
use crate::lobby::lobby_calls::{lobby_load, options_of, LobbyLoad};
use crate::ui_host::game_calls::{new_local_server, with_lobby_options};
use crate::ui_host::game_cpp::{Cpp, EeScreensShimLongOut as OutL, EeScreensShimOut as Out, EeScreensShimText as Text};

/// A put's texts joined by 0 bytes (`Parts`: at least three, the missing ones empty).
fn parts(text: &[u8]) -> Vec<&[u8]> {
    let mut p: Vec<&[u8]> = text.split(|b| *b == 0).collect();
    while p.len() < 3 {
        p.push(b"");
    }
    p
}

/// A shim's out text.
fn out_text(f: impl FnOnce(Out)) -> Vec<u8> {
    let mut t = Vec::new();
    f(Out::of(&mut t));
    t
}

/// A display device's name, empty past the list.
pub(crate) fn display_rasterizer_name<C: Cpp + ?Sized>(c: &mut C, index: u32) -> Vec<u8> {
    if index < c.display_rasterizer_count() {
        out_text(|o| c.display_rasterizer_name(index, o))
    } else {
        Vec::new()
    }
}

/// The name of a display device's screen, empty past the lists.
pub(crate) fn display_screen_name<C: Cpp + ?Sized>(c: &mut C, rasterizer: u32, screen: u32) -> Vec<u8> {
    if rasterizer < c.display_rasterizer_count() && screen < c.display_screen_count(rasterizer) {
        out_text(|o| c.display_screen_name(rasterizer, screen, o))
    } else {
        Vec::new()
    }
}

/// A rasterizer's name, empty past the list.
pub(crate) fn rasterizer_name<C: Cpp + ?Sized>(c: &mut C, index: u32) -> Vec<u8> {
    if index < c.rasterizer_count() {
        out_text(|o| c.rasterizer_name(index, o))
    } else {
        Vec::new()
    }
}

/// The name shown for the map type of the lobby options `source` names.
pub(crate) fn map_display<C: Cpp + ?Sized>(c: &mut C, source: u32, sim_world: &ee_sim::World) -> Vec<u8> {
    let options = options_of(c, source, sim_world);
    out_text(|o| c.le_map_display(options, o))
}

/// Loads the last quick save, or the auto save; `not_found` is shown when its file is missing.
pub(crate) fn quick_load<C: Cpp + ?Sized>(c: &mut C, save: QuickSave, not_found: &[u8]) {
    let name = match save {
        QuickSave::Last => out_text(|o| c.last_quick_save(o)),
        QuickSave::Auto => out_text(|o| c.last_auto_save(o)),
    };
    match c.open_save_game_file(Text::of(&name), Text::of(b"Saved Games\\")) {
        Ok(mut file) => {
            file.set_name(&name);
            c.post_load_saved_game(file);
        }
        Err(_) => c.display_message(Text::of(not_found), true),
    }
}

/// The random map's local server, the old communications deleted first, and `human`'s connection request.
pub(crate) fn start_local_server<C: Cpp + ?Sized>(
    c: &mut C,
    human: &[u8],
    world_cell: &'static crate::sim_world::WorldCell,
) {
    new_local_server(c, world_cell);
    c.send_connection_request(Text::of(human));
}

/// The lobby's chosen file (its name, a 0 byte, its directory) opened: the header kept for the transfers, the options
/// and the slots read from it.
pub(crate) fn open_lobby_header<C: Cpp + ?Sized>(
    c: &mut C,
    load_type: u32,
    file: &[u8],
    sim_world: &mut ee_sim::World,
) -> u32 {
    let p = parts(file);
    lobby_load(c, p[0], p[1], LobbyLoad::Lobby(load_type), sim_world)
}

/// The start's check of the chosen file (its name, a 0 byte, its directory) with a header of its own.
pub(crate) fn check_load<C: Cpp + ?Sized>(c: &mut C, file: &[u8], sim_world: &mut ee_sim::World) -> u32 {
    let p = parts(file);
    lobby_load(c, p[0], p[1], LobbyLoad::Start, sim_world)
}

/// The cheat `line` spells, if it does, sent.
pub(crate) fn send_cheat<C: Cpp + ?Sized>(
    c: &mut C,
    line: &[u8],
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) {
    let (mut code, mut parameter): (i32, i32) = (0, 0);
    c.parse_cheat(Text::of(line), OutL::of(&mut code), OutL::of(&mut parameter), sim_world, world_cell);
    if let Some(code) = std::num::NonZeroI32::new(code) {
        c.send_cheat(code, parameter);
    }
}

/// The campaign `name` loaded from the data path; the reason why not is the campaign error's.
pub(crate) fn load_campaign<C: Cpp + ?Sized>(c: &mut C, name: &[u8], sim_world: &mut ee_sim::World) -> bool {
    let extension = out_text(|o| c.campaign_extension(o));
    let file = [&b"Campaigns\\"[..], name, &extension].concat();
    c.campaign_error_reset();
    c.campaign_load(Text::of(&file), sim_world)
}

/// The campaign's file on the data path, a valid one's archive added to it: whether it was added.
pub(crate) fn add_campaign_archive<C: Cpp + ?Sized>(
    c: &mut C,
    valid: bool,
    name: &[u8],
    sim_world: &mut ee_sim::World,
) -> bool {
    let Ok(file) = c.data_find_file(Text::of(name)) else { return false };
    if valid {
        c.data_add_archive(&file, sim_world);
        c.set_data_paths();
    }
    valid
}

/// Takes a found scenario's header and its file's name.
type KeepScenario<C> = fn(&mut C, &Header, &[u8], &mut ee_sim::World);

/// The current campaign's scenario `name` found and its header loaded; `keep` takes the loaded header and the file's
/// name. Whether the header loaded.
fn campaign_scenario<C: Cpp + ?Sized>(
    c: &mut C,
    name: &[u8],
    keep: Option<KeepScenario<C>>,
    sim_world: &mut ee_sim::World,
) -> bool {
    let header = c.header_new(sim_world);
    let prefix = out_text(|o| c.scenario_prefix(o));
    let extension = out_text(|o| c.scenario_extension(o));
    let name = [&b"Scenarios\\"[..], &prefix, name, &extension].concat();
    let Ok(mut file) = c.data_find_file(Text::of(&name)) else { return false };
    let loaded = c.header_load(&header, &mut file, sim_world) == 0;
    if let (Some(keep), true) = (keep, loaded) {
        keep(c, &header, file.name(), sim_world);
    }
    loaded
}

/// Whether the current campaign has the scenario `name` and its header loads.
pub(crate) fn campaign_scenario_loads<C: Cpp + ?Sized>(c: &mut C, name: &[u8], sim_world: &mut ee_sim::World) -> bool {
    campaign_scenario(c, name, None, sim_world)
}

/// The current campaign's scenario `name` for the intro form: its media strings (the campaign's prefix on the sound
/// and map) and its file's name into the form's manager. False when it is not found or its header does not load.
pub(crate) fn prepare_campaign_intro<C: Cpp + ?Sized>(c: &mut C, name: &[u8], sim_world: &mut ee_sim::World) -> bool {
    let keep = |c: &mut C, header: &Header, file: &[u8], sim_world: &mut ee_sim::World| {
        c.campaign_update_checksum(sim_world);
        c.intro_media_from_header(header);
        c.intro_prefix_media();
        c.intro_set_scenario(Text::of(file));
        c.intro_set_flag(crate::ui_host::game_cpp::IntroFlag::Campaign, true);
    };
    campaign_scenario(c, name, Some(keep), sim_world)
}

/// A saved game's or a scenario's load posted: whether the file was found.
pub(crate) fn post_load<C: Cpp + ?Sized>(c: &mut C, name: &[u8], directory: &[u8]) -> bool {
    let Ok(file) = c.open_save_game_file(Text::of(name), Text::of(directory)) else { return false };
    c.post_load_saved_game(file);
    true
}

/// A scenario's header into the scenario intro's form manager, the scenario the last loaded one: false when it is not
/// found or not a scenario.
pub(crate) fn load_intro<C: Cpp + ?Sized>(
    c: &mut C,
    name: &[u8],
    directory: &[u8],
    sim_world: &mut ee_sim::World,
) -> bool {
    let header = c.header_new(sim_world);
    let Ok(mut file) = c.open_save_game_file(Text::of(name), Text::of(directory)) else { return false };
    c.header_set_versions(&header);
    if c.header_load(&header, &mut file, sim_world) != 0 {
        return false;
    }
    c.intro_media_from_header(&header);
    c.intro_set_scenario(Text::of(file.name()));
    c.intro_set_flag(crate::ui_host::game_cpp::IntroFlag::Campaign, false);
    c.load_scenario_name_from_file(Text::of(file.name()));
    true
}

/// The single player load: the saved game validated, the lobby options and a new local server set up for it, its
/// loading started; an invalid file shows the reason. Whether its loading started.
pub(crate) fn load_saved_game<C: Cpp + ?Sized>(
    c: &mut C,
    name: &[u8],
    directory: &[u8],
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> bool {
    let Ok(mut file) = c.open_save_game_file(Text::of(name), Text::of(directory)) else { return false };
    if c.data_file_open(&mut file).is_err() {
        return false;
    }
    c.shim_message_reset();
    if !c.validate_save_game(&mut file, sim_world) {
        c.display_shim_message();
        return false;
    }
    with_lobby_options(
        c,
        |c, sim_world| Cpp::lobby_options_write_lock(c, sim_world),
        |c, sim_world| Cpp::lobby_options_write_unlock(c, sim_world),
        |c, sim_world| {
            c.lobby_options_set_defaults(sim_world);
            c.lobby_options_set_load_type(2, sim_world);
            c.lobby_options_set_map_type(Text::of(file.name()), sim_world);
        },
        sim_world,
    );
    c.load_saved_game_name_from_file(Text::of(file.name()));
    drop(file);
    c.game_state_single();
    new_local_server(c, world_cell);
    c.set_game_state_load_type(2);
    c.server_stop_ping();
    c.server_set_load_state(true);
    c.send_scenario_start_loading();
    true
}

#[cfg(test)]
#[path = "game_texts_tests.rs"]
mod tests;
