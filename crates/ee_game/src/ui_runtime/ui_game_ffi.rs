//! Game starts and the UI loop run against the original queue owner.

use crate::ui_runtime::ui_game;
use crate::ui_runtime::ui_thread::UiHost;

pub(super) struct GameHost<'a>(pub(super) &'a crate::ui_runtime::ui_objects::EeScreensUserInterfaceFields);

impl ui_game::GameLoader for GameHost<'_> {
    fn post_load(&mut self, skip_media: bool, clear_world: bool) {
        self.0.session.preload.load_game(skip_media, clear_world);
    }
    fn file_op(&mut self, op: u32, file: ee_base::fs::FileHandle, b: i64, sim_world: &mut ee_sim::World) -> i64 {
        crate::ui_runtime::ui_game_calls::file_op(&mut crate::ui_host::game_cpp::Ffi, op, file, b, sim_world)
    }
}

impl ui_game::CivilizationBuilder for GameHost<'_> {
    fn edit_civilization(&mut self, sim_world: &mut ee_sim::World) {
        crate::civilization::civ_whole::edit_civilization(
            &mut crate::civilization::civ_whole_ffi::Host::for_owner(self.0.owner),
            &self.0.session.camera,
            sim_world,
        );
    }
    fn create_civilization(&mut self, civ: usize, reload: bool, sim_world: &mut ee_sim::World) {
        crate::civilization::civ_whole::create_civilization(
            &mut crate::civilization::civ_whole_ffi::Host::for_owner(self.0.owner),
            &self.0.session.camera,
            civ,
            reload,
            sim_world,
        );
    }
}

impl ui_game::UiQueue for GameHost<'_> {
    fn queue_op(&mut self, op: ui_game::QueueOp, a: i64) -> i64 {
        use crate::ui_host::tk_direct as fp;
        match op {
            ui_game::QueueOp::Fpu => {
                if a == 0 || !fp::fpu_precision_is_53() {
                    fp::fpu_set_precision_53();
                }
                if a != 0 && fp::fpu_rounding_mode() != 0 {
                    fp::fpu_round_to_nearest();
                }
                0
            }
            ui_game::QueueOp::SimRun => crate::ui_host::ui15a_direct::ug_sim_run() as i64,
            _ => crate::ui_runtime::ui_objects_ffi::queue_op(self.0, op as u32, a).expect("queue operation"),
        }
    }
    fn update_camera(&mut self, seconds: f32, sim_world: &mut ee_sim::World) {
        crate::gamecpp::with_world_read_lock(|| {
            crate::gamecpp::camera_host::update(self.0.owner, &self.0.session, seconds, sim_world)
        });
    }

    fn free_camera(&mut self) -> bool {
        self.0.session.camera.free()
    }

    fn update_interface(&mut self, sim_world: &mut ee_sim::World) {
        self.0.session.clock.set_presentation_ms(ee_base::time::current_time());
        crate::ui_host::ui_calls_ffi::ee_screens_ui_update_interface(self.0.owner, &self.0.session, sim_world);
    }

    fn dispatch_queued(&mut self, owner: &crate::sim_world::WorldCell, message: ee_base::ts::Posted) {
        use crate::ui_host::game_cpp::{Cpp, Ffi};

        // These messages join workers. The last physics tick, incoming
        // network messages and queued media loads all need the world writer.
        let editor = match message.message {
            0x410 => true,
            0x412 => false,
            // The editor loads its scenario over a test game. The sender already posted the physics' stop. Each tick,
            // the last one and the ones still owed, takes the world for itself.
            0x411 if message.first != 0 => {
                while Ffi.ug_timer_running(owner) {
                    Ffi.sleep(1);
                }
                self.0.owner.physics().run_owed_ticks();
                return owner.command(|world| self.dispatch(message, world));
            }
            _ => return owner.command(|world| self.dispatch(message, world)),
        };
        self.0.session.clock.set_presentation_ms(ee_base::time::current_time());
        let c = &mut Ffi;
        let lost = !editor && c.ug_has_communications() && c.ug_is_client() && c.ug_server_lost_after_loading();
        crate::ui_host::ui_calls::pause_graphics(c);
        if editor {
            crate::gamecpp::startup::unload_media(&self.0.owner.graphics());
        }
        c.ug_physics_post(ui_game::PHYSICS_STOP as u64, owner);
        while c.ug_timer_running(owner) {
            c.sleep(1);
        }
        if !editor {
            crate::gamecpp::startup::unload_media(&self.0.owner.graphics());
        }
        if c.communications() != 0 {
            c.delete_communications();
            c.new_client(self.0.owner);
            c.client_start_threads();
        }
        // Drain between edits. Releasing only the writer inside a live
        // world borrow lets another writer block on the borrowed store.
        let exit = owner.command(|world| {
            let exit = if editor { ui_game::MapExit::Editor } else { ui_game::MapExit::game(self, lost, world) };
            exit.release(self, world)
        });
        crate::preload::ee_preload_wait_for_queue(&self.0.session.preload);
        owner.command(|world| {
            self.op(ui_game::EE_SCREENS_UG_OP_WORLD_LOCK, 1, 0, 0, world);
            exit.finish(self, world);
        });
    }

    fn dispatch(&mut self, message: ee_base::ts::Posted, sim_world: &mut ee_sim::World) {
        self.0.session.clock.set_presentation_ms(ee_base::time::current_time());
        crate::ui_runtime::ui_thread_ffi::ee_screens_ui_message(self.0, message, sim_world);
    }

    fn receive(&mut self) -> Option<ee_base::ts::Posted> {
        self.0.mThread.as_ref()?.receive(&ee_base::ts::SCHEDULER).ok()
    }
}

impl UiHost for GameHost<'_> {
    fn op(&mut self, op: u32, a: i64, b: i64, _c: i64, sim_world: &mut ee_sim::World) -> i64 {
        if op == ui_game::EE_SCREENS_UG_OP_PLAYER && b == ui_game::EE_SCREENS_UG_PLAYER_TOWN_GROUPS {
            if let Some(slot) = ee_sim::ids::PlayerId::new(a as u8) {
                let player = {
                    let w = &*sim_world;
                    w.player_handle(slot)
                };
                ee_sim::units::player_kind::refresh_town_groups_in(self.0.owner, player, sim_world);
            }
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_PLAYER && b == ui_game::EE_SCREENS_UG_PLAYER_CENTRES {
            if let Some(cp) = crate::hud::hud_views::computer_player(a as u32, sim_world) {
                ee_sim::cp::player_game::refresh_resource_centers_in(self.0.owner, cp, sim_world);
            }
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_UNLOAD_MEDIA {
            crate::gamecpp::startup::unload_media(&self.0.owner.graphics());
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_WAIT_PRELOAD {
            crate::preload::ee_preload_wait_for_queue(&self.0.session.preload);
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_MAX_PLAYERS {
            crate::ui_host::cpp_direct::ug_max_players(self.0.owner, sim_world);
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_APPLY_ENGINES {
            crate::ui_host::cpp_direct::ug_apply_engines(self.0.owner, self.0.seed(), sim_world);
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_COLLECT_COMPUTERS {
            ee_sim::ai::next_game::schedule::collect_computer_players(sim_world);
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_CONTINENTS {
            crate::gamecpp::app_direct::continents_clear(
                self.0.owner,
                crate::gamecpp::records::world_rts(&sim_world.shared).mMap,
                sim_world,
            );
            crate::gamecpp::app_direct::continents_build_regions(
                self.0.owner,
                crate::gamecpp::records::world_rts(&sim_world.shared).mMap,
                sim_world,
            );
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_LAND_CONTINENTS {
            crate::gamecpp::world::update_land_continents(self.0.owner, sim_world);
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_WORLD_CLEAR {
            crate::gamecpp::world::clear_g_world(self.0.owner, sim_world);
            return 0;
        }
        if op == ui_game::EE_SCREENS_UG_OP_STATE_CLEAR {
            crate::gamecpp::sim_calls::game_state_clear(self.0.owner, sim_world);
            return 0;
        }
        let ui = core::ptr::from_ref(self.0) as usize;
        if let Some(r) = crate::ui_runtime::ui_objects_ffi::ui_game(self.0, op, a, sim_world) {
            return r;
        }
        if let Some(r) = crate::hud::hud_views::ui_game(op, a, b, sim_world) {
            return r;
        }
        if let Some(r) =
            crate::ui_host::ui_calls::ui_game(&mut crate::ui_host::game_cpp::Ffi, ui, op, a, b, sim_world, self.0.owner)
        {
            return r;
        }
        crate::ui_runtime::ui_game_calls::ui_game(
            &mut crate::ui_host::game_cpp::Ffi,
            ui,
            op,
            a,
            b,
            sim_world,
            self.0.owner,
        )
    }
}

/// `EEUserInterface::Run` on the live UI object: the UI thread's loop until it quits.
pub fn ee_screens_ui_run() -> i64 {
    let Some(owner) = crate::ui_runtime::ui_objects::ui() else { return 0 };
    ui_game::run(&mut GameHost(&owner), owner.owner)
}

/// Refresh the active game's waiting status under the UI frame lock.
pub fn ee_screens_ui_show_lag_status(player: u32, lagging: bool, sim_world: &mut ee_sim::World) {
    let _frame = crate::frame::FrameGuard::hold();
    let current = crate::ui_runtime::world_stack::current_key();
    let main_game =
        current.is_some() && current == crate::ui_runtime::world_stack::form_by_id(crate::iced_ui::FORM_MAIN_GAME);
    let lobby = !main_game && crate::iced_ui::nav_top_form() == Some(crate::iced_ui::FORM_RANDOM_MAP);
    let status = ui_game::lag_status(main_game, lobby, player, lagging);
    let mut host = crate::menu::menus_ffi::Form::model();
    ui_game::publish_lag_status(&mut host, status, sim_world);
}
