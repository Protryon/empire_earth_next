//! `ee_screenscpp_ui_game`'s cases whole in Rust over one-statement shims (UI lane round 11; the C++ host,
//! `User Interface Thread/EEUserInterface.cpp`, is gone): the game starts' world calls (the screen, the paths, the
//! sight, the units, the continents, the resizes, the physics' posts, the music, the scenario's save and load, the
//! players, the computer players, the state, the sounds, the options, the loaded file, the preloads, the record,
//! the server's loss, the media, the lobby, the editor, the civilization builder). `ui_game_ffi.rs`' host answers
//! the other ops before these.

use crate::ui_host::game_cpp::Cpp;
use crate::ui_host::ui_calls::pause_graphics;
use crate::ui_runtime::ui_game::*;
use ee_base::fs::FileHandle;

/// The game host's op `op`; 0 for an op that is none of these.
pub(crate) fn ui_game<C: Cpp + ?Sized>(
    c: &mut C,
    op: u32,
    a: i64,
    b: i64,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> i64 {
    match op {
        EE_SCREENS_UG_OP_SCREEN_ACTIVE => c.ug_screen_active(true, sim_world),
        EE_SCREENS_UG_OP_PATH_RESET => c.ug_path_reset(sim_world, world_cell),
        EE_SCREENS_UG_OP_SIGHT_ON => c.ug_sight_on(sim_world),
        EE_SCREENS_UG_OP_RESTART_UNITS => c.ug_restart_units(sim_world, world_cell),
        EE_SCREENS_UG_OP_RESIZE_GAME => c.ug_resize_game(a != 0, b != 0, sim_world),
        EE_SCREENS_UG_OP_PHYSICS_POST => c.ug_physics_post(a as u64, world_cell),
        EE_SCREENS_UG_OP_MUSIC => c.ug_music(),
        EE_SCREENS_UG_OP_PREPARE_SAVE => c.ug_prepare_save(sim_world, world_cell),
        EE_SCREENS_UG_OP_SAVE_SCENARIO => return c.ug_save_scenario(sim_world),
        EE_SCREENS_UG_OP_SAVE_ERROR => c.ug_save_error(),
        EE_SCREENS_UG_OP_STOP_SOUNDS => c.ug_stop_sounds(),
        EE_SCREENS_UG_OP_OPTIONS_DEFAULTS => c.ug_options_defaults(sim_world),
        EE_SCREENS_UG_OP_SIM_RUN => return c.ug_sim_run() as i64,
        EE_SCREENS_UG_OP_SCREEN_INACTIVE => c.ug_screen_active(false, sim_world),
        EE_SCREENS_UG_OP_RESIZE_MENU => c.ug_resize_menu(a != 0, b != 0, sim_world),
        EE_SCREENS_UG_OP_LOBBY_OPEN => return c.ug_lobby_open() as i64,
        EE_SCREENS_UG_OP_QUIT_FLAG => c.set_quit_flag(),
        EE_SCREENS_UG_OP_CREATE_EDITOR => c.ug_create_editor(sim_world),
        EE_SCREENS_UG_OP_LOAD_SCENDEFAULT => return c.ug_load_scendefault(sim_world, world_cell),
        EE_SCREENS_UG_OP_STOP_ONE_SHOTS => c.ug_stop_one_shots(),
        EE_SCREENS_UG_OP_GRAPHICS_PAUSED => return c.ug_graphics_paused() as i64,
        EE_SCREENS_UG_OP_CAN_BUY_CIV => return c.ug_can_buy_civ(sim_world) as i64,
        EE_SCREENS_UG_OP_CUSTOM_CIVS => return c.ug_custom_civs(sim_world) as i64,
        _ => {}
    }
    0
}

/// The queue's ops that need no World ([`QueueOp`]): the graphics, the physics' timer, the session. `None` for one that
/// is not here.
pub(crate) fn queue_op<C: Cpp + ?Sized>(
    c: &mut C,
    op: QueueOp,
    a: i64,
    owner: &'static crate::sim_world::WorldCell,
) -> Option<i64> {
    Some(match op {
        QueueOp::Graphics => {
            if a != 0 {
                pause_graphics(c);
            } else {
                c.ui_resume_graphics();
            }
            0
        }
        QueueOp::PhysicsPost => {
            c.ug_physics_post(a as u64, owner);
            0
        }
        QueueOp::TimerRunning => i64::from(c.ug_timer_running(owner)),
        QueueOp::ServerLost => {
            i64::from(c.ug_has_communications() && c.ug_is_client() && c.ug_server_lost_after_loading())
        }
        QueueOp::NewServer => {
            c.delete_communications();
            c.new_local_server(owner);
            c.server_start_threads();
            0
        }
        QueueOp::NewClient => {
            if c.communications() != 0 {
                c.delete_communications();
                c.new_client(owner);
                c.client_start_threads();
            }
            0
        }
        _ => return None,
    })
}

/// A saved game's file ops ([`GameLoader::file_op`](crate::ui_runtime::ui_game::GameLoader::file_op)) on `file`: its
/// header loads, its name holds the scenario extension, the options' load type `b` and map type from it, its
/// deletion; 0 for any other op.
pub(crate) fn file_op<C: Cpp + ?Sized>(c: &mut C, op: u32, file: FileHandle, b: i64, sim_world: &ee_sim::World) -> i64 {
    match op {
        EE_SCREENS_UG_OP_LOAD_HEADER => {
            let header = c.header_new(sim_world);
            c.header_set_major(header);
            c.header_set_minor(header);
            let ok = c.header_load_file(header, file, sim_world) == 0;
            c.header_delete(header);
            ok as i64
        }
        EE_SCREENS_UG_OP_FILE_IS_SCENARIO => {
            let length = c.ug_file_name_length(file);
            (c.ug_file_scenario_at(file) < length) as i64
        }
        EE_SCREENS_UG_OP_LOAD_OPTIONS => {
            c.options_set_load_type(b as i32, sim_world);
            c.options_map_type_from_file(file, sim_world);
            0
        }
        EE_SCREENS_UG_OP_DELETE_FILE => {
            c.ug_delete_file(file);
            0
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn a_file_is_a_scenario_when_its_name_holds_the_extension() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        fake.answer("ug_file_name_length", &[10, 10]).answer("ug_file_scenario_at", &[6, -1]);
        let file = FileHandle::from_raw(5);
        assert_eq!(file_op(&mut fake, EE_SCREENS_UG_OP_FILE_IS_SCENARIO, file, 0, sim_world), 1);
        assert_eq!(file_op(&mut fake, EE_SCREENS_UG_OP_FILE_IS_SCENARIO, file, 0, sim_world), 0);
    }

    #[test]
    fn the_server_is_lost_only_for_a_client() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        fake.answer("ug_has_communications", &[1]);
        assert_eq!(queue_op(&mut fake, QueueOp::ServerLost, 0, crate::sim_world::cell()), Some(0));
        assert_eq!(fake.calls(), "ug_has_communications()\nug_is_client()");
    }

    #[test]
    fn the_screen_and_the_resizes() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        ui_game(&mut fake, EE_SCREENS_UG_OP_SCREEN_INACTIVE, 0, 0, sim_world, crate::sim_world::cell());
        ui_game(&mut fake, EE_SCREENS_UG_OP_RESIZE_MENU, 1, 0, sim_world, crate::sim_world::cell());
        assert_eq!(fake.calls(), "ug_screen_active(false)\nug_resize_menu(true, false)");
        assert_eq!(ui_game(&mut fake, 9999, 0, 0, sim_world, crate::sim_world::cell()), 0);
    }
}
