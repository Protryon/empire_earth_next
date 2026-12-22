//! Direct screen operations shared by live controllers and recorded host tests.
use crate::lobby::lobby_form::{
    LobbyPlayer, EE_SCREENS_LE_READ_LOCK, EE_SCREENS_LE_READ_UNLOCK, EE_SCREENS_LE_WRITE_LOCK,
};
use crate::ui_host::game_cpp::{
    Cpp, EeScreensShimFileOut as OutFile, EeScreensShimI32Out as OutI32, EeScreensShimOut as Out,
    EeScreensShimText as Text, EeScreensShimULongOut as OutUL, IntroFlag, PlayerInformation,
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

/// `gCommunications` replaced by a new local server (the old one deleted), its threads started, no load
/// responses (the scenario start's and the random map's).
pub(crate) fn new_local_server<C: Cpp + ?Sized>(c: &mut C, world_cell: &'static crate::sim_world::WorldCell) {
    c.delete_communications();
    c.new_local_server(world_cell);
    c.server_start_threads();
    c.server_set_load_responses(false);
}

/// A newly selected unit replaces camera following after the minimap refresh.
pub(crate) fn center<C: Cpp + ?Sized>(
    c: &mut C,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    [x, y, z]: [f32; 3],
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) {
    c.camera_set_changed(sim_world);
    c.camera_set_location(x, y, z, false, true, sim_world, world_cell);
    c.mini_map_refresh(sim_world);
    camera.set_following(false);
}

pub(crate) fn le_apply_saved<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    crate::lobby::lobby_calls::apply_saved(c, sim_world);
}

pub(crate) fn reset_game_view<C: Cpp + ?Sized>(c: &mut C) {
    // the game view rectangle the settings reset (left, top, right, bottom)
    c.set_game_view(0.0, 35.0, 1600.0, 1085.0);
}

pub(crate) fn test_sound<C: Cpp + ?Sized>(c: &mut C, sound: u32) {
    let sound = c.sound_object(sound);
    if !sound.is_null() {
        c.sound_load_media(sound);
        c.sound_play(sound);
    }
}

pub(crate) fn window_mode<C: Cpp + ?Sized>(c: &mut C) {
    // the settings' window mode on the game window (the caller resizes the game)
    let game_window = c.game_window();
    let window = if game_window != 0 { c.game_window_os(game_window) } else { 0 };
    if window == 0 {
        return;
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
}

pub(crate) fn post_event<C: Cpp + ?Sized>(c: &mut C, event: u32) {
    if let Some(event) = c.screen_event_new(event) {
        c.post_event(event);
        c.event_dereference(event);
    }
}

pub(crate) fn pause_server<C: Cpp + ?Sized>(c: &mut C) {
    // (the save screen's original did not check the cast: a client crashed there)
    let server = c.server_dynamic();
    if server != 0 && !c.server_paused(server) {
        c.server_pause(server);
        c.post_pause_information(true);
    }
}

pub(crate) fn si_set_flag<C: Cpp + ?Sized>(c: &mut C, flag: IntroFlag, enabled: bool) {
    c.intro_set_flag(flag, enabled);
}

pub(crate) fn si_play_sound<C: Cpp + ?Sized>(c: &mut C, sound: u32) -> u32 {
    // the briefing sound once (below Sounds\ unless its file names the folder)
    let file = spec_file(c, |c, spec| {
        c.intro_get_sound(spec);
    });
    let file = in_folder(file, b"Sounds\\");
    c.sound_set_latency(500);
    let (mut sample, mut id): (u32, u32) = (0, sound);
    c.load_sound(Text::of(&file), OutUL::of(&mut sample), OutUL::of(&mut id));
    c.sound_register_one_shot(sample, id);
    id
}

pub(crate) fn si_start_game<C: Cpp + ?Sized>(
    c: &mut C,
    campaign: bool,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) {
    // Prepare the scenario options before starting the local server.
    with_lobby_options(
        c,
        |c, sim_world| Cpp::options_write_lock(c, sim_world),
        |c, sim_world| Cpp::options_write_unlock(c, sim_world),
        |c, sim_world| {
            c.options_set_defaults(sim_world);
            if campaign {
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
    c.set_local_player_out(false, sim_world);
    c.send_scenario_start_loading();
}

pub(crate) fn cs_set_difficulty<C: Cpp + ?Sized>(c: &mut C, difficulty: i32, sim_world: &mut ee_sim::World) {
    c.campaign_set_difficulty(difficulty);
    c.set_difficulty_level(difficulty);
    c.set_difficulty_level2(difficulty);
    with_lobby_options(
        c,
        |c, sim_world| Cpp::options_write_lock(c, sim_world),
        |c, sim_world| Cpp::options_write_unlock(c, sim_world),
        |c, sim_world| {
            c.options_set_difficulty(difficulty, sim_world);
        },
        sim_world,
    );
}

pub(crate) fn le_lock<C: Cpp + ?Sized>(c: &mut C, lock: u32, sim_world: &mut ee_sim::World) {
    match lock {
        EE_SCREENS_LE_READ_LOCK => c.options_read_lock(sim_world),
        EE_SCREENS_LE_READ_UNLOCK => c.options_read_unlock(sim_world),
        EE_SCREENS_LE_WRITE_LOCK => c.options_write_lock(sim_world),
        _ => c.options_write_unlock(sim_world),
    }
}

pub(crate) fn le_difficulty_levels<C: Cpp + ?Sized>(c: &mut C, level: i32) {
    c.set_difficulty_level(level);
    c.set_difficulty_level2(level);
}

pub(crate) fn le_remove_host<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    let action = c.remove_player_new(0xfe);
    c.post_action(action, sim_world);
    c.action_dereference(action, sim_world);
}

pub(crate) fn le_lobby_rejoin<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    // the lobby's Cancel: back to WON's room (the form closes unless that failed)
    let mut close = true;
    if c.lobby_net() != 0 {
        c.lobby_clear_game_list();
        close = c.lobby_rejoin_room(true);
    }
    close as u32
}

pub(crate) fn le_start_server<C: Cpp + ?Sized>(c: &mut C, humans: u8, players: u8) {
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
        c.lobby_info_set_players(players);
        c.lobby_info_set_humans(humans);
        c.lobby_info_store();
    }
    c.server_stop_ping();
    c.server_reset_xfer();
    c.server_set_load_state(true);
    c.server_allow_new_players(false);
}

pub(crate) fn le_full_player<C: Cpp + ?Sized>(c: &mut C, slot: u32, sim_world: &mut ee_sim::World) {
    if slot < 16 {
        c.send_full_player(slot, sim_world);
    }
}

pub(crate) fn le_find_generator<C: Cpp + ?Sized>(c: &mut C, index: u32, sim_world: &mut ee_sim::World) -> u32 {
    let mut line: u32 = 0;
    let options = crate::lobby::lobby_calls::options_of(c, index, sim_world);
    let found = c.find_generator(options, OutUL::of(&mut line)) == 0;
    (line & 0x7fff_ffff) | if found { 0 } else { 0x8000_0000 }
}

pub(crate) fn le_xfer<C: Cpp + ?Sized>(c: &mut C, slot: u8, previous: u32) -> u32 {
    // Cancel the previous transfer before assigning a new transfer ID to this slot.
    if !c.lobby_has_file() {
        return 0;
    }
    c.server_abort_xfer(previous);
    let mut id: u32 = 0;
    c.server_xfer_lobby_file(slot, OutUL::of(&mut id));
    id
}

pub(crate) fn go_to_editor<C: Cpp + ?Sized>(c: &mut C, world_cell: &crate::sim_world::WorldCell) {
    // back to the scenario editor from its single player test game: the simulation stopped, the editor
    // posted
    c.physics_post(0x402, world_cell);
    c.post_enter_scenario_editor();
    c.post_pause_information(true);
}

pub(crate) fn go_user_pause<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    // Both the options menu and the HUD transfer a separate reference to the queue.
    let action = c.user_pause_new();
    c.post_action(action, sim_world);
    c.action_dereference(action, sim_world);
}

pub(crate) fn go_to_scenario_load<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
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
}

pub(crate) fn mg_clear_ghosts<C: Cpp + ?Sized>(c: &mut C, form: usize, sim_world: &mut ee_sim::World) {
    c.sc_mg_clear_ghosts(form, sim_world);
}

pub(crate) fn mg_dump_media<C: Cpp + ?Sized>(
    c: &mut C,
    replace: bool,
    leaks: bool,
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) -> u32 {
    // Replace or append the startup media log, optionally including leaks.
    let file = c.spec_new();
    c.spec_set_volume_startup(file);
    c.spec_set_directory_startup(file, Text::of(b""));
    c.spec_set_file(file, Text::of(b"Media Dump.txt"));
    if replace {
        let _ = c.spec_delete_file(file);
    }
    c.spec_create(file);
    // (the event's result: the open's status code)
    let r = c.spec_fopen_append(file);
    if r.is_ok() {
        c.add_chat_log(Text::of(b"Dumped Media Information."), 0);
        c.world_dump_media(file, leaks, sim_world, world_cell);
        c.spec_close(file);
    }
    c.spec_delete(file);
    r.map_or_else(|e| e.code() as u32, |()| 0)
}

pub(crate) fn mg_shift<C: Cpp + ?Sized>(c: &mut C, pressed: bool, sim_world: &mut ee_sim::World) {
    if pressed {
        c.send_enter_shift(sim_world);
    } else {
        c.send_exit_shift(sim_world);
    }
}

pub(crate) fn mg_to_editor<C: Cpp + ?Sized>(
    c: &mut C,
    form: usize,
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) -> u32 {
    // back from a test game to the scenario editor: the ghosts cleared, the player to the editor slot, the
    // simulation stopped, the editor switch and the pause posted
    c.protocol_clear();
    c.sc_mg_clear_ghosts(form, sim_world);
    c.protocol_load();
    c.world_move_player_to_editor(sim_world);
    c.physics_post(0x402, world_cell);
    let r = c.post_enter_scenario_editor();
    c.post_pause_information(true);
    r as u32
}

pub(crate) fn mg_quick_save<C: Cpp + ?Sized>(c: &mut C) {
    // the timestamped quick save (remembered in the settings) to every player
    let t = c.time_of_day();
    let extension = {
        let mut e = Vec::new();
        c.saved_game_extension(Out::of(&mut e));
        e
    };
    let ee_base::time::TimeOfDay { month, day, year, hour, minute, second } = t;
    let mut name = format!(
        "QuickSave {:4}.{:02}.{:02} - {:02}h.{:02}m.{:02}s",
        year,
        month.wrapping_add(1),
        day,
        hour,
        minute,
        second
    )
    .into_bytes();
    name.extend_from_slice(&extension);
    c.settings_set_last_quick_save(Text::of(&name));
    c.preferences_save();
    c.send_save_to_all(Text::of(&name));
}

pub(crate) fn mg_follow_lead<C: Cpp + ?Sized>(
    c: &mut C,
    follow: bool,
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) {
    let lead = c.current_lead_unit_id(sim_world);
    let unit = c.world_unit(lead, sim_world);
    c.camera_follow(unit, follow, sim_world, world_cell);
    if !follow {
        c.camera_set_changed(sim_world);
    }
}

pub(crate) fn mg_selected_command<C: Cpp + ?Sized>(c: &mut C, command: u32, sim_world: &mut ee_sim::World) -> u32 {
    let unit = c.main_group_selected_unit(sim_world);
    if unit == 0 || !c.unit_has_complex(unit, sim_world) || !c.unit_has_class(unit, sim_world) {
        return 0;
    }
    c.unit_class_command(unit, command, sim_world)
}

pub(crate) fn mg_set_formation<C: Cpp + ?Sized>(c: &mut C, formation_id: i32, sim_world: &mut ee_sim::World) {
    // the selected group's formation, posted; the formation menu closed
    let formation = ee_sim::formations::units::Formation::new(formation_id).expect("valid menu formation");
    c.send_change_formation(&formation);
    c.main_form_group_disable(8);
    c.main_form_background_visible(0x98, false);
    c.selected_group_take_formation(formation, sim_world);
}

pub(crate) fn pgs_rejoin<C: Cpp + ?Sized>(c: &mut C) {
    if c.lobby_net() != 0 {
        c.lobby_rejoin_room(false);
    }
}

pub(crate) fn pgs_campaign_setup<C: Cpp + ?Sized>(c: &mut C) {
    c.pgs_campaign_first_from_civ();
    c.pgs_campaign_description();
    let open = c.pgs_campaign_is_demo() || c.pgs_campaign_is_learning();
    c.pgs_campaign_set_all_open(open);
}

pub(crate) fn pgs_campaign_clear<C: Cpp + ?Sized>(c: &mut C) {
    c.pgs_campaign_set_name(Text::of(b""));
    c.pgs_campaign_set_first(Text::of(b""));
    c.pgs_campaign_set_description(Text::of(b""));
}

pub(crate) fn ss_lock<C: Cpp + ?Sized>(c: &mut C, acquire: bool, sim_world: &mut ee_sim::World) {
    if acquire {
        c.lobby_options_read_lock(sim_world);
    } else {
        c.lobby_options_read_unlock(sim_world);
    }
}

pub(crate) fn pdcs_request<C: Cpp + ?Sized>(
    c: &mut C,
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) {
    let request = c.civ_request_new(sim_world);
    if c.comms_multiplayer() {
        c.send_to_server(request);
    } else {
        c.civ_request_execute(request, sim_world, world_cell);
        c.message_dereference(request);
    }
}

pub(crate) fn le_random_map_options<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    if !c.lobby_copy_exists() {
        c.lobby_copy_new(sim_world);
    }
    c.lobby_copy_from_options(sim_world);
    c.lobby_copy_clear_load_type();
    c.options_from_lobby_copy(sim_world);
}

pub(crate) fn hk_shift<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    c.key_shift_value() as u32
}

pub(crate) fn ch_mouse_inside<C: Cpp + ?Sized>(c: &mut C, form: usize) -> u32 {
    c.sc_ch_mouse_inside(form) as u32
}

pub(crate) fn cl_unpause<C: Cpp + ?Sized>(c: &mut C) {
    c.sc_cl_unpause();
}

pub(crate) fn mg_clear_gate_ghosts<C: Cpp + ?Sized>(c: &mut C, form: usize, sim_world: &mut ee_sim::World) {
    c.sc_mg_clear_gate_ghosts(form, sim_world);
}

pub(crate) fn mg_set_ui_state<C: Cpp + ?Sized>(c: &mut C, form: usize, state: i32, sim_world: &mut ee_sim::World) {
    c.sc_mg_set_ui_state(form, state, sim_world);
}

pub(crate) fn mg_pointer<C: Cpp + ?Sized>(c: &mut C, pointer: i32) {
    c.sc_mg_pointer(pointer);
}

pub(crate) fn mg_show_dialog<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    c.sc_mg_show_dialog()
}

pub(crate) fn mg_entity_group<C: Cpp + ?Sized>(c: &mut C, form: usize, group: u32, sim_world: &mut ee_sim::World) {
    c.sc_mg_entity_group(form, group, sim_world);
}

pub(crate) fn mg_set_hidden_mode<C: Cpp + ?Sized>(c: &mut C, mode: u32) {
    c.sc_mg_set_hidden_mode(mode);
}

pub(crate) fn mg_mark_hidden_moved<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    // every unit of the world's list: a complex one that can hide marked moved
    let mut unit = c.sc_units_first(sim_world);
    while unit != 0 {
        let complex = c.sc_unit_complex(unit, sim_world);
        if complex != 0 && c.sc_complex_can_be_hidden(complex, sim_world) {
            c.sc_complex_mark_moved(complex, sim_world);
        }
        unit = c.sc_unit_next(unit, sim_world);
    }
}

pub(crate) fn mg_set_camera_mode<C: Cpp + ?Sized>(
    c: &mut C,
    mode: u32,
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) {
    c.sc_mg_set_camera_mode(mode, sim_world, world_cell);
}

pub(crate) fn mg_zoom_style<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    c.sc_mg_zoom_style(sim_world);
}

pub(crate) fn pgs_set_page<C: Cpp + ?Sized>(c: &mut C, page: i32) {
    c.sc_pgs_set_page(page);
}

pub(crate) fn pgs_protocol<C: Cpp + ?Sized>(c: &mut C) {
    c.sc_pgs_protocol();
}

pub(crate) fn pgs_sci_delete<C: Cpp + ?Sized>(c: &mut C) {
    let m = crate::menu::sci_calls::get(c);
    crate::menu::sci_calls::delete_objects(c, m);
}

pub(crate) fn pgs_save<C: Cpp + ?Sized>(c: &mut C) {
    c.sc_preferences_save();
}

pub(crate) fn le_player_info<C: Cpp + ?Sized>(c: &mut C, info: PlayerInformation) {
    c.sc_send_player_information(info);
}

pub(crate) fn le_send_option<C: Cpp + ?Sized>(c: &mut C, option: i32, value: i32) {
    c.sc_send_game_option(option, value);
}

pub(crate) fn le_start_loading<C: Cpp + ?Sized>(c: &mut C, humans: u8, seed: i32) {
    c.sc_send_start_loading(humans, seed);
}

pub(crate) fn resize_menu<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    c.rc_resize_menu(sim_world);
}

pub(crate) fn srand_time<C: Cpp + ?Sized>(c: &mut C) {
    c.rc_srand_time();
}

pub(crate) fn random<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    c.rc_rand()
}

pub(crate) fn ui_music_volume<C: Cpp + ?Sized>(c: &mut C, volume: f32) {
    c.rc_ui_music_volume(volume);
}

pub(crate) fn music_start<C: Cpp + ?Sized>(c: &mut C) {
    c.rc_music_start();
}

pub(crate) fn music_stop<C: Cpp + ?Sized>(c: &mut C) {
    c.rc_music_stop();
}

pub(crate) fn mouse_sensitivity<C: Cpp + ?Sized>(c: &mut C, sensitivity: f32) {
    c.rc_mouse_sensitivity(sensitivity);
}

pub(crate) fn left_handed<C: Cpp + ?Sized>(c: &mut C, enabled: bool) {
    c.rc_left_handed(enabled);
}

pub(crate) fn pause<C: Cpp + ?Sized>(c: &mut C) {
    c.world_pause(true);
}

pub(crate) fn mip_filter<C: Cpp + ?Sized>(c: &mut C, filter: u32) {
    c.rc_mip_filter(filter);
}

pub(crate) fn texture_resolution<C: Cpp + ?Sized>(c: &mut C, resolution: i32) {
    c.rc_texture_resolution(resolution);
}

pub(crate) fn ambient<C: Cpp + ?Sized>(c: &mut C, enabled: bool) {
    c.rc_ambient(enabled);
}

pub(crate) fn save_preferences<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    c.sc_preferences_save() as u32
}

pub(crate) fn screen_count<C: Cpp + ?Sized>(c: &mut C, rasterizer: u32) -> u32 {
    if rasterizer < c.rc_display_rasterizers() {
        c.rc_display_screens(rasterizer)
    } else {
        0
    }
}

pub(crate) fn create_editor<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    if let Some(manager) = c.tp_ui_manager() {
        c.rc_create_editor(manager, sim_world);
    }
}

pub(crate) fn start_editor<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    if let Some(manager) = c.tp_ui_manager() {
        c.rc_start_editor(manager, sim_world);
    }
}

pub(crate) fn show_single_player<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    c.rc_show_single_player(sim_world);
}

pub(crate) fn save_send<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    c.rc_save_send(sim_world);
}

pub(crate) fn save_post<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    c.rc_save_post(sim_world);
}

pub(crate) fn open_saved_main_form<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    // Opening Play Scenario queues a server pause. Cancel can reactivate the
    // HUD before that request takes effect, when Activate still sees a running
    // game. Queue the matching resume in order, preserving an explicit F3 pause.
    if !c.mf_user_paused(sim_world) {
        c.world_pause(false);
    }
    c.rc_open_saved_main_form();
}

pub(crate) fn si_blink_off<C: Cpp + ?Sized>(c: &mut C) {
    crate::menu::sci_calls::get(c);
    crate::menu::sci_calls::set_blinking(c, false);
}

pub(crate) fn si_open_map<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    let m = crate::menu::sci_calls::get(c);
    crate::menu::sci_calls::open_map(c, m) as u32
}

pub(crate) fn si_open_sound<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    let m = crate::menu::sci_calls::get(c);
    crate::menu::sci_calls::open_sound(c, m) as u32
}

pub(crate) fn si_get_scenario<C: Cpp + ?Sized>(c: &mut C) -> u32 {
    c.rc_si_get_scenario()
}

pub(crate) fn si_post_load<C: Cpp + ?Sized>(c: &mut C) {
    c.rc_si_post_load();
}

pub(crate) fn campaign_update_checksum<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    c.rc_campaign_update_checksum(sim_world);
}

pub(crate) fn le_set_option<C: Cpp + ?Sized>(c: &mut C, option: u32, value: i32, sim_world: &mut ee_sim::World) {
    c.lobby_set_option(option, value as i64, sim_world);
}

pub(crate) fn le_disconnect<C: Cpp + ?Sized>(c: &mut C) {
    c.rc_le_disconnect();
}

pub(crate) fn le_save_last_options<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    c.rc_le_save_last_options(sim_world);
}

pub(crate) fn le_rule<C: Cpp + ?Sized>(c: &mut C, table: u32, index: u32) -> u32 {
    c.rc_le_rule(table, index)
}

pub(crate) fn go_request_pause<C: Cpp + ?Sized>(c: &mut C) {
    c.rc_go_request_pause();
}

pub(crate) fn go_briefing<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    crate::ui_runtime::ui_helpers::display_scenario_intro(c, sim_world);
}

pub(crate) fn go_exit<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    c.rc_go_exit(sim_world);
}

#[cfg(test)]
#[path = "screen_replay.rs"]
pub(crate) mod replay;
