//! Scenario execution without a renderer, UI, sound manager or live network.
//! Effects still resolve graphic definitions because placement can evaluate
//! objects and draw from the simulation random stream.

use super::game::{ScenarioGame, ScenarioSession};
use crate::ids::ScenarioManagerId;
use crate::scenario::effect_bindings::{EffectBindings, ScenarioServices};
use crate::scenario::store::ScenarioCameraKey;
use crate::units::physics_save::SessionClock;
use crate::world::{game_hooks::GameWorld, graphic_effects::GraphicEffects, WorldView};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use std::sync::Arc;

/// Standalone playback needs the simulation data and published world only.
pub struct Offline;

impl ScenarioServices for Offline {
    fn remove_player(owner: &dyn GameWorld, view: WorldView<'_>, won: bool, player: u32) {
        use crate::units::player_diplomacy::Departure;
        let Some(shared) = owner.update(|world| {
            if !won
                && view.current_player_index() == i64::from(player)
                && world.shared.defeat_guard.prevent_local_defeat()
            {
                return None;
            }
            let handle = view.player(player as usize)?.handle();
            world.player_by_handle_mut(handle)?.rts.mObserverMode = true;
            let reveal = !view.game_options().get().mIsScenarioGame || won;
            Departure::Finished { reveal, time: view.game_time() as u32 }.record(world, handle, player);
            Some(world.shared.clone())
        }) else {
            return;
        };
        let mut round = super::current_round::<Self>(owner, &shared, view);
        crate::scenario::cinematic::end_cinematic(&mut round);
    }

    fn tick_rate(clock: &SessionClock, previous_speed: f32) -> u32 {
        // set_rate stores base ticks per second divided by speed. Recover
        // that integer from the saved clock, also after a game is restored.
        (clock.saved().mTicksPerGameSecond * previous_speed).round() as u32
    }

    fn redraw_minimap() {}
    fn project_weather(_: crate::world::environment::WeatherProjection) {}
    fn start_camera_path() {}
    fn move_camera(_: [usize; 2], _: [Ge3DPoint; 2], _: [bool; 2], _: f32, _: f32) {}
    fn camera_offset() -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn unit_focus(_: usize) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn unit_turn(_: usize) -> GeTransformation {
        GeTransformation::IDENTITY
    }
    fn append_camera_key(_: ScenarioCameraKey) {}
    fn has_main_form() -> bool {
        false
    }
    fn refresh_group() {}
    fn blink_civilization() {}
    fn blink_scenario() {}
    fn scenario_form() -> usize {
        0
    }
    fn fade_screen(_: bool) {}
    fn register_sound(_: u32, _: u32) {}
}

impl EffectBindings for Offline {
    fn play_creation_sound(_: u64) {}
    fn scenario_sound(_: u32) -> usize {
        0
    }
    fn play_scenario_sound(_: usize) {}
    fn sound_path() -> Vec<u8> {
        Vec::new()
    }
    fn load_sound(_: &[u8]) -> (u32, u32) {
        (u32::MAX, u32::MAX)
    }
    fn chat_log(_: &[u8], _: u32) {}
    fn display(_: &[u8]) {}
    fn load_graphic(table: &Arc<GraphicEffects>, index: u32) -> Option<(usize, Arc<GraphicEffects>)> {
        let handle = table.get(index);
        (handle != 0).then(|| (handle, table.clone()))
    }
    fn unload_graphic(_: usize) {}
    fn weather(_: &[[i32; 2]], _: usize) {}
    fn placed(_: &Ge3DPoint, _: usize) {}
    fn between(_: [u64; 2], _: usize) {}
    fn on_unit(_: u64, _: usize) {}
}

impl ScenarioGame for Offline {
    // Only the game supplies its diagnostic checksum for scenario capture.
    fn last_checksum() -> u32 {
        0
    }
    fn checksum(_: u32) -> u32 {
        0
    }
    fn restore_checksum(value: u32) -> u32 {
        value
    }
    fn save_camera(_: ScenarioSession<'_>, _: ScenarioManagerId) {}
    fn restore_camera(_: ScenarioSession<'_>, _: ScenarioManagerId) {}
    fn camera_path_progress(_: ScenarioSession<'_>) -> (u32, u32) {
        (0, 0)
    }
    fn reset_camera_path(_: ScenarioSession<'_>) {}
    fn reset_camera_turn(_: ScenarioSession<'_>) {}
    fn cinematic_camera_mode(_: ScenarioSession<'_>, _: Option<f32>) {}
    fn latency(_: u32) {}
    fn hide_messages() {}
    fn stop_sounds() {}
    fn letterbox_out() {}
    fn letterbox_in() {}
    fn fade_in() {}
    fn close_main_form() {}
    fn ui_state(_: u32) {}
    fn cursor_lock(_: bool) {}
    fn mouse_pointer(_: i32) {}
    fn center_mouse() {}
}
