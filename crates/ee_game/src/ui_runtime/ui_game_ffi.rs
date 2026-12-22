//! Game starts and the UI loop run against the original queue owner.

use crate::iced_ui::civ_builder::FORM_CIV_BUILDER;
use crate::ui_host::game_cpp::{EeScreensShimOut, EeScreensShimText};
use crate::ui_host::scr_direct;
use crate::ui_runtime::ui_game;
use crate::ui_runtime::ui_thread::UiHost;

pub(super) struct GameHost<'a>(pub(super) &'a crate::ui_runtime::ui_objects::EeScreensUserInterfaceFields);

impl ui_game::GameLoader for GameHost<'_> {
    fn post_load(&mut self, skip_media: bool, clear_world: bool) {
        self.0.owner.preload.load_game(skip_media, clear_world);
    }
    fn file_op(&mut self, op: u32, file: ee_base::fs::FileHandle, b: i64, sim_world: &mut ee_sim::World) -> i64 {
        crate::ui_runtime::ui_game_calls::file_op(&mut crate::ui_host::game_cpp::Ffi, op, file, b, sim_world)
    }
    fn take_saved_game(&mut self) -> Option<ee_base::fs::FileHandle> {
        self.0.take_saved_game().map(ee_base::fs::FileHandle::own)
    }
}

impl ui_game::CivilizationBuilder for GameHost<'_> {
    fn edit_civilization(&mut self, sim_world: &mut ee_sim::World) {
        crate::civilization::civ_whole::edit_civilization(
            &mut crate::civilization::civ_whole_ffi::Host::for_owner(self.0.owner),
            &self.0.owner.camera,
            sim_world,
        );
    }
    fn create_civilization(&mut self, civ: usize, reload: bool, sim_world: &mut ee_sim::World) {
        crate::civilization::civ_whole::create_civilization(
            &mut crate::civilization::civ_whole_ffi::Host::for_owner(self.0.owner),
            &self.0.owner.camera,
            civ,
            reload,
            sim_world,
        );
    }
    fn builder_music(&mut self) -> Vec<u8> {
        let mut music = Vec::new();
        scr_direct::form_music(FORM_CIV_BUILDER, EeScreensShimOut::of(&mut music));
        music
    }
    fn set_builder_music(&mut self, music: &[u8]) {
        scr_direct::form_set_music(FORM_CIV_BUILDER, EeScreensShimText::of(music));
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
            ui_game::QueueOp::OwedTicks => {
                self.0.owner.physics().run_owed_ticks();
                0
            }
            ui_game::QueueOp::UnloadMedia => {
                crate::gamecpp::startup::unload_media(&self.0.owner.graphics());
                0
            }
            ui_game::QueueOp::WaitPreload => {
                crate::preload::ee_preload_wait_for_queue(&self.0.owner.preload);
                0
            }
            _ => crate::ui_runtime::ui_objects_ffi::queue_op(self.0, op as u32, a)
                .or_else(|| {
                    crate::ui_runtime::ui_game_calls::queue_op(&mut crate::ui_host::game_cpp::Ffi, op, a, self.0.owner)
                })
                .expect("queue operation"),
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

    fn begin_message(&mut self) {
        self.0.session.clock.set_presentation_ms(ee_base::time::current_time());
    }

    fn take_capture(&mut self, capture: usize, plain: bool, _: &mut crate::sim_world::ReleasedWorld<'_>) {
        crate::ui_runtime::ui_message_calls::take_capture(&mut crate::ui_host::game_cpp::Ffi, capture, plain);
    }

    fn dispatch(&mut self, message: ee_base::ts::Posted, sim_world: &mut ee_sim::World) {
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
            if let Some(cp) = crate::hud::hud_views::computer_player(a as u32, sim_world)
                .and_then(ee_sim::ids::PlayerHandle::from_u64)
            {
                ee_sim::cp::player_game::refresh_resource_centers_in(self.0.owner, cp, sim_world);
            }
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
        if let Some(r) = crate::ui_runtime::ui_objects_ffi::ui_game(self.0, op, a, sim_world) {
            return r;
        }
        if let Some(r) = crate::hud::hud_views::ui_game(op, a, b, sim_world) {
            return r;
        }
        if let Some(r) =
            crate::ui_host::ui_calls::ui_game(&mut crate::ui_host::game_cpp::Ffi, op, a, b, sim_world, self.0.owner)
        {
            return r;
        }
        crate::ui_runtime::ui_game_calls::ui_game(&mut crate::ui_host::game_cpp::Ffi, op, a, b, sim_world, self.0.owner)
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
