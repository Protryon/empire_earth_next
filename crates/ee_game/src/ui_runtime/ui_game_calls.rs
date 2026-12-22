//! The live host of the game starts (`ui_game.rs`) over the one-statement shims.

use crate::hud::hud_views;
use crate::iced_ui;
use crate::ui_host::game_calls::string;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut as Out, EeScreensShimText as Text};
use crate::ui_host::ui_calls::{new_client, pause_graphics};
use crate::ui_runtime::ui_game::{LoadType, StartHost};
use crate::ui_runtime::ui_objects::{self, EeScreensUserInterfaceFields};
use crate::ui_runtime::world_stack;
use ee_base::fs::FileHandle;
use ee_sim::World;

const IDS_SAVE_GAME_ISNT_VALID: u32 = 7153;
const IDS_THERE_WAS_ERROR_TRYING_TO_LOAD: u32 = 10047;
/// The physics thread's start message and its stop of the timer.
const PHYSICS_START: u64 = 0x404;
const PHYSICS_STOP: u64 = 0x402;

/// The screen `form` in the main game form's place, once the World is cleared: the pause and chat screens over the form
/// go first, so that the swap removes the form itself without resuming play. A HUD left below would read players that
/// are gone.
pub(super) fn replace_game(form: u32, world: &mut World) {
    while iced_ui::nav_pop_swapped(world) {}
    iced_ui::navigate(form, true, world);
}

/// Game starts on the UI that received the request.
pub(crate) struct GameHost<'a, C: Cpp> {
    pub(crate) c: &'a mut C,
    pub(crate) ui: &'a EeScreensUserInterfaceFields,
}

impl<C: Cpp> GameHost<'_, C> {
    /// A message's text from the language strings (the original's `GetString` then `DisplayMessage`).
    fn message(&mut self, id: u32) {
        self.c.display_message(Text::of(&string(id)), true);
    }
}

impl<C: Cpp> StartHost for GameHost<'_, C> {
    fn pause_graphics(&mut self) {
        pause_graphics(self.c);
    }
    fn resume_graphics(&mut self) {
        self.c.ui_resume_graphics();
    }
    fn graphics_paused(&mut self) -> bool {
        self.c.ug_graphics_paused()
    }
    fn lock_world(&mut self) {
        self.c.world_write_lock();
    }
    fn unlock_world(&mut self) {
        self.c.world_write_unlock();
    }
    fn lock_copy(&mut self) {
        crate::frame::enter();
    }
    fn unlock_copy(&mut self) {
        crate::frame::leave();
    }
    fn lock_options(&mut self, world: &mut World) {
        self.c.options_write_lock(world);
    }
    fn unlock_options(&mut self, world: &mut World) {
        self.c.options_write_unlock(world);
    }

    fn set_screen_active(&mut self, active: bool, world: &mut World) {
        self.c.ug_screen_active(active, world);
    }
    fn resize_to_game(&mut self, force: bool, full_screen: bool, world: &mut World) {
        self.c.ug_resize_game(force, full_screen, world);
    }
    fn resize_to_menu(&mut self, force: bool, full_screen: bool, world: &mut World) {
        self.c.ug_resize_menu(force, full_screen, world);
    }
    fn swap_in_main_form(&mut self, world: &mut World) {
        iced_ui::swap_toolkit_form(ui_objects::main_game_form(), world);
    }
    fn swap_in_editor(&mut self, world: &mut World) {
        iced_ui::swap_toolkit_form(ui_objects::editor_form(), world);
    }
    fn swap_in_loading_screen(&mut self, world: &mut World) {
        iced_ui::navigate(iced_ui::FORM_SPLASH, true, world);
    }
    fn replace_game_with_loading_screen(&mut self, world: &mut World) {
        replace_game(iced_ui::FORM_SPLASH, world);
    }
    fn push_loading_screen(&mut self, world: &mut World) {
        iced_ui::navigate(iced_ui::FORM_SPLASH, false, world);
    }
    fn swap_in_summary(&mut self, world: &mut World) {
        replace_game(iced_ui::FORM_POST_GAME, world);
    }
    fn pop_form(&mut self, world: &mut World) {
        world_stack::pop(world);
    }
    fn over_main_form(&mut self) -> bool {
        world_stack::current_key() != ui_objects::main_game_form()
    }
    fn create_editor(&mut self, world: &mut World) {
        self.c.ug_create_editor(world);
    }
    fn clear_b13d(&mut self) {
        if let Some(manager) = ui_objects::manager() {
            manager.reset_b13d();
        }
    }
    fn redraw_mini_map(&mut self, world: &mut World) {
        self.c.mini_map_redraw(world);
    }
    fn set_game_view(&mut self) {
        self.c.set_game_view(0.0, 35.0, 1600.0, 1085.0);
    }

    fn rebuild_continents(&mut self, world: &mut World) {
        self.c.ug_continents_clear(world, self.ui.owner);
        self.c.ug_continents_build(world, self.ui.owner);
    }
    fn update_land_continents(&mut self, world: &mut World) {
        self.c.ug_land_continents(world, self.ui.owner);
    }
    fn apply_engines(&mut self, world: &mut World) {
        self.c.ug_apply_engines(self.ui.owner, self.ui.seed(), world);
    }
    fn player_count(&mut self, world: &mut World) -> u32 {
        hud_views::player_count(world)
    }
    fn player_exists(&mut self, player: u32, world: &mut World) -> bool {
        hud_views::player_exists(player, world)
    }
    fn is_computer(&mut self, player: u32, world: &mut World) -> bool {
        hud_views::computer_player(player, world).is_some()
    }
    fn assign_herds(&mut self, player: u32, world: &mut World) {
        self.c.player_register_herds(player, world, self.ui.owner);
        self.c.player_assign_herds(player, world, self.ui.owner);
    }
    fn assign_towns(&mut self, player: u32, world: &mut World) {
        self.c.player_register_towns(player, world, self.ui.owner);
        self.c.player_assign_towns(player, world, self.ui.owner);
    }
    fn refresh_centres(&mut self, player: u32, world: &mut World) {
        if let Some(computer) = hud_views::computer_player(player, world) {
            ee_sim::cp::player_game::refresh_resource_centers_in(self.ui.owner, computer, world);
        }
    }
    fn refresh_town_groups(&mut self, player: u32, world: &mut World) {
        if let Some(player) = ee_sim::ids::PlayerId::new(player as u8).and_then(|slot| world.player_key(slot)) {
            ee_sim::units::player_kind::refresh_town_groups_in(self.ui.owner, player, world);
        }
    }
    fn reset_paths(&mut self, world: &mut World) {
        self.c.ug_path_reset(world, self.ui.owner);
    }
    fn enable_sight(&mut self, world: &mut World) {
        self.c.ug_sight_on(world);
    }
    fn restart_units(&mut self, world: &mut World) {
        self.c.ug_restart_units(world, self.ui.owner);
    }
    fn open_every_seat(&mut self, world: &mut World) {
        self.c.ug_max_players(world, self.ui.owner);
    }
    fn collect_computer_players(&mut self, world: &mut World) {
        ee_sim::ai::next_game::schedule::collect_computer_players(world);
    }
    fn clear_world(&mut self, world: &mut World) {
        self.c.ug_world_clear(world, self.ui.owner);
    }
    fn clear_game_state(&mut self, world: &mut World) {
        self.c.ug_state_clear(world, self.ui.owner);
    }

    fn start_physics(&mut self) {
        self.c.ug_physics_post(PHYSICS_START, self.ui.owner);
    }
    fn stop_physics(&mut self) {
        self.c.ug_physics_post(PHYSICS_STOP, self.ui.owner);
    }
    fn physics_running(&mut self) -> bool {
        self.c.ug_timer_running(self.ui.owner)
    }
    fn run_owed_ticks(&mut self, world: &mut crate::sim_world::ReleasedWorld<'_>) {
        self.ui.owner.physics().run_owed_ticks(world);
    }
    fn post_physics_init(&mut self) {
        self.c.physics_post_init(self.ui.owner);
    }
    fn init_physics(&mut self, world: &mut World) {
        self.c.physics_init(world, self.ui.owner);
    }
    fn sleep(&mut self, milliseconds: u32) {
        self.c.sleep(milliseconds);
    }
    fn post_load(&mut self, skip_media: bool, clear_world: bool) {
        self.ui.owner.preload.load_game(skip_media, clear_world);
    }
    fn wait_for_preload(&mut self) {
        self.c.ug_wait_for_preload(self.ui.owner);
    }
    fn release_scene(&mut self, world: &mut World) {
        let resume = !self.c.gfx_paused();
        if resume {
            pause_graphics(self.c);
        }
        self.c.gfx_wait_50a();
        self.c.gfx_release_scene(world, self.ui.owner);
        if resume {
            self.c.gfx_post_resume();
        }
    }
    fn clear_actions(&mut self, world: &mut World) {
        // the actions, the undo and the redo lists
        for queue in 0..3 {
            self.c.ug_actions_clear(queue, world);
        }
    }

    fn restart_ambient_sounds(&mut self) {
        self.c.ambient_enable_from_settings();
        self.c.ambient_restart();
    }
    fn start_music(&mut self) {
        self.c.ug_music();
    }
    fn stop_sounds(&mut self) {
        self.c.ug_stop_sounds();
    }
    fn stop_one_shot_sounds(&mut self) {
        self.c.ug_stop_one_shots();
    }
    fn unload_media(&mut self) {
        self.c.ug_unload_media(self.ui.owner);
    }

    fn prepare_map_save(&mut self, world: &mut World) {
        self.c.ug_prepare_save(world, self.ui.owner);
    }
    fn save_default_scenario(&mut self, world: &mut World) -> bool {
        self.c.ug_save_scenario(world) as i32 == 0
    }
    fn show_save_error(&mut self) {
        self.c.ug_save_error();
    }
    fn select_default_scenario(&mut self, world: &mut World) {
        let mut extension = Vec::new();
        self.c.scenario_extension(Out::of(&mut extension));
        let name = [&b"ScenDefault"[..], &extension].concat();
        self.c.select_default_scenario(Text::of(&name), world);
    }
    fn load_default_scenario(&mut self, world: &mut World) -> bool {
        self.c.ug_load_scendefault(world, self.ui.owner) as i32 == 0
    }
    fn show_load_error(&mut self) {
        self.message(IDS_THERE_WAS_ERROR_TRYING_TO_LOAD);
    }
    fn take_saved_game(&mut self) -> Option<FileHandle> {
        self.ui.take_saved_game().map(FileHandle::own)
    }
    fn header_loads(&mut self, file: FileHandle, world: &mut World) -> bool {
        let header = self.c.header_new(world);
        self.c.header_set_versions(&header);
        self.c.header_load(&header, file, world) == 0
    }
    fn file_is_scenario(&mut self, file: FileHandle) -> bool {
        self.c.ug_file_is_scenario(file)
    }
    fn show_invalid_save(&mut self) {
        self.message(IDS_SAVE_GAME_ISNT_VALID);
    }
    fn delete_file(&mut self, file: FileHandle) {
        self.c.ug_delete_file(file);
    }
    fn set_default_options(&mut self, world: &mut World) {
        self.c.ug_options_defaults(world);
    }
    fn set_load_options(&mut self, file: FileHandle, load_type: LoadType, world: &mut World) {
        self.c.options_set_load_type(load_type as i32, world);
        self.c.options_map_type_from_file(file, world);
    }

    fn new_server(&mut self) {
        self.c.delete_communications();
        self.c.new_local_server(self.ui.owner);
        self.c.server_start_threads();
    }
    fn prepare_server_load(&mut self) {
        self.c.server_allow_new_players(false);
        self.c.server_set_load_responses(false);
        self.c.server_set_load_state(true);
        self.c.server_set_game_state(2);
        self.c.server_set_humans(1);
        self.c.server_set_multiplayer(false);
    }
    fn new_client(&mut self) {
        if self.c.communications() != 0 {
            self.c.delete_communications();
            new_client(self.c, self.ui.owner);
        }
    }
    fn server_lost(&mut self) -> bool {
        self.c.ug_has_communications() && self.c.ug_is_client() && self.c.ug_server_lost_after_loading()
    }
    fn lobby_open(&mut self) -> bool {
        self.c.ug_lobby_open()
    }
    fn set_quit_flag(&mut self) {
        self.c.set_quit_flag();
    }
    fn boot_client(&mut self, message: Option<u32>, world: &mut World) {
        let action = self.c.boot_client_new(message.map_or(0, |id| id as i32));
        self.c.post_action(action, world);
        self.c.action_dereference(action, world);
    }
    fn pause_for_editor(&mut self) {
        let server = self.c.server_dynamic();
        self.c.server_pause(server);
        self.c.music_pause();
        self.c.ambient_stop_sounds();
        self.c.ambient_pause();
        crate::menu::chat_log_ffi::clear(self.ui.owner);
    }

    fn builder_music(&mut self) -> Vec<u8> {
        let mut file = Vec::new();
        self.c.form_music(iced_ui::FORM_CIV_BUILDER, Out::of(&mut file));
        file
    }
    fn set_builder_music(&mut self, file: &[u8]) {
        self.c.form_set_music(iced_ui::FORM_CIV_BUILDER, Text::of(file));
    }
    fn can_buy_civilization(&mut self, world: &mut World) -> bool {
        self.c.ug_can_buy_civ(world)
    }
    fn custom_civilizations(&mut self, world: &mut World) -> bool {
        self.c.ug_custom_civs(world)
    }
    fn civilization_chosen(&mut self, world: &mut World) -> bool {
        hud_views::civilization_chosen(world)
    }
    fn choose_civilization(&mut self, world: &mut World) {
        self.c.civ_builder_button_blinking(false, world);
        self.c.cbh_set_civ_chosen(true, world);
        self.c.cbh_set_civ_locked(true, world);
        // the form is model-backed (civ_choice.rs): its screen pushed, its open event run
        self.c.civ_choice_push(world);
    }
    fn edit_civilization(&mut self, world: &mut World) {
        self.c.ug_edit_civilization(world, self.ui.owner);
    }
    fn create_civilization(&mut self, civ: usize, reload: bool, world: &mut World) {
        self.c.ug_create_civilization(civ, reload, world, self.ui.owner);
    }
}

#[cfg(test)]
#[path = "ui_game_calls_tests.rs"]
mod tests;
