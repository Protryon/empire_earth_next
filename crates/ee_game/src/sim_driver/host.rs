//! What EE-SIM's driver asks of the game (TEST ONLY): the trait the driver calls, so the driver's logic runs over a
//! fake game in the unit tests, and the game's own answers ([`CppGame`]: sim_host.rs and the other modules; the C++
//! table EESim.cpp filled, its world lock, after-load dump, extensions, cancel and wonder count, is Rust's).

use ee_sim::ids::PlayerId;

/// The session's physics clock and worker state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeSimDriverPhysics {
    /// The session has a live physics worker.
    pub present: bool,
    pub timer_running: bool,
    pub game_over: bool,
    pub game_ms: i32,
    pub pt: u32,
}

/// A flare's or a volcano's target: the player's first living building and what was done there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeSimDriverSpot {
    pub found: bool,
    pub x: i32,
    pub y: i32,
    /// the flare's allies told; the volcano's cast (1 or 0)
    pub count: u32,
}

/// The platform switches EE-SIM sets (platform/PlatSim.h).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeSimDriverSwitches {
    /// None: the loaded game's own.
    pub seed: Option<u32>,
    /// -1: any free port (kPlatSimAnyPort)
    pub port_offset: i32,
    pub scenario_dialogs: bool,
}

/// The lists a load or scenario screen shows (`which`).
pub const EE_SIM_DRIVER_LIST_LOAD: i32 = 0;
pub const EE_SIM_DRIVER_LIST_SCENARIO: i32 = 1;
pub const EE_SIM_DRIVER_LIST_CAMPAIGN: i32 = 2;

/// The game as the driver sees it.
use crate::menu::menu_event::MenuEvent;
use crate::sim_world::ReleasedWorld;

pub trait Game: Send + Sync {
    fn top_form(&self) -> u32;
    fn top_form_class(&self) -> String;
    /// The text of the message box on top that waits for its OK.
    fn message(&self) -> Option<String>;
    /// The control's trigger fired on the UI thread: 0, 1 not on top or no such control, 2 no trigger. None: the UI
    /// thread did not answer.
    fn click(&self, form: u32, control: u32, released: &mut ReleasedWorld<'_>) -> Option<i32>;
    fn combo_lines(&self, control: i32) -> Option<(Vec<String>, i32)>;
    /// A lobby combo's line picked on the UI thread; false when the lobby is not on top. None as for `click`.
    fn combo_select(&self, control: i32, index: u32, released: &mut ReleasedWorld<'_>) -> Option<bool>;
    /// The lobby is on top and set up: a pick holds as soon as it is made.
    fn lobby_ready(&self) -> bool;
    /// The interface has handled everything posted to it, and what that posted in turn (waits for it).
    fn interface_idle(&self) -> bool;
    /// The new game runs, and the threads that loaded it have nothing left to do for it (waits for them).
    fn loading_settled(&self, owner: &crate::sim_world::WorldCell) -> bool;
    fn list_lines(&self, which: i32) -> Option<(Vec<String>, u32)>;
    fn list_select(&self, which: i32, index: u32) -> bool;
    fn control_with_event(&self, form: u32, event: MenuEvent, sim_world: &mut ee_sim::World) -> i32;
    /// The clock of `sim_world`, for the samples and the end of the run.
    fn physics(&self, owner: &crate::sim_world::WorldCell, sim_world: &ee_sim::World) -> EeSimDriverPhysics;
    /// The same for the driver's own thread, which has no World: as of the last finished edit.
    fn physics_seen(&self, owner: &crate::sim_world::WorldCell) -> EeSimDriverPhysics;
    fn editor_up(&self, owner: &crate::sim_world::WorldCell) -> bool;
    fn prepare_local_ai(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        view: ee_sim::world::Header,
        options: &super::options::Options,
        sim_world: &mut ee_sim::World,
    ) -> Result<String, String>;
    fn prepare_human(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        view: ee_sim::world::Header,
        human_out: bool,
        sim_world: &mut ee_sim::World,
    );
    fn checksum_fields(&self, owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> String;
    /// --assert-finite (G3): the first non-finite float of the sim state, named; None when all are finite
    fn first_non_finite(&self, _sim_world: &mut ee_sim::World) -> Option<String> {
        None
    }
    fn dump_state(&self, owner: &crate::sim_world::WorldCell, path: &str, sim_world: &mut ee_sim::World);
    fn request_save(&self, name: &str);
    fn extension(&self, which: i32) -> String;
    fn set_run(&self, run: bool);
    /// Waits, after the run was stopped, until the simulation is between two communications ticks: whether it was in
    /// time.
    fn wait_stopped(&self, owner: &crate::sim_world::WorldCell, limit: std::time::Duration) -> bool;
    fn set_switches(&self, owner: &crate::sim_world::WorldCell, s: &EeSimDriverSwitches);
    fn cancel_game(&self);
    fn editor_step(&self, words: &[String]) -> super::editor::Step;
    fn flare(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        player: PlayerId,
        sim_world: &mut ee_sim::World,
    ) -> EeSimDriverSpot;
    fn volcano(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        player: PlayerId,
        sim_world: &mut ee_sim::World,
    ) -> EeSimDriverSpot;
    fn volcano_boulders(&self, sim_world: &mut ee_sim::World) -> Vec<u32>;
    fn capture_five_minutes(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        token: &ee_sim::world::WorldRead,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    );
    fn capture_messages(&self, recording: &ee_sim::app::capture::Recording);
    fn cast_calamities(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        world: Option<ee_sim::world::Header>,
        n: i32,
        sim_world: &mut ee_sim::World,
    );
    fn capture_minute(
        &self,
        owner: &crate::sim_world::WorldCell,
        map: &mut crate::rts::minimap::WorkingMap,
        sim_world: &mut ee_sim::World,
        shared: &ee_sim::world::game_hooks::SharedWorld,
    );
    fn capture_storms(
        &self,
        owner: &crate::sim_world::WorldCell,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    );
    fn capture_cheats(
        &self,
        owner: &crate::sim_world::WorldCell,
        world: Option<ee_sim::world::Header>,
        recording: &ee_sim::app::capture::Recording,
        sim_world: &mut ee_sim::World,
    );
    fn end_sweep(
        &self,
        owner: &crate::sim_world::WorldCell,
        arg: i32,
        token: &ee_sim::world::WorldRead,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    );
    fn close_scenario_dialog(&self, owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World);
    fn unit_sweep(
        &self,
        sweep: &mut super::unit_sweep::UnitSweep,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        world: Option<ee_sim::world::Header>,
        sim_world: &mut ee_sim::World,
    );
    fn rules_add(&self, text: &str) -> Result<(), String>;
    fn rules_problems(&self) -> Vec<String>;
    fn engine_choice(&self, name: &str) -> i32;
    fn engine_ids(&self) -> Vec<String>;
    fn dup_stderr(&self) -> Option<super::stdio::SavedStderr>;
    fn write(&self, stream: i32, bytes: &[u8], flush: bool);
    fn tick_hook(&self, owner: &crate::sim_world::WorldCell);
    fn quit(&self, code: i32) -> !;
    fn unit_value(
        &self,
        player: ee_sim::ids::PlayerHandle,
        technology: Option<ee_sim::ids::TechnologyId>,
        unit_type: ee_sim::ids::ClassId,
        sim_world: &ee_sim::World,
    ) -> i32;
}

/// The game as a [`Game`] (each call takes the locks it needs).
pub struct CppGame;

impl Game for CppGame {
    fn top_form(&self) -> u32 {
        super::sim_host::top_form()
    }
    fn top_form_class(&self) -> String {
        super::sim_host::top_form_class()
    }
    fn message(&self) -> Option<String> {
        super::sim_host::message()
    }
    fn click(&self, form: u32, control: u32, released: &mut ReleasedWorld<'_>) -> Option<i32> {
        super::sed_run::on_ui(released, move |sim_world| super::sim_host::click(form, control, sim_world))
    }
    fn combo_lines(&self, control: i32) -> Option<(Vec<String>, i32)> {
        super::sim_host::combo_lines(control)
    }
    fn combo_select(&self, control: i32, index: u32, released: &mut ReleasedWorld<'_>) -> Option<bool> {
        super::sed_run::on_ui(released, move |sim_world| super::sim_host::combo_select(control, index, sim_world))
    }
    fn lobby_ready(&self) -> bool {
        super::sim_host::lobby_ready()
    }
    fn interface_idle(&self) -> bool {
        super::sim_host::interface_idle()
    }
    fn loading_settled(&self, owner: &crate::sim_world::WorldCell) -> bool {
        super::sim_host::loading_settled(owner)
    }
    fn list_lines(&self, which: i32) -> Option<(Vec<String>, u32)> {
        super::sim_host::list_lines(which)
    }
    fn list_select(&self, which: i32, index: u32) -> bool {
        super::sim_host::list_select(which, index)
    }
    fn control_with_event(&self, form: u32, event: MenuEvent, sim_world: &mut ee_sim::World) -> i32 {
        super::sim_host::control_with_event(form, event, sim_world)
    }
    fn physics(&self, owner: &crate::sim_world::WorldCell, sim_world: &ee_sim::World) -> EeSimDriverPhysics {
        super::sim_host::physics(owner, crate::gamecpp::records::PhysicsStatus::of(sim_world))
    }
    fn physics_seen(&self, owner: &crate::sim_world::WorldCell) -> EeSimDriverPhysics {
        super::sim_host::physics(owner, owner.status.latest().physics)
    }
    fn editor_up(&self, owner: &crate::sim_world::WorldCell) -> bool {
        super::sim_host::editor_up(owner)
    }
    fn prepare_local_ai(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        view: ee_sim::world::Header,
        options: &super::options::Options,
        sim_world: &mut ee_sim::World,
    ) -> Result<String, String> {
        super::sim_host::prepare_local_ai(owner, view, options, sim_world)
    }
    fn prepare_human(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        view: ee_sim::world::Header,
        human_out: bool,
        sim_world: &mut ee_sim::World,
    ) {
        super::sim_host::prepare_human(owner, view, human_out, sim_world)
    }
    fn checksum_fields(&self, owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> String {
        super::dump::checksum(owner, sim_world).map(|c| c.text).unwrap_or_default()
    }
    fn first_non_finite(&self, sim_world: &mut ee_sim::World) -> Option<String> {
        super::finite::first_non_finite(sim_world)
    }
    fn dump_state(&self, owner: &crate::sim_world::WorldCell, path: &str, sim_world: &mut ee_sim::World) {
        super::dump::dump_state(owner, path, sim_world)
    }
    fn request_save(&self, name: &str) {
        super::sim_host::request_save(name)
    }
    fn extension(&self, which: i32) -> String {
        super::sim_host::extension(which).to_string()
    }
    fn set_run(&self, run: bool) {
        #[cfg(not(test))]
        ee_base::plat_core::sim::SIM_RUN.set(run);
        #[cfg(test)]
        let _ = run;
    }
    fn wait_stopped(&self, owner: &crate::sim_world::WorldCell, limit: std::time::Duration) -> bool {
        super::sim_host::wait_stopped(owner, limit)
    }
    fn set_switches(&self, owner: &crate::sim_world::WorldCell, s: &EeSimDriverSwitches) {
        super::sim_host::set_switches(owner, s)
    }
    fn cancel_game(&self) {
        super::sim_host::cancel_game()
    }
    fn editor_step(&self, words: &[String]) -> super::editor::Step {
        super::sed_steps::step(words)
    }
    fn flare(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        player: PlayerId,
        sim_world: &mut ee_sim::World,
    ) -> EeSimDriverSpot {
        super::sim_host::flare(owner, player, sim_world)
    }
    fn volcano(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        player: PlayerId,
        sim_world: &mut ee_sim::World,
    ) -> EeSimDriverSpot {
        super::sim_host::volcano(player, sim_world, owner)
    }
    fn volcano_boulders(&self, sim_world: &mut ee_sim::World) -> Vec<u32> {
        super::sim_host::volcano_boulders(sim_world)
    }
    fn unit_sweep(
        &self,
        sweep: &mut super::unit_sweep::UnitSweep,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        world: Option<ee_sim::world::Header>,
        sim_world: &mut ee_sim::World,
    ) {
        sweep.run(owner, world, sim_world);
    }
    fn capture_five_minutes(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        token: &ee_sim::world::WorldRead,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    ) {
        super::sim_host::capture_five_minutes(owner, token, shared, sim_world)
    }
    fn capture_messages(&self, recording: &ee_sim::app::capture::Recording) {
        crate::gamecpp::msg_capture::capture_message_sweep(recording)
    }
    fn cast_calamities(
        &self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
        world: Option<ee_sim::world::Header>,
        n: i32,
        sim_world: &mut ee_sim::World,
    ) {
        if let Some(env) = world.and_then(|_| crate::gamecpp::persist_parts::calamity_owner(sim_world)) {
            crate::gamecpp::calamity_capture::capture_cast_calamities(owner, &env, n, sim_world);
        }
    }
    fn capture_minute(
        &self,
        owner: &crate::sim_world::WorldCell,
        map: &mut crate::rts::minimap::WorkingMap,
        sim_world: &mut ee_sim::World,
        shared: &ee_sim::world::game_hooks::SharedWorld,
    ) {
        super::sim_host::capture_minute(owner, map, sim_world, shared)
    }
    fn capture_cheats(
        &self,
        owner: &crate::sim_world::WorldCell,
        world: Option<ee_sim::world::Header>,
        recording: &ee_sim::app::capture::Recording,
        sim_world: &mut ee_sim::World,
    ) {
        crate::gamecpp::cheats::run_cheat_sweep(owner, world, recording, sim_world)
    }
    fn capture_storms(
        &self,
        owner: &crate::sim_world::WorldCell,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    ) {
        crate::gamecpp::weather::capture_storm_sweep(owner, shared, sim_world)
    }
    fn end_sweep(
        &self,
        owner: &crate::sim_world::WorldCell,
        arg: i32,
        token: &ee_sim::world::WorldRead,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    ) {
        super::sim_host::end_sweep(owner, arg, token, shared, sim_world)
    }
    fn close_scenario_dialog(&self, owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
        super::sim_host::close_scenario_dialog(owner, sim_world)
    }
    fn rules_add(&self, text: &str) -> Result<(), String> {
        super::sim_host::rules_add(text)
    }
    fn rules_problems(&self) -> Vec<String> {
        super::sim_host::rules_problems()
    }
    fn engine_choice(&self, name: &str) -> i32 {
        crate::cp_engine::choice_by_name(name.as_bytes()) as i32
    }
    fn engine_ids(&self) -> Vec<String> {
        super::sim_host::engine_ids()
    }
    fn dup_stderr(&self) -> Option<super::stdio::SavedStderr> {
        #[cfg(not(test))]
        {
            super::stdio::SavedStderr::capture()
        }
        #[cfg(test)]
        {
            None
        }
    }
    fn write(&self, stream: i32, bytes: &[u8], flush: bool) {
        super::stdio::write(stream, bytes, flush)
    }
    fn tick_hook(&self, owner: &crate::sim_world::WorldCell) {
        owner.set_tick_hook(Box::new(super::ffi::sim_driver_tick_dump));
    }
    fn quit(&self, code: i32) -> ! {
        crate::game_log::finish();
        super::stdio::quit(code)
    }
    fn unit_value(
        &self,
        player: ee_sim::ids::PlayerHandle,
        technology: Option<ee_sim::ids::TechnologyId>,
        unit_type: ee_sim::ids::ClassId,
        sim_world: &ee_sim::World,
    ) -> i32 {
        super::sim_host::unit_value(player, technology, unit_type, sim_world)
    }
}
